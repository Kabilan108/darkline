// The color object and its two functions. A colour is an array: ["T"], ["G",g], ["RGB",r,g,b] or
// ["CMYK",c,m,y,k]. convert() maps between those four spaces; equal() compares in the first
// colour's space. Anything malformed degrades to ["G", 0] rather than throwing, as a viewer's
// own object does.

const color = {
  transparent: Object.freeze(["T"]),
  black: Object.freeze(["G", 0]),
  white: Object.freeze(["G", 1]),
  red: Object.freeze(["RGB", 1, 0, 0]),
  green: Object.freeze(["RGB", 0, 1, 0]),
  blue: Object.freeze(["RGB", 0, 0, 1]),
  cyan: Object.freeze(["CMYK", 1, 0, 0, 0]),
  magenta: Object.freeze(["CMYK", 0, 1, 0, 0]),
  yellow: Object.freeze(["CMYK", 0, 0, 1, 0]),
  dkGray: Object.freeze(["G", 0.25]),
  gray: Object.freeze(["G", 0.5]),
  ltGray: Object.freeze(["G", 0.75]),
};

function colorSpace(name) {
  return name === "T" || name === "G" || name === "RGB" || name === "CMYK";
}

function validColor(value) {
  if (!value || value.length === undefined) return false;
  const space = value[0];
  if (!colorSpace(space)) return false;
  const need = space === "T" ? 0 : space === "G" ? 1 : space === "RGB" ? 3 : 4;
  if (value.length < need + 1) return false;
  for (let i = 1; i <= need; i++) {
    const n = Number(value[i]);
    if (isNaN(n) || n < 0 || n > 1) return false;
  }
  return true;
}

function correctColor(value) {
  return validColor(value) ? value : color.black;
}

function toGray(value) {
  const c = correctColor(value);
  if (c[0] === "T") return ["G", 0];
  if (c[0] === "G") return ["G", c[1]];
  if (c[0] === "RGB") return ["G", 0.3 * c[1] + 0.59 * c[2] + 0.11 * c[3]];
  const k = c[4];
  const r = (1 - c[1]) * (1 - k);
  const g = (1 - c[2]) * (1 - k);
  const b = (1 - c[3]) * (1 - k);
  return ["G", 0.3 * r + 0.59 * g + 0.11 * b];
}

function toRgb(value) {
  const c = correctColor(value);
  if (c[0] === "T") return ["RGB", 0, 0, 0];
  if (c[0] === "G") return ["RGB", c[1], c[1], c[1]];
  if (c[0] === "RGB") return ["RGB", c[1], c[2], c[3]];
  const k = c[4];
  return ["RGB", (1 - c[1]) * (1 - k), (1 - c[2]) * (1 - k), (1 - c[3]) * (1 - k)];
}

function toCmyk(value) {
  const c = correctColor(value);
  if (c[0] === "T") return ["CMYK", 0, 0, 0, 0];
  if (c[0] === "G") return ["CMYK", 0, 0, 0, 1 - c[1]];
  if (c[0] === "CMYK") return c;
  const r = c[1];
  const g = c[2];
  const b = c[3];
  const k = 1 - Math.max(r, g, b);
  if (k >= 1) return ["CMYK", 0, 0, 0, 1];
  return ["CMYK", (1 - r - k) / (1 - k), (1 - g - k) / (1 - k), (1 - b - k) / (1 - k), k];
}

function ColorConvert() {
  const o = __namedArgs(arguments, ["colorArray", "cColorspace"]);
  const from = correctColor(o.colorArray);
  const to = String(o.cColorspace);
  if (!colorSpace(to)) return color.black;
  if (from[0] === to) return from;
  if (to === "T") return color.transparent;
  if (to === "G") return toGray(from);
  if (to === "RGB") return toRgb(from);
  return toCmyk(from);
}

function ColorEqual() {
  const o = __namedArgs(arguments, ["colorArray1", "colorArray2"]);
  const left = correctColor(o.colorArray1);
  const right = ColorConvert(o.colorArray2, left[0]);
  if (left.length !== right.length) return false;
  for (let i = 0; i < left.length; i++) {
    if (left[i] !== right[i]) {
      if (typeof left[i] === "number" && typeof right[i] === "number") {
        if (Math.abs(left[i] - right[i]) > 1e-6) return false;
      } else {
        return false;
      }
    }
  }
  return true;
}

color.convert = ColorConvert;
color.equal = ColorEqual;

// The built-in colours and the two functions can't be replaced, but the object takes new colours:
// forms add their own (`color.tabOn = ["RGB", 0.33, 0.53, 0.55]`), as the viewers they were written
// for let them. A write to a built-in is dropped, as a sloppy script's write to a read-only
// property is, and the script goes on. Each document's VM has its own `color`: what one document
// adds, no other sees.
for (const name of Object.keys(color)) {
  const value = color[name];
  Object.defineProperty(color, name, {
    get: function () {
      return value;
    },
    set: function () {},
    enumerable: true,
    configurable: false,
  });
}