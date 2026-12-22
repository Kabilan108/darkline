// toSource() and uneval(): a value's source text, which eval() turns back into an equal value. Forms
// keep their state in hidden text fields this way (`this.getField("state").value = tabs.toSource()`,
// read back with `eval`), in the format of the engine the viewers they were written for run
// (SpiderMonkey): `({a:1, 'b c':[1, , "x"]})`, a top-level object in parentheses so eval reads an
// expression, a string in double quotes with \xHH and \uHHHH escapes, undefined as `(void 0)`.
//
// The walk keeps a stack of its own: however deeply a value nests, it costs heap, never the native
// stack, and every element is counted against the script's own steps. An object met again on its
// own path (a cycle, which here only a getter can make) prints as `{}`, or `[]` for an array, as
// SpiderMonkey prints it; one met again on another path (shared, not cyclic) prints in full.
// Nothing here grants anything: it reads properties and builds a string, under the script's limits.
//
// Every operation here costs the script steps, so the walk does few per element: a string of
// printable ASCII is JSON's own text, and a key is checked by its character codes, not a regular
// expression (one test costs as much as a hundred plain operations).

const __source = (function () {
  // Taken now: a script that replaces them later changes nothing here. call(f, self) is f.call(self).
  const call = Function.prototype.call.bind(Function.prototype.call);
  const keysOf = Object.keys;
  const isArray = Array.isArray;
  const stringify = JSON.stringify;
  const utf8 = TextEncoder.prototype.encode.bind(new TextEncoder());
  const functionText = Function.prototype.toString;
  const charAt = Function.prototype.call.bind(String.prototype.charAt);
  const charCodeAt = Function.prototype.call.bind(String.prototype.charCodeAt);
  const indexOf = Function.prototype.call.bind(String.prototype.indexOf);
  const setHas = Function.prototype.call.bind(Set.prototype.has);
  const setAdd = Function.prototype.call.bind(Set.prototype.add);
  const setDelete = Function.prototype.call.bind(Set.prototype.delete);
  const hex = "0123456789ABCDEF";
  // No prototype: a property a script adds to Object.prototype is no escape here.
  const escapes = Object.assign(Object.create(null), { "\b": "\\b", "\f": "\\f", "\n": "\\n", "\r": "\\r", "\t": "\\t", "\v": "\\v", "\\": "\\\\" });

  function quote(text, mark) {
    if (mark === '"') {
      // Nothing JSON escapes, and nothing outside printable ASCII: JSON's text is the answer.
      const json = stringify(text);
      if (json.length === text.length + 2 && utf8(text).length === text.length && indexOf(text, "\x7f") < 0) return json;
    }
    let out = mark;
    for (let i = 0; i < text.length; i++) {
      const c = charAt(text, i);
      const code = charCodeAt(text, i);
      if (c === mark) out += "\\" + c;
      else if (escapes[c] !== undefined) out += escapes[c];
      else if (code >= 0x20 && code < 0x7f) out += c;
      // NUL too: `\0` before a digit would read as an octal escape, which strict code refuses.
      else if (code < 0x100) out += "\\x" + charAt(hex, code >> 4) + charAt(hex, code & 15);
      else out += "\\u" + charAt(hex, code >> 12) + charAt(hex, (code >> 8) & 15) + charAt(hex, (code >> 4) & 15) + charAt(hex, code & 15);
    }
    return out + mark;
  }

  // A property name printed bare: an identifier of ASCII letters, digits, `_` and `$`, or an array
  // index (below 2^32 - 1). A longer number would read back rounded, so it is quoted.
  function bare(key) {
    const n = key.length;
    if (n === 0) return false;
    const first = charCodeAt(key, 0);
    if (first >= 48 && first <= 57) {
      if (first === 48) return n === 1;
      if (n > 10) return false;
      for (let i = 1; i < n; i++) {
        const c = charCodeAt(key, i);
        if (c < 48 || c > 57) return false;
      }
      return Number(key) < 4294967295;
    }
    for (let i = 0; i < n; i++) {
      const c = charCodeAt(key, i);
      if (!((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95 || c === 36 || (i > 0 && c >= 48 && c <= 57))) return false;
    }
    return true;
  }

  function number(n) {
    return n === 0 && 1 / n < 0 ? "-0" : "" + n;
  }

  // What `v` prints as when the walk doesn't open it, or null for an object it may open.
  function scalar(v) {
    switch (typeof v) {
      case "string":
        return quote(v, '"');
      case "number":
        return number(v);
      case "boolean":
        return v ? "true" : "false";
      case "undefined":
        return "(void 0)";
      case "bigint":
        return "" + v + "n";
      case "symbol":
        return v.description === undefined ? "Symbol()" : "Symbol(" + quote(v.description, '"') + ")";
      case "function":
        return "(" + call(functionText, v) + ")";
      default:
        return v === null ? "null" : null;
    }
  }

  // The walk's own two methods: an object or array whose toSource is one of these is opened here;
  // one with any other (a date's, a regular expression's, an error's, or the script's own) is asked.
  let objectSource;
  let arraySource;

  // `opened`: the value is printed here whatever its own toSource (Object.prototype.toSource called
  // on it), and only what it holds is asked for theirs.
  function walk(value, outermost, opened) {
    const first = scalar(value);
    if (first !== null) return first;
    let out = "";
    const path = new Set();
    // The arrays and objects being printed, innermost last, each with how far it has got.
    const stack = [];
    let next = value;
    let top = outermost;
    for (;;) {
      if (next !== undefined) {
        const v = next;
        next = undefined;
        const method = v === value && opened ? objectSource : v.toSource;
        if (method !== objectSource && method !== arraySource && typeof method === "function") {
          out += call(method, v);
        } else if (setHas(path, v)) {
          out += isArray(v) ? "[]" : "{}";
        } else if (isArray(v)) {
          setAdd(path, v);
          out += "[";
          stack[stack.length] = { v: v, keys: null, n: v.length, i: 0, top: false };
        } else {
          setAdd(path, v);
          const keys = keysOf(v);
          out += top ? "({" : "{";
          stack[stack.length] = { v: v, keys: keys, n: keys.length, i: 0, top: top };
        }
      }
      if (stack.length === 0) return out;
      const frame = stack[stack.length - 1];
      if (frame.i >= frame.n) {
        if (frame.keys === null) {
          // `[1, , 3]`: a hole prints as nothing, and a hole at the end keeps its comma, `[1, ,]`.
          if (frame.n > 0 && !(frame.n - 1 in frame.v)) out += ",";
          out += "]";
        } else {
          out += frame.top ? "})" : "}";
        }
        setDelete(path, frame.v);
        stack.length = stack.length - 1;
        continue;
      }
      const i = frame.i++;
      if (i > 0) out += ", ";
      let item;
      if (frame.keys === null) {
        if (!(i in frame.v)) continue;
        item = frame.v[i];
      } else {
        const key = frame.keys[i];
        out += bare(key) ? key + ":" : quote(key, "'") + ":";
        item = frame.v[key];
      }
      if (typeof item === "string") out += quote(item, '"');
      else if (typeof item === "number") out += number(item);
      else if (typeof item === "object" && item !== null) {
        next = item;
        top = false;
      } else out += scalar(item);
    }
  }

  function install(proto, method) {
    Object.defineProperty(proto, "toSource", { value: method, writable: true, configurable: true, enumerable: false });
    return method;
  }

  objectSource = install(Object.prototype, function toSource() {
    return walk(this, true, true);
  });
  arraySource = install(Array.prototype, function toSource() {
    return walk(this, true, true);
  });
  // A primitive's own toSource prints it boxed, as `(5).toSource()` does in SpiderMonkey. (This
  // engine has no boxed primitives, so only the primitives themselves reach these.)
  install(Number.prototype, function toSource() {
    return "(new Number(" + number(Number(this)) + "))";
  });
  install(String.prototype, function toSource() {
    return "(new String(" + quote(String(this), '"') + "))";
  });
  install(Boolean.prototype, function toSource() {
    return "(new Boolean(" + Boolean(this) + "))";
  });
  install(Date.prototype, function toSource() {
    return "(new Date(" + number(this.getTime()) + "))";
  });
  install(Function.prototype, function toSource() {
    return "(" + call(functionText, this) + ")";
  });
  install(RegExp.prototype, function toSource() {
    return String(this);
  });
  install(Error.prototype, function toSource() {
    return "(new " + String(this.name) + "(" + quote(String(this.message), '"') + "))";
  });

  return {
    uneval: function uneval(value) {
      return walk(value, true, false);
    },
  };
})();