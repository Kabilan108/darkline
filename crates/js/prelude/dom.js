// The document model a PDF script sees: `doc` (also `this` in every script), `Field`, the `event`
// object, `app`, `util`, `color`, `global` and the constants. State lives in Rust; these classes
// are thin, allocation-light views over it. Field objects are cached by name on the document, so
// `getField("x") === getField("x")` holds and a script can hang its own properties off one.
//
// Host bridge names (installed by the Rust side before this module runs):
//   __pdf_get/__pdf_set, __pdf_field_id, __pdf_num_fields, __pdf_nth_field, __pdf_get_array,
//   __pdf_check, __pdf_is_checked, __pdf_default_checked, __pdf_doc_get/__pdf_doc_set,
//   __pdf_info, __pdf_alert, __pdf_response, __pdf_beep, __pdf_launch, __pdf_menu,
//   __pdf_focus, __pdf_calculate_now, __pdf_reset, __pdf_print, __pdf_submit, __pdf_goto,
//   __pdf_now, __pdf_random, __pdf_publish_event, __pdf_ocg_count, __pdf_ocg_name,
//   __pdf_ocg_state, __pdf_ocg_init_state, __pdf_ocg_locked, __pdf_ocg_set_state.

// Read/write codes shared with shadow.rs. Keep the two lists in step.
const K_VALUE = 0;
const K_VALUESTRING = 1;
const K_DEFAULT = 2;
const K_DISPLAY = 3;
const K_READONLY = 4;
const K_REQUIRED = 5;
const K_TEXTCOLOR = 6;
const K_FILLCOLOR = 7;
const K_STROKECOLOR = 8;
const K_TEXTSIZE = 9;
const K_NUMITEMS = 10;
const K_INDICES = 11;
const K_EXPORTS = 12;
const K_CHARLIMIT = 13;
const K_MULTILINE = 14;
const K_PASSWORD = 15;
const K_COMB = 16;
const K_EDITABLE = 17;
const K_NAME = 18;
const K_TYPE = 19;
const K_PAGE = 20;
const K_RECT = 21;
const K_BORDERSTYLE = 22;
const K_LINEWIDTH = 23;
const K_ALIGN = 24;
const K_USERNAME = 25;
const K_HIDDEN = 26;
const K_COMMIT = 27;
const K_MULTISELECT = 28;
const K_CALCORDER = 29;
const K_RADIOS = 30;
const K_CAPTION = 31;
const K_OPTIONS = 32;
const K_CHECK = 33;
const K_FONT = 34;

const FID = new WeakMap();
let currentEvent = null;

// The clock and randomness are the host's, memoized per event: a replay asks the same questions
// and gets the same answers, which is what makes a paused event resumable bit for bit.
Math.random = function () {
  return __pdf_random();
};
Date.now = function () {
  return __pdf_now();
};

function denied(message) {
  const error = new Error(message);
  error.name = "NotAllowedError";
  return error;
}

function must(ok, message) {
  if (!ok) throw denied(message);
  return ok;
}

function read(self, code) {
  return __pdf_get(FID.get(self), code);
}

function write(self, code, value) {
  return __pdf_set(FID.get(self), code, value);
}

function toNumber(value) {
  const n = Number(value);
  return isNaN(n) ? 0 : n;
}

class Field {
  constructor(name, id) {
    FID.set(this, id);
    this._name = name;
  }

  get name() {
    return this._name;
  }

  get type() {
    return read(this, K_TYPE);
  }

  get value() {
    return read(this, K_VALUE);
  }

  set value(value) {
    must(write(this, K_VALUE, value), "This document is certified read-only; its fields cannot change (" + this._name + ").");
  }

  get valueAsString() {
    return read(this, K_VALUESTRING);
  }

  set valueAsString(value) {
    // Presentation only, exactly as the reference viewer: /V keeps the raw value.
    must(write(this, K_VALUESTRING, value), "This document is certified read-only; its fields cannot change.");
  }

  get defaultValue() {
    return read(this, K_DEFAULT);
  }

  set defaultValue(value) {
    must(write(this, K_DEFAULT, value), "This document is certified read-only; its fields cannot change.");
  }

  get display() {
    return read(this, K_DISPLAY);
  }

  set display(value) {
    must(write(this, K_DISPLAY, value), "This document is certified read-only; its fields cannot change.");
  }

  get hidden() {
    return read(this, K_HIDDEN);
  }

  set hidden(value) {
    must(write(this, K_HIDDEN, value), "This document is certified read-only; its fields cannot change.");
  }

  get readonly() {
    return read(this, K_READONLY);
  }

  set readonly(value) {
    must(write(this, K_READONLY, value), "This document is certified read-only; its fields cannot change.");
  }

  get readOnly() {
    return read(this, K_READONLY);
  }

  set readOnly(value) {
    must(write(this, K_READONLY, value), "This document is certified read-only; its fields cannot change.");
  }

  get required() {
    return read(this, K_REQUIRED);
  }

  set required(value) {
    must(write(this, K_REQUIRED, value), "This document is certified read-only; its fields cannot change.");
  }

  get textColor() {
    return read(this, K_TEXTCOLOR);
  }

  set textColor(value) {
    must(write(this, K_TEXTCOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get fgColor() {
    return read(this, K_TEXTCOLOR);
  }

  set fgColor(value) {
    must(write(this, K_TEXTCOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get fillColor() {
    return read(this, K_FILLCOLOR);
  }

  set fillColor(value) {
    must(write(this, K_FILLCOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get bgColor() {
    return read(this, K_FILLCOLOR);
  }

  set bgColor(value) {
    must(write(this, K_FILLCOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get strokeColor() {
    return read(this, K_STROKECOLOR);
  }

  set strokeColor(value) {
    must(write(this, K_STROKECOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get borderColor() {
    return read(this, K_STROKECOLOR);
  }

  set borderColor(value) {
    must(write(this, K_STROKECOLOR, value), "This document is certified read-only; its fields cannot change.");
  }

  get textSize() {
    return read(this, K_TEXTSIZE);
  }

  set textSize(value) {
    must(write(this, K_TEXTSIZE, toNumber(value)), "This document is certified read-only; its fields cannot change.");
  }

  get textFont() {
    // The /DA font as a resource name; scripts read it but a form's look is the document's.
    return read(this, K_FONT);
  }

  get alignment() {
    return read(this, K_ALIGN);
  }

  set alignment(value) {
    must(write(this, K_ALIGN, toNumber(value)), "This document is certified read-only; its fields cannot change.");
  }

  get borderStyle() {
    return read(this, K_BORDERSTYLE);
  }

  get lineWidth() {
    return read(this, K_LINEWIDTH);
  }

  get rect() {
    return read(this, K_RECT);
  }

  get page() {
    return read(this, K_PAGE);
  }

  get charLimit() {
    return read(this, K_CHARLIMIT);
  }

  get multiline() {
    return read(this, K_MULTILINE);
  }

  get password() {
    return read(this, K_PASSWORD);
  }

  get comb() {
    return read(this, K_COMB);
  }

  get editable() {
    return read(this, K_EDITABLE);
  }

  get userName() {
    return read(this, K_USERNAME);
  }

  get numItems() {
    return read(this, K_NUMITEMS);
  }

  get exportValues() {
    return read(this, K_EXPORTS);
  }

  get currentValueIndices() {
    return read(this, K_INDICES);
  }

  set currentValueIndices(value) {
    must(write(this, K_INDICES, value), "This document is certified read-only; its fields cannot change.");
  }

  get commitOnSelChange() {
    return read(this, K_COMMIT);
  }

  get multipleSelection() {
    return read(this, K_MULTISELECT);
  }

  get calcOrderIndex() {
    return read(this, K_CALCORDER);
  }

  get radiosInUnison() {
    return read(this, K_RADIOS);
  }

  get doc() {
    return doc;
  }

  getArray() {
    const names = __pdf_get_array(FID.get(this));
    if (!names) return null;
    const out = [];
    for (let i = 0; i < names.length; i++) {
      const field = doc.getField(names[i]);
      if (field) out.push(field);
    }
    return out.length === 0 ? null : out;
  }

  isBoxChecked() {
    const o = __namedArgs(arguments, ["nWidget"]);
    return __pdf_is_checked(FID.get(this), toNumber(o.nWidget));
  }

  defaultIsChecked() {
    const o = __namedArgs(arguments, ["nWidget"]);
    return __pdf_default_checked(FID.get(this), toNumber(o.nWidget));
  }

  checkThisBox() {
    const o = __namedArgs(arguments, ["nWidget", "bCheckIt"]);
    const checked = o.bCheckIt === undefined ? true : !!o.bCheckIt;
    must(__pdf_check(FID.get(this), toNumber(o.nWidget), checked), "This document is certified read-only; its fields cannot change.");
  }

  getItemAt() {
    const o = __namedArgs(arguments, ["nIdx", "bExportValue"]);
    const index = toNumber(o.nIdx);
    const options = read(this, K_OPTIONS);
    if (!options || index < 0 || index >= options.length) return "";
    return o.bExportValue ? options[index][0] : options[index][1];
  }

  setItems() {
    const o = __namedArgs(arguments, ["oArray"]);
    must(write(this, K_OPTIONS, o.oArray), "This document is certified read-only; its fields cannot change.");
  }

  insertItemAt(index, item) {
    const options = read(this, K_OPTIONS);
    const list = options ? options.slice(0) : [];
    let at = index;
    let pair;
    if (__isNamedArgs(arguments, ["cName", "cExport", "nIdx"])) {
      const o = arguments[0];
      at = o.nIdx === undefined ? 0 : toNumber(o.nIdx);
      const name = o.cName === undefined || o.cName === null ? "" : String(o.cName);
      const exp = o.cExport === undefined || o.cExport === null ? name : String(o.cExport);
      pair = [exp, name];
    } else {
      pair = item !== null && item !== undefined && item.length !== undefined ? [String(item[0]), String(item[1])] : [String(item), String(item)];
    }
    list.splice(at, 0, pair);
    must(write(this, K_OPTIONS, list), "This document is certified read-only; its fields cannot change.");
  }

  deleteItemAt() {
    const o = __namedArgs(arguments, ["nIdx"]);
    const options = read(this, K_OPTIONS);
    if (!options) return;
    const list = options.slice(0);
    list.splice(toNumber(o.nIdx), 1);
    must(write(this, K_OPTIONS, list), "This document is certified read-only; its fields cannot change.");
  }

  clearItems() {
    must(write(this, K_OPTIONS, []), "This document is certified read-only; its fields cannot change.");
  }

  buttonGetCaption() {
    const o = __namedArgs(arguments, ["nFace"]);
    return o.nFace === undefined || toNumber(o.nFace) === 0 ? read(this, K_CAPTION) : "";
  }

  buttonSetCaption() {
    const o = __namedArgs(arguments, ["cCaption", "nFace"]);
    if (o.nFace === undefined || toNumber(o.nFace) === 0) {
      must(write(this, K_CAPTION, o.cCaption === undefined || o.cCaption === null ? "" : String(o.cCaption)), "This document is certified read-only; its fields cannot change.");
    }
  }

  setFocus() {
    __pdf_focus(this._name);
  }

  setAction() {
    const o = __namedArgs(arguments, ["cTrigger", "cScript"]);
    // In-memory only: a document cannot add behaviour to itself. Kept so a form that registers
    // its own handler does not fail.
    this._actions = this._actions || [];
    this._actions.push([String(o.cTrigger), String(o.cScript)]);
  }

  browseForFileToSubmit() {
    throw denied("A script cannot browse the file system.");
  }

  signatureGetModDate() {
    return "";
  }

  signatureGetName() {
    return "";
  }

  signatureInfo() {
    return null;
  }

  signatureValidate() {
    return false;
  }

  setLock() {}

  getLock() {
    return null;
  }
}

class OCG {
  constructor(index, name) {
    this._i = index;
    this._name = name;
  }

  get name() {
    return this._name;
  }

  get state() {
    return __pdf_ocg_state(this._i);
  }

  set state(value) {
    __pdf_ocg_set_state(this._i, !!value);
  }

  get initState() {
    return __pdf_ocg_init_state(this._i);
  }

  get locked() {
    return __pdf_ocg_locked(this._i);
  }
}

class Doc {
  constructor() {
    this._fields = Object.create(null);
    this._actions = null;
    this.calculate = true;
    this.delay = false;
  }

  get numPages() {
    return __pdf_doc_get(0);
  }

  get pageNum() {
    return __pdf_doc_get(1);
  }

  set pageNum(page) {
    __pdf_doc_set(1, toNumber(page));
  }

  get numFields() {
    return __pdf_num_fields();
  }

  getNthFieldName() {
    const o = __namedArgs(arguments, ["nIndex"]);
    const n = toNumber(o.nIndex);
    if (n < 0 || n >= __pdf_num_fields()) return null;
    return __pdf_nth_field(n);
  }

  getField() {
    const o = __namedArgs(arguments, ["cName"]);
    const key = o.cName;
    if (typeof key !== "string") throw new TypeError("getField's name must be a string.");
    let field = this._fields[key];
    if (field !== undefined) return field;
    const id = __pdf_field_id(key);
    if (id < 0) return null;
    field = new Field(__pdf_name_of(id), id);
    this._fields[key] = field;
    this._fields[field._name] = field;
    return field;
  }

  calculateNow() {
    __pdf_calculate_now();
  }

  resetForm() {
    const o = __namedArgs(arguments, ["aFields"]);
    const fields = o.aFields;
    let list = null;
    if (fields !== undefined && fields !== null) {
      if (typeof fields === "string") list = [fields];
      else if (fields.length !== undefined) {
        list = [];
        for (let i = 0; i < fields.length; i++) {
          if (typeof fields[i] === "string") list.push(fields[i]);
          else {
            list = null;
            break;
          }
        }
      }
    }
    __pdf_reset(list);
  }

  print() {
    const o = __namedArgs(arguments, [
      "bUI",
      "nStart",
      "nEnd",
      "bSilent",
      "bShrinkToFit",
      "bPrintAsImage",
      "bReverse",
      "bAnnotations",
      "printParams",
    ]);
    const pp = o.printParams && typeof o.printParams === "object" ? o.printParams : o;
    __pdf_print(toNumber(pp.nStart), toNumber(pp.nEnd));
  }

  submitForm() {
    // Positional (url, bFDF, bEmpty, fields, ...) or named-parameter object
    // ({ cURL, cSubmitAs, aFields, bEmpty, bGet, ... }), mapped into Table 237's flags.
    const o = __namedArgs(arguments, [
      "cURL",
      "bFDF",
      "bEmpty",
      "aFields",
      "bGet",
      "bAnnotations",
      "bXML",
      "bIncrChanges",
      "bPDF",
      "bCanonical",
      "bExclNonUserAnnots",
      "bExclFKey",
      "cPassword",
      "bEmbedForm",
      "oJavaScript",
      "cSubmitAs",
      "bInclRmStore",
      "cCharset",
    ]);
    const list = [];
    if (o.aFields && o.aFields.length !== undefined) {
      for (let i = 0; i < o.aFields.length; i++) list.push(String(o.aFields[i]));
    }
    let flags = 0;
    if (o.bFDF) flags |= 1;
    if (o.bEmpty) flags |= 2;
    if (o.bGet) flags |= 8;
    if (o.bIncrChanges) flags |= 16;
    if (o.bXML) flags |= 32;
    if (o.bPDF) flags |= 256;
    const as = String(o.cSubmitAs || "").toUpperCase();
    if (as === "HTML") flags |= 4;
    else if (as === "XFDF") flags |= 32;
    else if (as === "PDF") flags |= 256;
    if (o.bCanonical) flags |= 64;
    if (o.bAnnotations) flags |= 128;
    if (o.bExclNonUserAnnots) flags |= 512;
    if (o.bExclFKey) flags |= 1024;
    if (o.bEmbedForm) flags |= 2048;
    const target = o.cURL === undefined || o.cURL === null ? "" : String(o.cURL);
    __pdf_submit(target, list, flags);
  }

  mailDoc() {
    __namedArgs(arguments, ["bUI", "cTo", "cCc", "cBcc", "cSubject", "cMsg"]);
    throw denied("A script cannot send mail.");
  }

  mailForm() {
    __namedArgs(arguments, ["bUI", "cTo", "cCc", "cBcc", "cSubject", "cMsg"]);
    throw denied("A script cannot send mail.");
  }

  gotoNamedDest() {
    const o = __namedArgs(arguments, ["cName"]);
    __pdf_goto(o.cName === undefined || o.cName === null ? "" : String(o.cName));
  }

  getPrintParams() {
    return {
      nStart: 0,
      nEnd: __pdf_doc_get(0) - 1,
      bShrinkToFit: true,
      bPrintAsImage: false,
      bReverse: false,
      bAnnotations: true,
      printRange: 0,
      interactive: true,
    };
  }

  get info() {
    const info = {};
    const keys = ["title", "author", "subject", "keywords", "creator", "producer", "creationdate", "moddate"];
    for (let i = 0; i < keys.length; i++) info[keys[i]] = __pdf_info(keys[i]);
    return info;
  }

  // Whether the person has unsaved changes (the host's word, never a script's): setting it neither
  // asks for a save nor keeps one from being asked for.
  get dirty() {
    return __pdf_doc_get(7);
  }

  set dirty(value) {}

  get documentFileName() {
    return __pdf_info("filename");
  }

  get path() {
    return "";
  }

  set path(value) {
    throw denied("A document's path is not exposed to its scripts.");
  }

  get zoom() {
    return 100;
  }

  set zoom(value) {
    __pdf_doc_set(2, toNumber(value));
  }

  get zoomType() {
    return "NoVary";
  }

  set zoomType(value) {
    __pdf_doc_set(3, String(value));
  }

  get baseURL() {
    return "";
  }

  get metadata() {
    return null;
  }

  get filesize() {
    return __pdf_doc_get(4);
  }

  get layout() {
    return "SinglePage";
  }

  get xfa() {
    return null;
  }

  get hostContainer() {
    return null;
  }

  get icons() {
    return {};
  }

  get sounds() {
    return {};
  }

  get templates() {
    return {};
  }

  get dataObjects() {
    return {};
  }

  syncAnnotScan() {}

  getPageBox() {
    __namedArgs(arguments, ["cBox", "nPage"]);
    return [0, 0, __pdf_doc_get(5) || 0, __pdf_doc_get(6) || 0];
  }

  getOCGs() {
    __namedArgs(arguments, ["nPage"]);
    const n = __pdf_ocg_count();
    if (n === 0) return null;
    const out = [];
    for (let i = 0; i < n; i++) out.push(new OCG(i, __pdf_ocg_name(i)));
    return out;
  }

  getPageRotation() {
    __namedArgs(arguments, ["nPage"]);
    return 0;
  }

  getPageNumWords() {
    __namedArgs(arguments, ["nPage"]);
    return 0;
  }

  getPageNthWord() {
    __namedArgs(arguments, ["nPage", "nWord", "bStrip"]);
    return "";
  }

  extractPages() {}

  addAnnot() {}

  addField() {}

  removeField() {}

  addScript() {
    __namedArgs(arguments, ["cName", "cScript"]);
    throw denied("A script cannot add scripts to its document.");
  }

  removeScript() {
    __namedArgs(arguments, ["cName"]);
    throw denied("A script cannot change its document's scripts.");
  }

  saveAs() {
    __namedArgs(arguments, ["cPath", "cConvID", "cFS", "bCopy", "bPromptToOverwrite"]);
    throw denied("A script cannot save a document.");
  }

  closeDoc() {
    __namedArgs(arguments, ["bNoSave"]);
    throw denied("A script cannot close its document.");
  }

  getURL() {
    __namedArgs(arguments, ["cURL", "bAppend"]);
    throw denied("A script cannot read a file by URL.");
  }

  importAnFDF() {
    __namedArgs(arguments, ["cPath"]);
    throw denied("A script cannot import data.");
  }

  importAnXFDF() {
    __namedArgs(arguments, ["cPath"]);
    throw denied("A script cannot import data.");
  }

  importTextData() {
    __namedArgs(arguments, ["cPath", "nRow"]);
    throw denied("A script cannot import data.");
  }

  exportAsFDF() {
    __namedArgs(arguments, ["bAllFields", "bNoAP", "aFields", "bFlags", "cPath", "bAnnotations"]);
    throw denied("A script cannot export data.");
  }

  exportAsXFDF() {
    __namedArgs(arguments, ["bAllFields", "bNoAP", "aFields", "cPath", "bAnnotations"]);
    throw denied("A script cannot export data.");
  }

  exportAsText() {
    __namedArgs(arguments, ["bNoHeadline", "aFields", "cPath"]);
    throw denied("A script cannot export data.");
  }

  exportDataObject() {
    __namedArgs(arguments, ["cName", "cDIPath", "bAllowAuth", "nLaunch"]);
    throw denied("A script cannot export data.");
  }

  createDataObject() {
    throw denied("A script cannot create data objects.");
  }

  openDataObject() {
    throw denied("A script cannot open data objects.");
  }

  setDataObjectContents() {
    throw denied("A script cannot write data objects.");
  }

  addWatermarkFromText() {}

  addWatermarkFromFile() {}

  addThumbnails() {}
}

const doc = new Doc();

// ---- app ----

const timerTable = Object.create(null);
let timerSeq = 1;
let timerLive = 0;

function timerArm(kind, expression, delay, repeat) {
  if (typeof expression !== "function") return null;
  if (timerLive >= 16) return null;
  let ms = Math.floor(toNumber(delay));
  if (!isFinite(ms) || ms < 50) ms = 50;
  const id = timerSeq++;
  timerTable[id] = { id: id, fn: expression, at: __pdf_now() + ms, every: repeat ? ms : 0, kind: kind };
  timerLive++;
  return id;
}

class App {
  get viewerType() {
    return "Reader";
  }
  get viewerVariation() {
    return "Full";
  }
  get viewerVersion() {
    return 11;
  }
  get formsVersion() {
    return 11;
  }
  get language() {
    return "ENU";
  }
  get platform() {
    return "UNIX";
  }
  get activeDocs() {
    return [doc];
  }
  get plugIns() {
    return [];
  }
  get numPlugIns() {
    return 0;
  }
  get constants() {
    return { align: { left: 0, center: 1, right: 2, top: 3, bottom: 4 } };
  }
  get calculate() {
    return doc.calculate;
  }
  set calculate(value) {
    doc.calculate = !!value;
  }

  alert() {
    const o = __namedArgs(arguments, ["cMsg", "nIcon", "nType", "cTitle", "oDoc", "oCheckbox"]);
    const message = o.cMsg;
    if (message === undefined || message === null || message === "") return 0;
    const text = typeof message === "string" ? message : String(message);
    const shown = o.cTitle === undefined || o.cTitle === null ? "" : String(o.cTitle);
    const kind = toNumber(o.nIcon);
    const buttons = toNumber(o.nType);
    const answer = __pdf_alert(shown, text, kind, buttons);
    // A confirmation reports Yes/No (4/3); a plain alert reports OK/Cancel.
    if (buttons >= 2) return answer === 2 ? 3 : 4;
    return answer;
  }

  response() {
    const o = __namedArgs(arguments, ["cQuestion", "cTitle", "cDefault", "bPassword", "cLabel"]);
    const q = o.cQuestion !== undefined && o.cQuestion !== null ? o.cQuestion : o.cLabel;
    const answer = __pdf_response(
      q === undefined || q === null ? "" : String(q),
      o.cTitle === undefined || o.cTitle === null ? "" : String(o.cTitle),
      o.cDefault === undefined || o.cDefault === null ? "" : String(o.cDefault),
      !!o.bPassword,
    );
    if (answer === null || answer === undefined) return null;
    return String(answer);
  }

  beep() {
    __pdf_beep();
  }

  launchURL() {
    const o = __namedArgs(arguments, ["cURL", "bNewFrame"]);
    __pdf_launch(o.cURL === undefined || o.cURL === null ? "" : String(o.cURL));
  }

  execMenuItem() {
    const o = __namedArgs(arguments, ["cMenuItem", "oDoc"]);
    return __pdf_menu(o.cMenuItem === undefined || o.cMenuItem === null ? "" : String(o.cMenuItem));
  }

  setTimeOut() {
    const o = __namedArgs(arguments, ["cExpr", "nMilliseconds"]);
    return timerArm("timeout", o.cExpr, o.nMilliseconds, false);
  }

  clearTimeOut() {
    const o = __namedArgs(arguments, ["oTime"]);
    const raw = o.oTime;
    const key = typeof raw === "object" && raw !== null ? raw.id : raw;
    if (timerTable[key]) {
      delete timerTable[key];
      timerLive--;
    }
  }

  setInterval() {
    const o = __namedArgs(arguments, ["cExpr", "nMilliseconds"]);
    return timerArm("interval", o.cExpr, o.nMilliseconds, true);
  }

  clearInterval() {
    this.clearTimeOut.apply(this, arguments);
  }

  openDoc() {
    __namedArgs(arguments, ["cPath", "oDoc", "cFS", "bHidden", "bUseConv", "cDest"]);
    throw denied("A script cannot open another document.");
  }

  newDoc() {
    __namedArgs(arguments, ["nWidth", "nHeight"]);
    throw denied("A script cannot create documents.");
  }

  openFDF() {
    __namedArgs(arguments, ["cPath"]);
    throw denied("A script cannot open FDF data.");
  }

  browseForDoc() {
    __namedArgs(arguments, ["bSave", "cFilenameInit", "cFSInit"]);
    throw denied("A script cannot browse the file system.");
  }

  trustedFunction() {
    throw denied("A script cannot gain privileges.");
  }

  beginPriv() {
    throw denied("A script cannot gain privileges.");
  }

  endPriv() {
    throw denied("A script cannot gain privileges.");
  }

  mailMsg() {
    __namedArgs(arguments, ["bUI", "cTo", "cCc", "cBcc", "cSubject", "cMsg"]);
    throw denied("A script cannot send mail.");
  }

  popUpMenu() {
    return null;
  }

  popUpMenuEx() {
    return null;
  }

  addMenuItem() {}

  removeMenuItem() {}

  execDialog() {
    return null;
  }
}

const app = new App();

function timerList() {
  const out = [];
  for (const key in timerTable) {
    const timer = timerTable[key];
    out.push({ id: timer.id, at: timer.at });
  }
  return out;
}

function fireTimer(id) {
  const timer = timerTable[id];
  if (!timer) return;
  if (timer.every > 0) timer.at = __pdf_now() + timer.every;
  else {
    delete timerTable[id];
    timerLive--;
  }
  timer.fn.call(doc);
}

// ---- the event object ----

const EVENT_PROTO = Object.create(Object.prototype);

function makeEvent(spec) {
  const event = Object.create(EVENT_PROTO);
  event.name = spec.name === undefined ? "" : String(spec.name);
  event.type = spec.type === undefined ? "Field" : String(spec.type);
  event.targetName = spec.targetName === undefined ? "" : String(spec.targetName);
  event.target = event.targetName === "" ? doc : doc.getField(event.targetName) || doc;
  event.source = event.target;
  event.value = spec.value === undefined ? "" : spec.value;
  event.change = spec.change === undefined ? "" : spec.change;
  event.changeEx = spec.changeEx === undefined ? null : spec.changeEx;
  event.rc = spec.rc === undefined ? true : !!spec.rc;
  event.willCommit = !!spec.willCommit;
  event.commitKey = spec.commitKey === undefined ? 0 : spec.commitKey;
  event.keyDown = !!spec.keyDown;
  event.fieldFull = !!spec.fieldFull;
  event.selStart = spec.selStart === undefined ? -1 : spec.selStart;
  event.selEnd = spec.selEnd === undefined ? -1 : spec.selEnd;
  event.shift = !!spec.shift;
  event.modifier = !!spec.modifier;
  event.richValue = [];
  event.richChange = [];
  event.richChangeEx = [];
  currentEvent = event;
  __pdf_publish_event(event);
  return event;
}

function mergeChange(value, change, selStart, selEnd) {
  const text = value === undefined || value === null ? "" : String(value);
  const insert = change === undefined || change === null ? "" : String(change);
  const start = selStart >= 0 ? selStart : 0;
  const end = selEnd >= 0 && selEnd <= text.length ? selEnd : text.length;
  return text.substring(0, start) + insert + text.substring(end);
}

// ---- global ----

const globalScope = Object.create(null);
globalScope.setPersistent = function () {
  return true;
};

// ---- the document's globals ----

// A document-level script's global object is the document: `this.x = 1` there makes `x` a global,
// and `var y` is `this.y`. The bundle declares each such name and binds it here, so the property
// and the binding are one. The document's own properties and methods keep their meaning: a name
// the document already has is never rebound (the bundle leaves them out too; this is the guard).
const boundGlobals = Object.create(null);

function docGlobal(name, get, set) {
  if (!(name in boundGlobals) && name in doc) return;
  boundGlobals[name] = true;
  Object.defineProperty(doc, name, { get: get, set: set, configurable: true, enumerable: true });
}

// Every name the document object has, its prototype chain's included.
function docMembers() {
  const out = [];
  for (let o = doc; o !== null; o = Object.getPrototypeOf(o)) {
    const names = Object.getOwnPropertyNames(o);
    for (let i = 0; i < names.length; i++) out.push(names[i]);
  }
  return out;
}

// ---- eval ----

// A direct `eval(source)`, which compat.rs rewrites to `__evalAt(this, scope, strict)(source)`: the
// code runs with the caller's `this`, reaches the caller's bindings through `scope`, and keeps its
// declarations to itself when the caller is strict (dispatch.rs `eval`).
function evalAt(self, scope, strict) {
  return function (source) {
    return typeof source === "string" ? __pdf_eval(source, scope, self, strict === true) : source;
  };
}

// `eval` called as a value (`var e = eval; e(s)`): the document's scope, and the document as `this`.
function globalEval(source) {
  return typeof source === "string" ? __pdf_eval(source, undefined, doc, false) : source;
}

// ---- exports ----

const docGetField = function () {
  return doc.getField.apply(doc, arguments);
};

return {
  doc: doc,
  Doc: Doc,
  Field: Field,
  app: app,
  util: util,
  color: color,
  ColorConvert: ColorConvert,
  ColorEqual: ColorEqual,
  display: display,
  border: border,
  Border: Border,
  highlight: highlight,
  position: position,
  scaleHow: scaleHow,
  scaleWhen: scaleWhen,
  style: style,
  zoomtype: zoomtype,
  font: font,
  cursor: cursor,
  trans: trans,
  escape: __escape,
  unescape: __unescape,
  getField: docGetField,
  numFields: function () {
    return doc.numFields;
  },
  getNthFieldName: function () {
    return doc.getNthFieldName.apply(doc, arguments);
  },
  calculateNow: function () {
    doc.calculateNow();
  },
  resetForm: function () {
    doc.resetForm.apply(doc, arguments);
  },
  printDoc: function () {
    doc.print.apply(doc, arguments);
  },
  gotoNamedDest: function () {
    doc.gotoNamedDest.apply(doc, arguments);
  },
  AFMergeChange: AFMergeChange,
  AFMakeNumber: AFMakeNumber,
  AFExtractNums: AFExtractNums,
  AFMakeArrayFromList: AFMakeArrayFromList,
  AFSimple: AFSimple,
  AFSimple_Calculate: AFSimple_Calculate,
  AFNumber_Format: AFNumber_Format,
  AFNumber_Keystroke: AFNumber_Keystroke,
  AFPercent_Format: AFPercent_Format,
  AFPercent_Keystroke: AFPercent_Keystroke,
  AFDate_Format: AFDate_Format,
  AFDate_FormatEx: AFDate_FormatEx,
  AFDate_Keystroke: AFDate_Keystroke,
  AFDate_KeystrokeEx: AFDate_KeystrokeEx,
  AFTime_Format: AFTime_Format,
  AFTime_FormatEx: AFTime_FormatEx,
  AFTime_Keystroke: AFTime_Keystroke,
  AFTime_KeystrokeEx: AFTime_KeystrokeEx,
  AFSpecial_Format: AFSpecial_Format,
  AFSpecial_Keystroke: AFSpecial_Keystroke,
  AFSpecial_KeystrokeEx: AFSpecial_KeystrokeEx,
  AFRange_Validate: AFRange_Validate,
  AFParseDateEx: AFParseDateEx,
  AFExactMatch: AFExactMatch,
  AFDateHorizon: AFDateHorizon,
  AFParseDateOrder: AFParseDateOrder,
  AFParseTime: AFParseTime,
  eMailValidate: eMailValidate,
  __mkEvent: makeEvent,
  __docGlobal: docGlobal,
  __docMembers: docMembers,
  __evalAt: evalAt,
  eval: globalEval,
  uneval: __source.uneval,
  __merge: mergeChange,
  __timers: timerList,
  __fireTimer: fireTimer,
  global: globalScope,
  __global: globalScope,
};