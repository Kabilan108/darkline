//! End-to-end script events, through the same `EditDoc` the editor uses.

use std::collections::BTreeMap;
use std::sync::Arc;

use reader_core::{CancelToken, Document, RenderRequest};
use reader_js::{JsSession, KeystrokeOutcome, PromptAnswers};
use reader_ops::Bytes;
use reader_ops::action::{ActionEffect, ActionHost, DocViewState, HostPrompt, PromptAnswer};
use reader_ops::edit::EditDoc;
use reader_ops::edit::form_author::{ButtonImage, FieldKindSpec, FieldSpec, WidgetLook};
use reader_ops::edit::forms::{self, ColorSpec, F_HIDDEN, Value};
use reader_ops::edit::script_author::{FieldScriptEvent, PageScriptEvent};
use reader_ops::edit::{self, Op, SaveMode, SaveOptions};
use reader_ops::pdf::{Dict, Obj};

// ---------- fixtures ----------

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\r' => {}
            '\n' => out.push('\n'),
            _ => out.push(c),
        }
    }
    out
}

fn action(code: &str) -> String {
    format!("<< /S /JavaScript /JS ({}) >>", esc(code))
}

fn pdf(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f\r\n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn open(bytes: Vec<u8>) -> EditDoc {
    edit::open(Arc::new(Bytes::Owned(bytes)), None, None).unwrap()
}

/// An invoice form: qty and price typed by the user, subtotal multiplied without a `var`, total as
/// `AFSimple_Calculate("SUM", …)` formatted as dollars. `/CO` lists subtotal then total.
fn invoice() -> Vec<u8> {
    let objects = vec![
        // 1 catalog
        r#"<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript 14 0 R >> /AcroForm << /Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] /CO [7 0 R 9 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 10 0 R >> >> >> >>"#.to_string(),
        // 2 pages
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        // 3 page
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R 9 0 R] >>"#.to_string(),
        // 4 contents
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        // 5 qty
        format!(
            "<< /FT /Tx /T (qty) /V (2) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /K {} /F {} >> >>",
            action(r#"event.rc = /^[0-9]*$/.test(event.change);"#),
            action(r#"AFNumber_Format(2, 0, 0, 0, "", false);"#)
        ),
        // 6 price
        format!(
            "<< /FT /Tx /T (price) /V (12.345) /Type /Annot /Subtype /Widget /Rect [20 670 120 690] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /K {} /F {} >> >>",
            action(r#"event.rc = /^[0-9.]*$/.test(event.change);"#),
            action(r#"AFNumber_Format(2, 0, 0, 0, "", false);"#)
        ),
        // 7 subtotal
        format!("<< /FT /Tx /T (subtotal) /V (0) /AA << /C {} >> >>", action(r#"subtotal = num("qty") * num("price"); event.value = subtotal;"#)),
        // 8 tax
        r#"<< /FT /Tx /T (tax) /V (0) >>"#.to_string(),
        // 9 total
        format!(
            "<< /FT /Tx /T (total) /V (0) /Type /Annot /Subtype /Widget /Rect [20 600 220 620] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /C {} /F {} >> >>",
            action(r#"AFSimple_Calculate("SUM", ["subtotal", "tax"]);"#),
            action(r#"AFNumber_Format(2, 0, 2, 0, "$", true);"#)
        ),
        // 10 Helvetica
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        // 11 document helper
        action(r#"function num(name) { var f = getField(name); var n = f ? f.value : 0; return parseFloat(n) || 0; }"#),
        // 12 open action (none: the test drives the events)
        r#"null"#.to_string(),
        // 13 unused
        r#"null"#.to_string(),
        // 14 name tree
        r#"<< /Names [(init) 11 0 R] >>"#.to_string(),
    ];
    pdf(&objects)
}

/// `/DocMDP /P = 1`: certified, no changes allowed at all. The signature dictionary carries the
/// `/ByteRange` and non-zero `/Contents` that make it structurally signed (`forms::certification`).
fn certified_read_only() -> Vec<u8> {
    certified_read_only_with(r#"this.getField("target").value = "after"; event.value = "after";"#)
}

/// A certified read-only document whose `user` field runs `script` as its `/C` handler.
fn certified_read_only_with(script: &str) -> Vec<u8> {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP << /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 /V /1.2 >> >>] >> >> /Names << /JavaScript 11 0 R >> /AcroForm << /Fields [5 0 R 6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        // 5 target field written by the script
        r#"<< /FT /Tx /T (target) /V (before) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) >>"#.to_string(),
        // 6 user field whose calculate runs the script
        format!("<< /FT /Tx /T (user) /V () /AA << /C {} >> >>", action(script)),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        r#"null"#.to_string(),
        r#"null"#.to_string(),
        r#"null"#.to_string(),
        // 11 name tree (empty)
        r#"<< /Names [] >>"#.to_string(),
    ];
    pdf(&objects)
}

fn field_value(doc: &EditDoc, name: &str) -> Value {
    forms::fields(doc)
        .into_iter()
        .find(|f| f.name == name)
        .map(|f| f.value)
        .unwrap()
}

fn text_value(doc: &EditDoc, name: &str) -> String {
    match field_value(doc, name) {
        Value::Text(text) => text,
        other => panic!("{name} is not a text field: {other:?}"),
    }
}

// ---------- a headless host ----------

#[derive(Default)]
struct Host {
    /// Answers the caller already has, by prompt id.
    answers: BTreeMap<u32, PromptAnswer>,
    /// When set, every prompt is answered with this (a synchronous host).
    automatic: Option<PromptAnswer>,
    seen: Vec<(u32, HostPrompt)>,
    effects: Vec<ActionEffect>,
    /// The window a test pretends is showing (None: a one-page document at page 0).
    view: Option<DocViewState>,
}

impl ActionHost for Host {
    fn doc_view(&self) -> DocViewState {
        self.view.clone().unwrap_or(DocViewState {
            zoom: 1.0,
            title: "invoice.pdf".into(),
            ..DocViewState::default()
        })
    }

    fn resolve_prompt(&mut self, id: u32, prompt: &HostPrompt) -> Option<PromptAnswer> {
        self.seen.push((id, prompt.clone()));
        self.answers
            .get(&id)
            .cloned()
            .or_else(|| self.automatic.clone())
    }

    fn emit(&mut self, effect: ActionEffect) {
        self.effects.push(effect);
    }

    fn now_epoch_ms(&mut self) -> i64 {
        1_700_000_000_000
    }

    fn random_f64(&mut self) -> f64 {
        0.25
    }
}

fn answers() -> PromptAnswers {
    PromptAnswers::new()
}

#[test]
fn the_prelude_compiles_for_this_build() {
    assert!(reader_js::prelude_module().is_some());
}

// ---------- invoice ----------

#[test]
fn an_invoice_calculates_and_formats() {
    let doc = open(invoice());
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let opened = session.open(&doc, &mut host, &answers());
    assert!(opened.complete, "{:?}", opened.diagnostics);

    // Type 100 into qty and commit: subtotal = 100 * 12.345, total = subtotal + tax.
    let typed = session.commit_text(&doc, "qty", "100", 2, &mut host, &answers());
    assert!(typed.accepted, "{:?}", typed.js.diagnostics);
    let op = typed.js.op.expect("a calculation writes fields");
    let Op::UpdateForm { changes, .. } = &op else {
        panic!("expected UpdateForm, got {op:?}")
    };
    let total = changes
        .iter()
        .find(|c| c.formatted.as_ref().and_then(|f| f.as_deref()) == Some("$1,234.50"))
        .expect("the total is formatted");
    assert_eq!(total.value, Some(Value::Text("1234.5".into())));

    let mut doc = doc;
    doc.apply(op).unwrap();
    assert_eq!(
        text_value(&doc, "subtotal"),
        "1234.5",
        "the raw /V stays unformatted"
    );
    assert_eq!(text_value(&doc, "total"), "1234.5");

    // The appearance draws the formatted text; /V keeps the number.
    let total = forms::fields(&doc)
        .into_iter()
        .find(|f| f.name == "total")
        .unwrap();
    let widget = total.widgets.first().unwrap();
    let dict = doc.get_dict(widget.annot).unwrap();
    let ap = doc.dget(&dict, b"AP").unwrap();
    let normal = doc.dget(ap.as_dict().unwrap(), b"N").unwrap();
    let stream = match doc.resolve(&normal) {
        reader_ops::pdf::Obj::Stream(stream) => stream,
        reader_ops::pdf::Obj::Ref(r) => match doc.get(r).unwrap() {
            reader_ops::pdf::Obj::Stream(stream) => stream,
            _ => panic!("no appearance stream"),
        },
        _ => panic!("no appearance stream"),
    };
    let content = String::from_utf8_lossy(&doc.stream_decoded(&stream).unwrap()).to_string();
    assert!(content.contains("$1,234.50"), "{content}");

    // Incremental save round-trips both.
    let saved = doc.to_bytes(&SaveOptions::default()).unwrap();
    let again = open(saved);
    assert_eq!(text_value(&again, "total"), "1234.5");
    assert_eq!(text_value(&again, "qty"), "100");
}

#[test]
fn one_undo_reverts_the_user_edit_and_every_calculation() {
    let mut doc = open(invoice());
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    assert!(session.open(&doc, &mut host, &answers()).complete);
    let history = doc.history().len();

    let typed = session.commit_text(&doc, "qty", "100", 2, &mut host, &answers());
    assert!(typed.accepted);
    doc.apply(typed.js.op.expect("a change")).unwrap();
    assert_eq!(doc.history().len(), history + 1, "one atomic edit");
    assert_eq!(text_value(&doc, "total"), "1234.5");

    doc.undo().unwrap();
    assert_eq!(text_value(&doc, "qty"), "2");
    assert_eq!(text_value(&doc, "total"), "0");

    // The session resyncs from the document without re-running /OpenAction or losing its scripts.
    let typed = session.commit_text(&doc, "qty", "4", 2, &mut host, &answers());
    assert!(typed.accepted, "{:?}", typed.js.diagnostics);
    assert_eq!(
        typed
            .js
            .op
            .as_ref()
            .and_then(|op| match op {
                Op::UpdateForm { changes, .. } => changes.iter().find(|c| c.field.num
                    == forms::fields(&doc)
                        .iter()
                        .find(|f| f.name == "total")
                        .unwrap()
                        .field
                        .num),
                _ => None,
            })
            .and_then(|c| c.value.clone()),
        Some(Value::Text("49.38".into()))
    );
}

#[test]
fn a_negative_total_turns_red() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /CO [6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (amount) /V (-5) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R >>"#.to_string(),
        format!(
            "<< /FT /Tx /T (signed) /V (0) /Type /Annot /Subtype /Widget /Rect [20 670 220 690] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /C {} /F {} >> >>",
            action(r#"event.value = this.getField("amount").value;"#),
            action(r#"AFNumber_Format(2, 0, 1, 0, "", false);"#)
        ),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    let op = outcome.op.expect("a calculation");
    let Op::UpdateForm { changes, .. } = op else {
        panic!()
    };
    let signed = changes
        .iter()
        .find(|c| c.text_color.is_some())
        .expect("the colour changed");
    assert_eq!(signed.text_color, Some(Some(ColorSpec::Rgb(1.0, 0.0, 0.0))));
    assert_eq!(signed.formatted.as_ref().unwrap().as_deref(), Some("-5.00"));
}

// ---------- validation ----------

#[test]
fn a_rejected_validation_rolls_back_and_reports() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!(
            "<< /FT /Tx /T (amount) /V (10) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /V {} >> >>",
            action(r#"AFRange_Validate(true, 0, true, 100);"#)
        ),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host {
        automatic: Some(PromptAnswer::Ok),
        ..Host::default()
    };
    assert!(session.open(&doc, &mut host, &answers()).complete);

    let typed = session.commit_text(&doc, "amount", "500", 2, &mut host, &answers());
    assert!(!typed.accepted, "the range rejects 500");
    assert!(
        typed.js.op.is_none(),
        "a rejected commit writes nothing: {:?}",
        typed.js.op
    );
    assert!(
        typed
            .js
            .effects
            .iter()
            .any(|e| matches!(e, ActionEffect::FieldError { field, .. } if field == "amount")),
        "{:?}",
        typed.js.effects
    );
}

// ---------- names, /OpenAction and /CO ----------

#[test]
fn names_helpers_open_action_and_the_calculation_order() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript 10 0 R >> /OpenAction 12 0 R /AcroForm << /Fields [5 0 R 6 0 R] /CO [6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (base) /V (21) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R >>"#.to_string(),
        format!("<< /FT /Tx /T (result) /V (0) /Type /Annot /Subtype /Widget /Rect [20 670 220 690] /P 3 0 R /AA << /C {} >> >>", action(r#"event.value = doubled("base");"#)),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        r#"null"#.to_string(),
        r#"null"#.to_string(),
        r#"<< /Names [(helpers) 11 0 R] >>"#.to_string(),
        action(r#"function doubled(name) { return getField(name).value * 2; }"#),
        action(r#"this.getField("base").value = "50"; this.calculateNow();"#),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let opened = session.open(&doc, &mut host, &answers());
    assert!(opened.complete, "{:?}", opened.diagnostics);
    assert!(opened.converged);
    let op = opened.op.expect("the open action sets base and calculates");
    doc.apply(op).unwrap();
    assert_eq!(text_value(&doc, "base"), "50");
    assert_eq!(
        text_value(&doc, "result"),
        "100",
        "{:?}",
        session.diagnostics()
    );
}

#[test]
fn a_named_destination_becomes_a_go_to_effect() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /OpenAction 6 0 R /Dests << /end [4 0 R /Fit] >> >>"#
            .to_string(),
        r#"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>"#.to_string(),
        "<< /Length 0 >>
stream

endstream"
            .to_string(),
        action(r#"this.gotoNamedDest("end");"#),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.open(&doc, &mut host, &answers());
    assert!(outcome.complete, "{:?}", outcome.diagnostics);
    assert!(
        outcome
            .effects
            .iter()
            .any(|e| matches!(e, ActionEffect::GoTo { page: 1, .. })),
        "{:?}",
        outcome.effects
    );
}

#[test]
fn a_calculation_cycle_stops_without_hanging() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /CO [5 0 R 6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!("<< /FT /Tx /T (a) /V (0) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /AA << /C {} >> >>", action(r#"event.value = Number(this.getField("b").value) + 1;"#)),
        format!("<< /FT /Tx /T (b) /V (0) /Type /Annot /Subtype /Widget /Rect [20 670 120 690] /P 3 0 R /AA << /C {} >> >>", action(r#"event.value = Number(this.getField("a").value) + 1;"#)),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(outcome.complete);
    assert!(!outcome.converged, "a cycle never reaches a fixed point");
    apply(&mut doc, outcome);
    // Starting at (0, 0), each pass updates a = b + 1 then b = a + 1, so after MAX_CALC_PASSES
    // passes a = 2 * MAX_CALC_PASSES - 1 and b = 2 * MAX_CALC_PASSES.
    let passes = reader_js::limits::MAX_CALC_PASSES;
    assert_eq!(text_value(&doc, "a"), (2 * passes - 1).to_string());
    assert_eq!(text_value(&doc, "b"), (2 * passes).to_string());
}

// ---------- prompts ----------

#[test]
fn an_alert_pauses_and_replays_deterministically() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /CO [5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!(
            "<< /FT /Tx /T (note) /V (0) /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /AA << /C {} >> >>",
            action(r#"var r = Math.random(); app.alert("check " + r); event.value = String(r);"#)
        ),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let first = session.calculate_now(&doc, &mut host, &answers());
    assert!(!first.complete);
    assert!(first.op.is_none(), "a paused event writes nothing");
    assert_eq!(first.pending.len(), 1);
    assert!(matches!(first.pending[0].1, HostPrompt::Alert { .. }));

    // Replay with the answer: the same seed, so the same random value and the same alert.
    let mut answers = PromptAnswers::new();
    answers.insert(first.pending[0].0, PromptAnswer::Ok);
    let second = session.calculate_now(&doc, &mut host, &answers);
    assert!(second.complete, "{:?}", second.diagnostics);
    let Op::UpdateForm { changes, .. } = second.op.expect("a value") else {
        panic!()
    };
    let value = changes
        .iter()
        .find(|c| c.value.is_some())
        .and_then(|c| c.value.clone())
        .unwrap();
    let Value::Text(text) = value else { panic!() };

    // Determinism: the same event asks the same question, with the same random value.
    let third = session.calculate_now(&doc, &mut host, &answers);
    assert!(third.complete, "{:?}", third.diagnostics);
    let last = host.seen.last().expect("the alert was asked again");
    match &last.1 {
        HostPrompt::Alert { message, .. } => {
            assert!(message.contains(&text), "{message} vs {text}")
        }
        other => panic!("expected an alert, got {other:?}"),
    }
}

#[test]
fn a_password_question_pauses_with_its_flag() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /CO [5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!(
            "<< /FT /Tx /T (secret) /V () /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /AA << /C {} >> >>",
            action(r#"event.value = app.response("Password?", "Sign", "", true);"#)
        ),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let first = session.calculate_now(&doc, &mut host, &answers());
    assert!(!first.complete);
    match &first.pending[0].1 {
        HostPrompt::Response { password, .. } => assert!(*password, "the mask survives"),
        other => panic!("expected a response, got {other:?}"),
    }
    let mut answers = PromptAnswers::new();
    answers.insert(first.pending[0].0, PromptAnswer::Text("swordfish".into()));
    let second = session.calculate_now(&doc, &mut host, &answers);
    assert!(second.complete, "{:?}", second.diagnostics);
    let Op::UpdateForm { changes, .. } = second.op.unwrap() else {
        panic!()
    };
    assert_eq!(changes[0].value, Some(Value::Text("swordfish".into())));
}

// ---------- certification ----------

#[test]
fn a_certified_document_is_read_only() {
    let doc = open(certified_read_only());
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(
        outcome.op.is_none(),
        "nothing may be written: {:?}",
        outcome.op
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.contains("NotAllowedError")),
        "{:?}",
        outcome.diagnostics
    );
    assert_eq!(text_value(&doc, "target"), "before");

    let typed = session.commit_text(&doc, "user", "x", 2, &mut host, &answers());
    assert!(!typed.accepted);
    assert!(typed.js.op.is_none());
}

/// T02-F01: the /CO cascade's own write is gated too. The /C handler only assigns `event.value`
/// (no denied `getField().value` call to throw first), so nothing but the calculate gate can stop
/// the certified read-only document from changing its own field.
#[test]
fn a_certified_documents_calculation_cannot_write_a_value() {
    let doc = open(certified_read_only_with(r#"event.value = "after";"#));
    assert_eq!(forms::certification(&doc), Some(1), "the fixture is certified read-only");
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(
        outcome.op.is_none(),
        "nothing may be written: {:?}",
        outcome.op
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.contains("NotAllowedError")),
        "{:?}",
        outcome.diagnostics
    );
    assert_eq!(text_value(&doc, "user"), "", "the calculation's own field stayed empty");
    assert_eq!(text_value(&doc, "target"), "before");
}

// ---------- hostile scripts ----------

fn single_field(script: &str) -> Vec<u8> {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /CO [5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!("<< /FT /Tx /T (f) /V () /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /AA << /C {} >> >>", action(script)),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    pdf(&objects)
}

#[test]
fn an_infinite_loop_is_stopped_and_poisons_the_session() {
    let doc = open(single_field("while (true) {}"));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(!outcome.complete);
    assert!(session.is_poisoned());
    assert!(!session.diagnostics().is_empty(), "a fatal limit leaves a diagnostic");
    let again = session.calculate_now(&doc, &mut host, &answers());
    assert!(!again.complete);
    assert!(again.op.is_none());
}

#[test]
fn a_memory_bomb_is_stopped() {
    let doc = open(single_field(
        r#"var a = []; while (true) { a.push("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"); }"#,
    ));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(!outcome.complete);
    assert!(session.is_poisoned());
}

#[test]
fn blocked_sinks_throw_and_leave_the_session_healthy() {
    let doc = open(single_field(
        r#"this.saveAs("/tmp/leak.pdf"); event.value = "unreachable";"#,
    ));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(outcome.complete, "an ordinary exception does not poison");
    assert!(outcome.op.is_none(), "no value was written");
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.contains("NotAllowedError")),
        "{:?}",
        outcome.diagnostics
    );
    assert!(!session.is_poisoned());

    let again = session.calculate_now(&doc, &mut host, &answers());
    assert!(again.complete, "the session still works");
    assert!(
        session
            .diagnostics()
            .iter()
            .any(|d| d.contains("NotAllowedError"))
    );
}

#[test]
fn a_malformed_script_does_not_take_the_others_with_it() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 9 0 R] /CO [5 0 R 9 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 9 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!("<< /FT /Tx /T (broken) /V () /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /AA << /C {} >> >>", action("this is not javascript at all (")),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        r#"null"#.to_string(),
        r#"null"#.to_string(),
        format!("<< /FT /Tx /T (works) /V (0) /Type /Annot /Subtype /Widget /Rect [20 670 220 690] /P 3 0 R /AA << /C {} >> >>", action(r#"event.value = 7;"#)),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    assert!(outcome.complete);
    let Op::UpdateForm { changes, .. } = outcome.op.expect("the valid script ran") else {
        panic!()
    };
    assert!(
        changes
            .iter()
            .any(|c| c.value == Some(Value::Text("7".into()))),
        "{changes:?} {:?} {:?}",
        outcome.diagnostics,
        session.diagnostics()
    );
    assert!(
        session
            .diagnostics()
            .iter()
            .any(|d| d.contains("SyntaxError")),
        "the bad one is reported: {:?}",
        session.diagnostics()
    );
}

// ---------- compatibility transforms ----------

#[test]
fn compat_rewrites_what_a_legacy_script_wrote() {
    let prepared = reader_js::compat::prepare_script(
        "<!-- a browser hint\ntotal = a + b;\nvar s = new String(x);\n-->",
    );
    assert!(prepared.contains("var total;"), "{prepared}");
    assert!(!prepared.contains("new String"), "{prepared}");
    assert!(!prepared.contains("<!--"), "{prepared}");
    // A script the parser rejects comes back as written, so the engine reports its own error.
    let broken = "this is not javascript (";
    assert_eq!(reader_js::compat::prepare_script(broken), broken);
}

#[test]
fn compat_hoists_every_destructuring_assignment_target() {
    // Every bound name in a nested pattern, its defaults and rests is a write; a member target
    // (`obj.k`) writes through an object and must not be declared.
    let prepared = reader_js::compat::prepare_script(
        "0;\n[a, {b: c = 1, ...d}, ...e] = value;\nfor ([f, {g: h}] of items) {}\nfor (obj.k in items) {}",
    );
    let first = prepared.split('\n').next().unwrap();
    assert_eq!(first, "var a, c, d, e, f, h;", "{prepared}");
    assert!(!first.contains("obj"), "a member target is not a name: {prepared}");
}

#[test]
fn compat_parenthesises_a_nested_stripped_constructor() {
    // Deleting the inner `new ` would leave `new String(1)`: the call is parenthesised so the
    // outer `new` keeps one argument and the rewrite is a fixed point.
    let once = reader_js::compat::prepare_script("new new String(1)");
    assert_eq!(once, "new (String(1))");
    assert_eq!(reader_js::compat::prepare_script(&once), once, "a second pass must be a no-op");
    assert!(!once.contains("new String"), "{once}");
    assert_eq!(reader_js::compat::prepare_script("new new new String(1)"), "new new (String(1))");
    assert_eq!(reader_js::compat::prepare_script("new (String(1))"), "new (String(1))");
}

#[test]
fn legacy_javascript_runs_inside_the_engine() {
    let script = r#"<!-- legacy wrapper
total = 2 + 3;
var year = (new Date(2020, 0, 2)).getYear();
"abc".replace(/a(b)c/, "x");
var captured = RegExp.$1;
event.value = new String(total + ":" + year + ":" + captured);
-->"#;
    let doc = open(single_field(script));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = outcome.op.expect("the script ran") else {
        panic!()
    };
    assert_eq!(changes[0].value, Some(Value::Text("5:120:b".into())));
}

#[test]
fn util_formats_numbers_dates_and_masks() {
    let script = r#"event.value = util.printf("%,0.2f", 1234.5) + "|" + util.printf("%,1.2f", 1234.5) + "|" + util.printf("%,2.2f", 1234.5) + "|" + util.printf("%,4.2f", 1234.5) + "|" + util.printd("yyyy-mm-dd", new Date(2020, 0, 2)) + "|" + util.printx("999-99-9999", "123456789") + "|" + util.printf("%05d", 42);"#;
    let doc = open(single_field(script));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.calculate_now(&doc, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = outcome.op.expect("the script ran") else {
        panic!()
    };
    assert_eq!(
        changes[0].value,
        Some(Value::Text(
            "1,234.50|1234.50|1.234,50|1'234.50|2020-01-02|123-45-6789|00042".into()
        ))
    );
}

#[test]
fn a_keystroke_merges_and_rejects() {
    let doc = open(invoice());
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    assert!(session.open(&doc, &mut host, &answers()).complete);
    let accepted: KeystrokeOutcome =
        session.keystroke(&doc, "qty", "1", "2", 1, 1, &mut host, &answers());
    assert!(accepted.accepted);
    assert_eq!(accepted.text, "12");
    assert_eq!(accepted.sel_start, 2);
    let rejected = session.keystroke(&doc, "qty", "12", "x", 2, 2, &mut host, &answers());
    assert!(!rejected.accepted);
    assert_eq!(rejected.text, "12");
}

// ---------- the gaps this change closes ----------

/// `buttonSetCaption(caption)` and `buttonSetCaption(caption, 0)` set the new caption; neither
/// writes `"undefined"` for a missing argument.
#[test]
fn a_button_caption_takes_its_text_first() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Btn /T (go) /Ff 65536 /Type /Annot /Subtype /Widget /Rect [20 240 100 258] /P 3 0 R /MK << /CA (Go) >> >>"#.to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let outcome = session.run_script(&doc, r#"this.getField("go").buttonSetCaption("Changed 1");"#, &mut host, &answers());
    assert!(outcome.complete, "{:?}", outcome.diagnostics);
    let Op::UpdateForm { changes, .. } = outcome.op.expect("the caption changed") else { panic!() };
    assert_eq!(changes.iter().find(|c| c.caption.is_some()).and_then(|c| c.caption.clone()), Some("Changed 1".into()));
    doc.apply(Op::UpdateForm { changes, clear_need_appearances: false }).unwrap();

    let outcome = session.run_script(&doc, r#"this.getField("go").buttonSetCaption("Changed 2", 0);"#, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = outcome.op.expect("the caption changed") else { panic!() };
    assert_eq!(changes.iter().find(|c| c.caption.is_some()).and_then(|c| c.caption.clone()), Some("Changed 2".into()));
}

/// `this.numPages` is the count now: deleting a page lowers it and inserting one raises it.
#[test]
fn num_pages_follows_pages_added_and_removed() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 6 0 R /Annots [7 0 R] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let read = |session: &mut JsSession, doc: &EditDoc, host: &mut Host| {
        let o = session.run_script(doc, r#"this.getField("out").value = String(this.numPages);"#, host, &answers());
        let Op::UpdateForm { changes, .. } = o.op.expect("a value") else { panic!() };
        match &changes[0].value {
            Some(Value::Text(t)) => t.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(read(&mut session, &doc, &mut host), "3");
    doc.apply(Op::SetPages { picks: vec![reader_ops::edit::Pick { source: 0, page: 0, rotate: 0 }], options: Default::default() }).unwrap();
    assert_eq!(read(&mut session, &doc, &mut host), "1");
    doc.apply(Op::InsertBlank { at: 1, count: 1, size: [200.0, 300.0] }).unwrap();
    assert_eq!(read(&mut session, &doc, &mut host), "2");
}

/// `this.pageNum` is the page the host shows, and script-set pages stay when the host has none.
#[test]
fn page_num_reads_the_hosts_page() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 7 0 R /Annots [6 0 R] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R >>"#.to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host { view: Some(DocViewState { page: 2, num_pages: 3, zoom: 1.0, title: "p.pdf".into(), ..Default::default() }), ..Host::default() };
    let o = session.run_script(&doc, r#"this.getField("out").value = String(this.pageNum);"#, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = o.op.expect("a value") else { panic!() };
    assert_eq!(changes[0].value, Some(Value::Text("2".into())));

    // A host with no pages (`DocViewState::default()`) keeps the page a script set.
    session.run_script(&doc, "this.pageNum = 1;", &mut host, &answers());
    host.view = None;
    let o = session.run_script(&doc, r#"this.getField("out").value = String(this.pageNum);"#, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = o.op.expect("a value") else { panic!() };
    assert_eq!(changes[0].value, Some(Value::Text("1".into())));
}

/// A check box's `/AA /U` and `/A` scripts run after the value toggles: they see the new value and
/// their writes are calculated and committed in the same outcome.
#[test]
fn a_check_boxes_scripts_see_the_new_value() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R 7 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!(
            r#"<< /FT /Btn /T (chkU) /V /Off /Type /Annot /Subtype /Widget /Rect [20 240 40 260] /P 3 0 R /AP << /N << /Off 8 0 R /Yes 8 0 R >> >> /AA << /U {} >> >>"#,
            action(r#"this.getField("out").value = "U:" + this.getField("chkU").value + ":" + this.getField("chkU").isBoxChecked(0);"#)
        ),
        format!(
            r#"<< /FT /Btn /T (chkA) /V /Off /Type /Annot /Subtype /Widget /Rect [60 240 80 260] /P 3 0 R /AP << /N << /Off 8 0 R /Yes 8 0 R >> >> /A {} >>"#,
            action(r#"this.getField("out").value = "A:" + this.getField("chkA").value + ":" + this.getField("chkA").isBoxChecked(0);"#)
        ),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let first = session.toggle_button(&doc, "chkU", &mut host, &answers());
    let Op::UpdateForm { changes, .. } = first.op.expect("the toggle ran") else { panic!() };
    let out = changes.iter().find(|c| c.field.num == 7).and_then(|c| c.value.clone());
    assert_eq!(out, Some(Value::Text("U:Yes:true".into())), "{changes:?}");
    doc.apply(Op::UpdateForm { changes, clear_need_appearances: false }).unwrap();

    let second = session.toggle_button(&doc, "chkA", &mut host, &answers());
    let Op::UpdateForm { changes, .. } = second.op.expect("the toggle ran") else { panic!() };
    let out = changes.iter().find(|c| c.field.num == 7).and_then(|c| c.value.clone());
    assert_eq!(out, Some(Value::Text("A:Yes:true".into())), "{changes:?}");
}

/// `this.getOCGs()` gives proxies with a name, the live state, the default, the lock, and a state
/// setter that asks the host for a `SetOCGState`.
#[test]
fn ocgs_read_and_write_their_state() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /ON [6 0 R] >> >> /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
        r#"<< /Type /OCG /Name (Layer A) >>"#.to_string(),
        r#"null"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let o = session.run_script(
        &doc,
        r#"var g = this.getOCGs(); this.getField("out").value = g.length + ":" + g[0].name + ":" + g[0].state + ":" + g[0].initState + ":" + g[0].locked; g[0].state = false;"#,
        &mut host,
        &answers(),
    );
    let Op::UpdateForm { changes, .. } = o.op.expect("a value") else { panic!() };
    assert_eq!(changes[0].value, Some(Value::Text("1:Layer A:true:true:false".into())));
    assert!(
        o.effects.iter().any(|e| matches!(e, ActionEffect::SetOcgState { changes, preserve_rb: true }
            if matches!(&changes[..], [reader_core::action::OcgStateChange::Off(ids)] if ids.as_slice() == ["6 0"]))),
        "{:?}",
        o.effects
    );
}

/// A link's `/JS` source runs with the document as `this` and its writes committed.
#[test]
fn a_links_script_runs_on_the_document() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let o = session.run_script(&doc, r#"this.getField("out").value = event.type + ":" + event.name;"#, &mut host, &answers());
    let Op::UpdateForm { changes, .. } = o.op.expect("a value") else { panic!() };
    assert_eq!(changes[0].value, Some(Value::Text("Link:Mouse Up".into())));
}

// ---------- authored scripts ----------

/// A one-page form whose scripts are all written by the operations: a document script that sets
/// the state "S" (and one non-ASCII value), a page's open and close, a validation, a button's
/// action and mouse events, and three calculations whose order /CO fixes.
fn authored_form() -> EditDoc {
    let objects = vec![
        // 1 catalog
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm 17 0 R >>"#.to_string(),
        // 2 pages
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        // 3 page
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [9 0 R 16 0 R] >>"#.to_string(),
        // 4 contents
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        // 5 state
        r#"<< /FT /Tx /T (state) /V () >>"#.to_string(),
        // 6 opened
        r#"<< /FT /Tx /T (opened) /V () >>"#.to_string(),
        // 7 closed
        r#"<< /FT /Tx /T (closed) /V () >>"#.to_string(),
        // 8 clicked
        r#"<< /FT /Tx /T (clicked) /V () >>"#.to_string(),
        // 9 validated
        r#"<< /FT /Tx /T (validated) /V () /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) >>"#.to_string(),
        // 10 last (the button's mouse events)
        r#"<< /FT /Tx /T (last) /V () >>"#.to_string(),
        // 11 a
        r#"<< /FT /Tx /T (a) /V () >>"#.to_string(),
        // 12 b
        r#"<< /FT /Tx /T (b) /V () >>"#.to_string(),
        // 13 c
        r#"<< /FT /Tx /T (c) /V () >>"#.to_string(),
        // 14 trace
        r#"<< /FT /Tx /T (trace) /V () >>"#.to_string(),
        // 15 unicode
        r#"<< /FT /Tx /T (unicode) /V () >>"#.to_string(),
        // 16 go: a push button
        r#"<< /FT /Btn /T (go) /Ff 65536 /Type /Annot /Subtype /Widget /Rect [20 660 120 680] /P 3 0 R >>"#.to_string(),
        // 17 AcroForm
        r#"<< /Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 15 0 R 16 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 18 0 R >> >> >>"#.to_string(),
        // 18 Helvetica
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ];
    let mut doc = open(pdf(&objects));
    doc.apply(Op::SetDocScript { name: "init".into(), code: Some(r#"this.getField("state").value = "S";"#.into()) }).unwrap();
    doc.apply(Op::SetDocScript { name: "unicode".into(), code: Some(r#"this.getField("unicode").value = "héllo ☃";"#.into()) }).unwrap();
    doc.apply(Op::SetPageScript { page: 0, event: PageScriptEvent::Open, code: Some(r#"this.getField("opened").value = this.getField("state").value + "-open";"#.into()) }).unwrap();
    doc.apply(Op::SetPageScript { page: 0, event: PageScriptEvent::Close, code: Some(r#"this.getField("closed").value = this.getField("state").value + "-close";"#.into()) }).unwrap();
    doc.apply(Op::SetFieldScript { field: "validated".into(), event: FieldScriptEvent::Keystroke, code: Some(r#"event.rc = /^[0-9]*$/.test(event.change);"#.into()) }).unwrap();
    doc.apply(Op::SetFieldScript { field: "validated".into(), event: FieldScriptEvent::Validate, code: Some("if (Number(event.value) > 10) { event.rc = false; }".into()) }).unwrap();
    for (event, code) in [
        (FieldScriptEvent::MouseUp, r#"this.getField("last").value = "up";"#),
        (FieldScriptEvent::MouseDown, r#"this.getField("last").value = "down";"#),
        (FieldScriptEvent::Enter, r#"this.getField("last").value = "enter";"#),
        (FieldScriptEvent::Exit, r#"this.getField("last").value = "exit";"#),
    ] {
        doc.apply(Op::SetFieldScript { field: "go".into(), event, code: Some(code.into()) }).unwrap();
    }
    doc.apply(Op::SetFieldScript { field: "go".into(), event: FieldScriptEvent::Action, code: Some(r#"this.getField("clicked").value = this.getField("state").value + "-click";"#.into()) }).unwrap();
    doc.apply(Op::SetFieldScript { field: "a".into(), event: FieldScriptEvent::Calculate, code: Some(r#"if (event.value !== "A") { event.value = "A"; this.getField("trace").value = this.getField("trace").value + "a"; }"#.into()) }).unwrap();
    doc.apply(Op::SetFieldScript { field: "b".into(), event: FieldScriptEvent::Calculate, code: Some(r#"var want = this.getField("a").value + "B"; if (event.value !== want) { event.value = want; this.getField("trace").value = this.getField("trace").value + "b"; }"#.into()) }).unwrap();
    doc.apply(Op::SetFieldScript { field: "c".into(), event: FieldScriptEvent::Calculate, code: Some(r#"var want = this.getField("b").value + "C"; if (event.value !== want) { event.value = want; this.getField("trace").value = this.getField("trace").value + "c"; }"#.into()) }).unwrap();
    doc.apply(Op::SetCalculationOrder { fields: vec!["a".into(), "b".into(), "c".into()] }).unwrap();
    doc
}

fn apply(doc: &mut EditDoc, outcome: reader_js::JsOutcome) {
    if let Some(op) = outcome.op {
        doc.apply(op).unwrap();
    }
}

#[test]
fn authored_scripts_round_trip_and_run_in_order() {
    let doc = authored_form();
    let saved = doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }).unwrap();
    let mut doc = open(saved);

    // The inventory reads every authored script back before any of them runs.
    let inventory = reader_ops::action::inventory::script_inventory(&doc, true);
    assert!(inventory.names.iter().any(|n| n.name == "init" && n.script.source.as_deref() == Some(r#"this.getField("state").value = "S";"#)), "{inventory:?}");
    let page: Vec<&str> = inventory.page_aa.iter().map(|p| p.trigger.as_str()).collect();
    assert!(page.contains(&"O") && page.contains(&"C"), "{page:?}");
    assert_eq!(inventory.field_actions.calculation_order, vec![Some("a".into()), Some("b".into()), Some("c".into())]);
    let order: Vec<String> = forms::calculation_order(&doc)
        .into_iter()
        .filter_map(|r| forms::fields(&doc).into_iter().find(|f| f.field == r).map(|f| f.name))
        .collect();
    assert_eq!(order, vec!["a", "b", "c"]);

    // Opening runs the document script, then the page's open script.
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let opened = session.open(&doc, &mut host, &answers());
    assert!(opened.complete, "{:?}", opened.diagnostics);
    apply(&mut doc, opened);
    assert_eq!(text_value(&doc, "state"), "S");
    assert_eq!(text_value(&doc, "opened"), "S-open");
    assert_eq!(text_value(&doc, "unicode"), "héllo ☃");

    // The button's action runs on click, with the state the document script set.
    let clicked = session.click_pushbutton(&doc, "go", &mut host, &answers());
    assert!(clicked.complete, "{:?}", clicked.diagnostics);
    apply(&mut doc, clicked);
    assert_eq!(text_value(&doc, "clicked"), "S-click");

    // Its mouse events run too, one after the other.
    for (event, outcome) in [
        ("enter", session.mouse_enter(&doc, "go", &mut host, &answers())),
        ("down", session.mouse_down(&doc, "go", &mut host, &answers())),
        ("up", session.mouse_up(&doc, "go", &mut host, &answers())),
        ("exit", session.mouse_exit(&doc, "go", &mut host, &answers())),
    ] {
        assert!(outcome.complete, "{event}: {:?}", outcome.diagnostics);
        apply(&mut doc, outcome);
        assert_eq!(text_value(&doc, "last"), event, "{event}");
    }

    // Validation refuses 500 and accepts 5, writing nothing when it refuses.
    let refused = session.commit_text(&doc, "validated", "500", 2, &mut host, &answers());
    assert!(!refused.accepted);
    assert!(refused.js.op.is_none());
    let accepted = session.commit_text(&doc, "validated", "5", 2, &mut host, &answers());
    assert!(accepted.accepted, "{:?}", accepted.js.diagnostics);
    if let Some(op) = accepted.js.op {
        doc.apply(op).unwrap();
    }
    assert_eq!(text_value(&doc, "validated"), "5");

    // The /CO cascade runs a, b, c in that order, each seeing the one before it.
    let calculated = session.calculate_now(&doc, &mut host, &answers());
    assert!(calculated.complete, "{:?}", calculated.diagnostics);
    assert!(calculated.converged);
    apply(&mut doc, calculated);
    assert_eq!(text_value(&doc, "a"), "A");
    assert_eq!(text_value(&doc, "b"), "AB");
    assert_eq!(text_value(&doc, "c"), "ABC");
    assert_eq!(text_value(&doc, "trace"), "abc", "the /CO order");

    // The page's close script runs last.
    let closed = session.page_close(&doc, 0, &mut host, &answers());
    assert!(closed.complete, "{:?}", closed.diagnostics);
    apply(&mut doc, closed);
    assert_eq!(text_value(&doc, "closed"), "S-close");

    // Saving and opening again runs the document script on the fresh state.
    let saved = doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }).unwrap();
    let mut again = open(saved);
    let mut session = JsSession::new(&again).unwrap();
    let opened = session.open(&again, &mut host, &answers());
    assert!(opened.complete, "{:?}", opened.diagnostics);
    apply(&mut again, opened);
    assert_eq!(text_value(&again, "opened"), "S-open");
    assert_eq!(text_value(&again, "trace"), "abc", "the saved values stay as they were");
    assert_eq!(text_value(&again, "validated"), "5");
}

// ---------- a picture button scripted on and off (G34) ----------

/// The bytes of a 4 × 4 PNG, from hex.
fn png_bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect()
}

/// A 200 × 200 page filled white, saved and reopened as a document being edited is.
fn white_page() -> Vec<u8> {
    let white = png_bytes("89504e470d0a1a0a0000000d4948445200000004000000040802000000269309290000003f494441547801013400cbff00ffffffffffffffffffffffff00ffffffffffffffffffffffff00ffffffffffffffffffffffff00ffffffffffffffffffffffffdb902fd1995207730000000049454e44ae426082");
    reader_ops::edit::images_to_pdf(&[reader_ops::edit::ImageInput { name: "white.png".into(), bytes: white }], reader_ops::edit::PageSize::Fixed { w: 200.0, h: 200.0, margin: 0.0 })
        .unwrap()
        .to_bytes(&SaveOptions::default())
        .unwrap()
}

/// A hidden picture button `pic` and two push buttons that show and hide it by script.
fn scripted_picture() -> Vec<u8> {
    let red = png_bytes("89504e470d0a1a0a0000000d4948445200000004000000040802000000269309290000003f494441547801013400cbff00ff0000ff0000ff0000ff000000ff0000ff0000ff0000ff000000ff0000ff0000ff0000ff000000ff0000ff0000ff0000ff0000ae930ff171b52a4f0000000049454e44ae426082");
    let zero = WidgetLook { border_color: None, background: None, border_width: 0.0, ..Default::default() };
    let button = |name: &str, caption: &str| FieldSpec {
        name: name.into(),
        label: None,
        page: 0,
        rect: [150.0, 40.0, 190.0, 60.0],
        kind: FieldKindSpec::PushButton { caption: caption.into(), image: None },
        read_only: false,
        required: false,
        hidden: false,
        no_export: false,
        look: WidgetLook::default(),
    };
    let mut d = open(white_page());
    d.apply(Op::AddFields {
        specs: vec![
            FieldSpec {
                name: "pic".into(),
                label: None,
                page: 0,
                rect: [40.0, 40.0, 120.0, 120.0],
                kind: FieldKindSpec::PushButton { caption: String::new(), image: Some(ButtonImage { name: "red.png".into(), bytes: Arc::new(red), src_page: 0 }) },
                read_only: false,
                required: false,
                hidden: true,
                no_export: false,
                look: zero,
            },
            button("show", "Show"),
            button("hide", "Hide"),
        ],
    })
    .unwrap();
    for (name, code) in [("show", r#"this.getField("pic").display = display.visible;"#), ("hide", r#"this.getField("pic").display = display.hidden;"#)] {
        let f = forms::fields(&d).into_iter().find(|f| f.name == name).unwrap();
        let mut wd = d.get_dict(f.widgets[0].annot).unwrap();
        let mut act = Dict::new();
        act.set("S", Obj::name(b"JavaScript"));
        act.set("JS", Obj::Str(code.as_bytes().to_vec()));
        wd.set("A", Obj::Dict(act));
        d.set(f.widgets[0].annot, Obj::Dict(wd));
    }
    d.to_bytes(&SaveOptions::default()).unwrap()
}

/// Red pixels inside `pic`'s box on the rendered page.
fn red_inside(bytes: &[u8]) -> usize {
    let b = Document::from_bytes(bytes.to_vec(), None).unwrap().render(&RenderRequest::page(0, 2.0), &CancelToken::new()).unwrap();
    let mut n = 0;
    for y in 81..240u32 {
        for x in 81..240u32 {
            let i = ((y * b.width + x) * 4) as usize;
            if b.data[i] > 200 && b.data[i + 1] < 100 && b.data[i + 2] < 100 {
                n += 1;
            }
        }
    }
    n
}

/// `pic` still carries its icon and appearance, and is hidden or shown, after a script toggled
/// its display.
fn still_has_its_picture(bytes: &[u8], hidden: bool) {
    let d = open(bytes.to_vec());
    let f = forms::fields(&d).into_iter().find(|f| f.name == "pic").unwrap();
    let wd = d.get_dict(f.widgets[0].annot).unwrap();
    let mk = d.dget(&wd, b"MK").and_then(|m| m.as_dict().cloned()).expect("no /MK");
    assert!(matches!(mk.get(b"I"), Some(Obj::Ref(_))), "/MK /I was lost");
    assert_eq!(wd.get(b"F").and_then(|o| d.resolve(o).as_f64()).unwrap_or(0.0) as u32 & F_HIDDEN != 0, hidden);
    assert!(d.dget(&wd, b"AP").and_then(|a| a.as_dict().and_then(|ad| d.dget(ad, b"N"))).is_some(), "/AP /N was lost");
}

/// A script showing and hiding a hidden picture button: the picture appears and disappears, and
/// its icon and appearance stay.
#[test]
fn a_script_shows_and_hides_a_picture_button() {
    let mut d = open(scripted_picture());
    let hidden = d.to_bytes(&SaveOptions::default()).unwrap();
    assert_eq!(red_inside(&hidden), 0, "a hidden picture button is drawn");
    still_has_its_picture(&hidden, true);

    let mut session = JsSession::new(&d).unwrap();
    let mut host = Host::default();
    assert!(session.open(&d, &mut host, &answers()).complete);
    let click = session.click_pushbutton(&d, "show", &mut host, &answers());
    assert!(click.complete, "{:?}", click.diagnostics);
    d.apply(click.op.expect("show writes the field")).unwrap();
    let shown = d.to_bytes(&SaveOptions::default()).unwrap();
    assert!(red_inside(&shown) > 100, "the script didn't show the picture");
    still_has_its_picture(&shown, false);

    let click = session.click_pushbutton(&d, "hide", &mut host, &answers());
    assert!(click.complete, "{:?}", click.diagnostics);
    d.apply(click.op.expect("hide writes the field")).unwrap();
    let hidden = d.to_bytes(&SaveOptions::default()).unwrap();
    assert_eq!(red_inside(&hidden), 0, "the script didn't hide the picture");
    still_has_its_picture(&hidden, true);
}
/// Writing `field.value` from any widget event (including focus, blur or hover) runs the `/CO`
/// calculation cascade whenever `this.calculate` is true; changing only a visual property (such as
/// `fillColor` on hover) updates the widget without triggering `/CO`.
#[test]
fn widget_value_write_runs_calculation_while_style_write_does_not() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] /CO [7 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!(
            "<< /FT /Tx /T (note) /V () /Type /Annot /Subtype /Widget /Rect [20 240 120 260] /P 3 0 R /AA << /E {} /Bl {} >> >>",
            action(r#"this.getField("note").fillColor = color.red;"#),
            action(r#"this.getField("base").value = "7";"#)
        ),
        r#"<< /FT /Tx /T (base) /V (3) >>"#.to_string(),
        format!(
            "<< /FT /Tx /T (out) /V (0) /AA << /C {} >> >>",
            action(r#"event.value = String(Number(this.getField("base").value) + 1);"#)
        ),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();

    // Hovering changes only `fillColor`, not any field value: `/CO` does not run, so `out` stays 0.
    let enter = session.mouse_enter(&doc, "note", &mut host, &answers());
    assert!(enter.complete, "{:?}", enter.diagnostics);
    assert!(enter.converged);
    doc.apply(enter.op.expect("hover styled the widget")).unwrap();
    assert_eq!(text_value(&doc, "out"), "0", "style-only write must not trigger /CO");

    // Blurring writes `base.value = "7"`: `/CO` runs and updates `out` to "8".
    let blur = session.blur(&doc, "note", &mut host, &answers());
    assert!(blur.complete, "{:?}", blur.diagnostics);
    assert!(blur.converged);
    doc.apply(blur.op.expect("blur wrote base and calculated out")).unwrap();
    assert_eq!(text_value(&doc, "base"), "7");
    assert_eq!(text_value(&doc, "out"), "8", "blur value write must run /CO");
}

/// A page whose open script, and a button whose Mouse Up, Focus and Mouse Enter scripts, write
/// what `this.dirty` says after trying to set it.
fn dirty_reader() -> Vec<u8> {
    let says = action(r#"this.dirty = true; getField("seen").value = String(this.dirty);"#);
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R] /AA << /O {says} >> >>"),
        "<< /FT /Tx /T (seen) /V () /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) >>".into(),
        format!("<< /FT /Btn /Ff 65536 /T (btn) /Type /Annot /Subtype /Widget /Rect [20 670 120 690] /P 3 0 R /AA << /U {says} /Fo {says} /E {says} >> >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ])
}

/// Which events are the person's (their changes are edits) and which the document's own, and
/// `this.dirty` reading the host's word on the person's unsaved changes, never what a script set:
/// what every app's prompt and journal go by (the desktop's host as the phones').
#[test]
fn only_the_persons_events_are_edits_and_this_dirty_is_theirs() {
    type Run = dyn Fn(&mut JsSession, &EditDoc, &mut Host) -> reader_js::JsOutcome;
    let mut doc = open(dirty_reader());
    let mut js = JsSession::new(&doc).unwrap();
    let mut said = |unsaved: bool, run: &Run| {
        let mut host = Host { view: Some(DocViewState { num_pages: 1, zoom: 1.0, unsaved, ..DocViewState::default() }), ..Host::default() };
        let outcome = run(&mut js, &doc, &mut host);
        if let Some(op) = outcome.op.clone() {
            doc.apply(op).unwrap();
        }
        (outcome.user, text_value(&doc, "seen"))
    };
    let page_open: &Run = &|js, doc, host| js.page_open(doc, 0, host, &answers());
    let focus: &Run = &|js, doc, host| js.focus(doc, "btn", host, &answers());
    let enter: &Run = &|js, doc, host| js.mouse_enter(doc, "btn", host, &answers());
    let up: &Run = &|js, doc, host| js.mouse_up(doc, "btn", host, &answers());
    assert_eq!(said(false, page_open), (false, "false".into()));
    assert_eq!(said(true, page_open), (false, "true".into()));
    assert!(!said(false, focus).0);
    assert!(!said(false, enter).0);
    assert_eq!(said(false, up), (true, "false".into()));
}

/// Only a direct person click is user-initiated: a submit it asks for is never treated as the
/// document's automatic one. The canonical object form of submitForm maps into Table 237 flags.
#[test]
fn clicks_are_user_initiated_and_submit_form_takes_the_object_form() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R] >>"#.to_string(),
        format!(
            r#"<< /FT /Btn /Ff 65536 /T (go) /Type /Annot /Subtype /Widget /Rect [20 240 120 260] /P 3 0 R /A {} >>"#,
            action(r#"this.submitForm({ cURL: "https://forms.example.org/send", cSubmitAs: "PDF", aFields: ["name", "email"], bEmpty: true, bGet: true, bAnnotations: true });"#)
        ),
        r#"<< /FT /Tx /T (name) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
    ];
    let doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();

    assert!(!session.open(&doc, &mut host, &answers()).user_initiated, "opening is the document's own");
    assert!(!session.page_open(&doc, 0, &mut host, &answers()).user_initiated);
    assert!(!session.fire_timer(1, &doc, &mut host, &answers()).user_initiated);
    assert!(!session.focus(&doc, "name", &mut host, &answers()).user_initiated);
    assert!(!session.blur(&doc, "name", &mut host, &answers()).user_initiated);
    assert!(!session.mouse_enter(&doc, "name", &mut host, &answers()).user_initiated);

    let down = session.mouse_down(&doc, "name", &mut host, &answers());
    assert!(down.user_initiated, "a mouse down is the person's");
    let up = session.mouse_up(&doc, "name", &mut host, &answers());
    assert!(up.user_initiated, "a mouse up is the person's");

    let click = session.click_pushbutton(&doc, "go", &mut host, &answers());
    assert!(click.complete, "{:?}", click.diagnostics);
    assert!(click.user_initiated, "a push button click is the person's");
    let submit = click.effects.iter().find_map(|e| match e {
        ActionEffect::SubmitForm { url, fields, flags } => Some((url.as_str(), fields.clone(), *flags)),
        _ => None,
    });
    assert_eq!(
        submit,
        Some(("https://forms.example.org/send", vec!["name".into(), "email".into()], 256 | 2 | 8 | 128))
    );

    // A link's or widget's script is a click too; the positional form still submits.
    let script = session.run_script(&doc, r#"this.submitForm("https://forms.example.org/send", true, true, ["name"]);"#, &mut host, &answers());
    assert!(script.user_initiated);
    assert!(script.effects.iter().any(|e| matches!(e, ActionEffect::SubmitForm { flags, .. } if *flags == 3)), "{:?}", script.effects);
}
/// Named-parameter objects work across the PDF scripting API through the shared `__namedArgs`
/// helper (`app.alert`, `app.response`, `app.launchURL`, `app.execMenuItem`, timers, `this.getField`,
/// `this.getNthFieldName`, `this.resetForm`, `this.print`, `this.submitForm`, `this.gotoNamedDest`,
/// refused mail/export sinks, `Field` methods, `util`, and `color`), while non-parameter objects
/// such as `Error` still stringify positionally.
#[test]
fn named_parameter_objects_work_across_the_api() {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /Dests << /sec1 [4 0 R /Fit] >> /AcroForm << /Fields [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R >>"#.to_string(),
        r#"<< /FT /Tx /T (name) /V (Ada) /DV (DefaultName) /Type /Annot /Subtype /Widget /Rect [20 240 120 260] /P 3 0 R >>"#.to_string(),
        r#"<< /FT /Tx /T (other) /V (Keep) /DV (DefaultOther) /Type /Annot /Subtype /Widget /Rect [20 210 120 230] /P 3 0 R >>"#.to_string(),
        r#"<< /FT /Btn /T (agree) /V /Off /AS /Off /AP << /N << /Yes 10 0 R /Off 10 0 R >> >> /Type /Annot /Subtype /Widget /Rect [20 180 40 200] /P 3 0 R >>"#.to_string(),
        r#"<< /FT /Btn /Ff 65536 /T (go) /MK << /CA (Old) >> /Type /Annot /Subtype /Widget /Rect [20 150 120 170] /P 3 0 R >>"#.to_string(),
        r#"<< /FT /Ch /Ff 131072 /T (pick) /Opt [(a) (b)] /Type /Annot /Subtype /Widget /Rect [20 120 120 140] /P 3 0 R >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();

    // 1. app.alert({ cMsg, cTitle, nIcon, nType })
    let out = session.run_script(
        &doc,
        r#"var r = app.alert({ cMsg: "Proceed?", cTitle: "Check", nIcon: 2, nType: 2 }); this.getField({ cName: "other" }).value = String(r);"#,
        &mut host,
        &answers(),
    );
    assert!(!out.complete);
    assert_eq!(out.pending.len(), 1);
    assert_eq!(
        out.pending[0].1,
        HostPrompt::Alert {
            title: Some("Check".into()),
            message: "Proceed?".into(),
            kind: reader_ops::action::AlertKind::Info,
            buttons: 2,
        }
    );
    let mut ans = PromptAnswers::new();
    ans.insert(out.pending[0].0, PromptAnswer::Ok);
    let resumed = session.run_script(
        &doc,
        r#"var r = app.alert({ cMsg: "Proceed?", cTitle: "Check", nIcon: 2, nType: 2 }); this.getField({ cName: "other" }).value = String(r);"#,
        &mut host,
        &ans,
    );
    assert!(resumed.complete, "{:?}", resumed.diagnostics);
    apply(&mut doc, resumed);
    assert_eq!(text_value(&doc, "other"), "4");

    // 1b. app.alert(new Error(...)) stays positional (never dropped as an empty named-arg object)
    let err_alert = session.run_script(&doc, r#"app.alert(new Error("boom"));"#, &mut host, &answers());
    assert!(!err_alert.complete);
    assert_eq!(
        err_alert.pending[0].1,
        HostPrompt::Alert {
            title: None,
            message: "Error: boom".into(),
            kind: reader_ops::action::AlertKind::Error,
            buttons: 0,
        }
    );

    // 2. app.response({ cQuestion, cTitle, cDefault, bPassword }) and cLabel fallback
    let resp = session.run_script(
        &doc,
        r#"var pw = app.response({ cQuestion: "Enter password:", cTitle: "Account Security", cDefault: "init", bPassword: true }); this.getField({ cName: "other" }).value = String(pw);"#,
        &mut host,
        &answers(),
    );
    assert!(!resp.complete);
    assert_eq!(
        resp.pending[0].1,
        HostPrompt::Response {
            title: Some("Account Security".into()),
            question: "Enter password:".into(),
            default: "init".into(),
            password: true,
        }
    );
    let mut resp_ans = PromptAnswers::new();
    resp_ans.insert(resp.pending[0].0, PromptAnswer::Text("s3cr3t".into()));
    let resp_done = session.run_script(
        &doc,
        r#"var pw = app.response({ cQuestion: "Enter password:", cTitle: "Account Security", cDefault: "init", bPassword: true }); this.getField({ cName: "other" }).value = String(pw);"#,
        &mut host,
        &resp_ans,
    );
    assert!(resp_done.complete, "{:?}", resp_done.diagnostics);
    apply(&mut doc, resp_done);
    assert_eq!(text_value(&doc, "other"), "s3cr3t");

    let label_resp = session.run_script(
        &doc,
        r#"app.response({ cLabel: "PIN:", bPassword: true });"#,
        &mut host,
        &answers(),
    );
    assert_eq!(
        label_resp.pending[0].1,
        HostPrompt::Response {
            title: None,
            question: "PIN:".into(),
            default: String::new(),
            password: true,
        }
    );

    // 3. app.launchURL({ cURL, bNewFrame }), app.execMenuItem({ cMenuItem }), timers
    let url_out = session.run_script(
        &doc,
        r#"app.launchURL({ cURL: "https://example.org/docs?a=1", bNewFrame: true }); app.execMenuItem({ cMenuItem: "FirstPage" }); var tid = app.setTimeOut({ cExpr: function () {}, nMilliseconds: 100 }); app.clearTimeOut({ oTime: tid });"#,
        &mut host,
        &answers(),
    );
    assert!(url_out.complete, "{:?}", url_out.diagnostics);
    assert!(url_out.effects.iter().any(|e| matches!(e, ActionEffect::OpenUri { uri } if uri == "https://example.org/docs?a=1")));
    assert!(session.pending_timers().is_empty(), "cleared timer must not remain scheduled");

    // 4. this.getField({ cName }), this.getNthFieldName({ nIndex }), this.resetForm({ aFields }),
    //    this.print({ ... }), this.gotoNamedDest({ cName }), this.submitForm({ bPDF: true, ... })
    let doc_out = session.run_script(
        &doc,
        r#"
        var n0 = this.getNthFieldName({ nIndex: 0 });
        this.getField({ cName: "other" }).value = String(n0);
        this.resetForm({ aFields: ["name"] });
        this.print({ bUI: false, nStart: 0, nEnd: 0 });
        this.print({ printParams: this.getPrintParams() });
        this.gotoNamedDest({ cName: "sec1" });
        this.submitForm({ cURL: "https://forms.example.org/doc.pdf", bPDF: true });
        "#,
        &mut host,
        &answers(),
    );
    assert!(doc_out.complete, "{:?}", doc_out.diagnostics);
    assert_eq!(doc_out.effects.iter().filter(|e| matches!(e, ActionEffect::Print)).count(), 2);
    assert!(doc_out.effects.iter().any(|e| matches!(e, ActionEffect::GoTo { page: 1, .. })), "{:?}", doc_out.effects);
    assert!(doc_out.effects.iter().any(|e| matches!(e, ActionEffect::SubmitForm { url, flags, .. } if url == "https://forms.example.org/doc.pdf" && (*flags & 256) != 0)));
    apply(&mut doc, doc_out);
    assert_eq!(text_value(&doc, "name"), "DefaultName", "resetForm with named aFields resets only that field");
    assert_eq!(text_value(&doc, "other"), "name", "getNthFieldName with named nIndex returned first field");

    // 5. Refused sinks parse object form cleanly and still throw NotAllowedError (never TypeError)
    let refused = session.run_script(
        &doc,
        r#"
        var errs = [];
        var calls = [
          function () { this.mailDoc({ bUI: false, cTo: "a@example.org", cSubject: "Hi" }); },
          function () { this.mailForm({ bUI: false, cTo: "a@example.org" }); },
          function () { app.mailMsg({ cTo: "a@example.org", cMsg: "Hi" }); },
          function () { this.exportAsFDF({ bAllFields: true, aFields: ["name"], cPath: "/tmp/x.fdf" }); },
          function () { this.exportAsXFDF({ bAllFields: true, cPath: "/tmp/x.xfdf" }); },
        ];
        for (var i = 0; i < calls.length; i++) {
          try { calls[i].call(this); errs.push("allowed"); } catch (e) { errs.push(e.name); }
        }
        this.getField({ cName: "other" }).value = errs.join(",");
        "#,
        &mut host,
        &answers(),
    );
    assert!(refused.complete, "{:?}", refused.diagnostics);
    apply(&mut doc, refused);
    assert_eq!(text_value(&doc, "other"), "NotAllowedError,NotAllowedError,NotAllowedError,NotAllowedError,NotAllowedError");

    // 6. Field, util, and color methods with named-parameter objects
    let helpers = session.run_script(
        &doc,
        r#"
        var cb = this.getField({ cName: "agree" });
        cb.checkThisBox({ nWidget: 0, bCheckIt: true });
        var checked = cb.isBoxChecked({ nWidget: 0 });
        var btn = this.getField({ cName: "go" });
        btn.buttonSetCaption({ cCaption: "Send", nFace: 0 });
        var cap = btn.buttonGetCaption({ nFace: 0 });
        var ch = this.getField({ cName: "pick" });
        ch.setItems({ oArray: [["One", "1"], ["Three", "3"]] });
        ch.insertItemAt({ cName: "Two", cExport: "2", nIdx: 1 });
        var mid = ch.getItemAt({ nIdx: 1, bExportValue: true });
        ch.deleteItemAt({ nIdx: 0 });
        var d = util.scand({ cFormat: "yyyy-mm-dd", cDate: "2026-12-09" });
        var ds = util.printd({ cFormat: "yyyy-mm-dd", oDate: d });
        var px = util.printx({ cFormat: "999-9999", cSource: "5551234" });
        var u = util.crackURL({ cURL: "https://example.org/p?q=1" });
        var chA = util.byteToChar({ nByte: 65 }) + util.charToByte({ cChar: "A" });
        var g = color.convert({ colorArray: color.white, cColorspace: "G" });
        var eq = color.equal({ colorArray1: color.black, colorArray2: ["RGB", 0, 0, 0] });
        this.getField({ cName: "other" }).value = [checked, cap, mid, ds, px, u.cHost, chA, g[0], eq].join("|");
        "#,
        &mut host,
        &answers(),
    );
    assert!(helpers.complete, "{:?}", helpers.diagnostics);
    apply(&mut doc, helpers);
    assert_eq!(text_value(&doc, "other"), "true|Send|2|2026-12-09|555-1234|example.org|A65|G|true");
}

#[test]
fn h05_rejected_choice_validation_aborts_fill() {
    let bytes = pdf(&[
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>
stream

endstream".to_string(),
        r#"<< /FT /Tx /T (note) /V (initial) /Type /Annot /Subtype /Widget /Rect [20 700 120 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) >>"#.to_string(),
        format!(
            "<< /FT /Ch /Ff 131072 /T (choice) /Opt [(A) (B)] /V (A) /Type /Annot /Subtype /Widget /Rect [20 660 120 680] /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /V {} >> >>",
            action("if (event.value === 'B') { event.rc = false; }")
        ),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
    ]);
    let mut doc = open(bytes);
    let err = reader_js::fill(
        &mut doc,
        &[("note".to_string(), Value::Text("updated".to_string())), ("choice".to_string(), Value::Choice(vec!["B".to_string()]))],
        &reader_js::FillOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err.code, "validation_failed");
    assert_eq!(err.field.as_deref(), Some("choice"));
    assert_eq!(text_value(&doc, "note"), "initial", "aborted fill must leave earlier fields untouched");
    let choice = forms::fields(&doc).into_iter().find(|f| f.name == "choice").unwrap();
    assert_eq!(choice.value, Value::Choice(vec!["A".to_string()]), "rejected choice value must stay unchanged");
}

// ---------- document scripts: one that throws, and the document as their global object ----------

/// A one-page form with a text field `name` (its `/AA /V` running `validate`, if any), a text
/// field `out`, and `names` as its document scripts in that order. `xfa`: the AcroForm carries an
/// XFA form too, as every current IRS form does.
fn names_form(names: &[(&str, &str)], validate: Option<&str>, xfa: bool) -> Vec<u8> {
    form_with(names, validate.map(|code| format!("/AA << /V {} >>", action(code))).unwrap_or_default(), String::new(), xfa)
}

/// `names_form` with `name`'s and `out`'s dictionaries' extra entries given whole (`/AA << … >>`);
/// `out` is the form's calculation order.
fn form_with(names: &[(&str, &str)], name_extra: String, out_extra: String, xfa: bool) -> Vec<u8> {
    let tree: Vec<String> = names.iter().enumerate().map(|(i, (name, _))| format!("({name}) {} 0 R", 10 + i)).collect();
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R {} /AcroForm << /Fields [5 0 R 6 0 R] /CO [6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> {} >> >>",
            if names.is_empty() { String::new() } else { "/Names << /JavaScript 8 0 R >>".to_string() },
            if xfa { "/XFA 9 0 R" } else { "" },
        ),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        format!("<< /FT /Tx /T (name) /Type /Annot /Subtype /Widget /Rect [20 700 220 720] /P 3 0 R /DA (/Helv 10 Tf 0 g) {name_extra} >>"),
        format!("<< /FT /Tx /T (out) /Type /Annot /Subtype /Widget /Rect [20 660 220 680] /P 3 0 R /DA (/Helv 10 Tf 0 g) {out_extra} >>"),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        format!("<< /Names [{}] >>", tree.join(" ")),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
    ];
    objects.extend(names.iter().map(|(_, code)| action(code)));
    pdf(&objects)
}

fn fill_name(doc: &mut EditDoc, value: &str) -> Result<reader_js::FillReport, reader_js::FillError> {
    reader_js::fill(doc, &[("name".to_string(), Value::Text(value.to_string()))], &reader_js::FillOptions::default())
}

#[test]
fn irs_opening_scripts_run_clean_and_a_documents_globals_are_its_properties() {
    // The three document scripts every current IRS form opens with (messages shortened), then a
    // script declaring globals both ways; the field's check reads all of them.
    let mut doc = open(names_form(
        &[
            ("0100_VersChkStrings", r#"if (typeof(this.ADBE) == "undefined") this.ADBE = new Object(); ADBE.LANGUAGE = "ENU"; ADBE.Viewer_string_Title = "Viewer";"#),
            (
                "0100_VersChkVars",
                r#"if (typeof(ADBE.Reader_Value_Asked) == "undefined") ADBE.Reader_Value_Asked = false; if (typeof(ADBE.Reader_Need_Version) == "undefined" || ADBE.Reader_Need_Version < 9.0) { ADBE.Reader_Need_Version = 9.0; ADBE.SYSINFO = "?p=" + app.platform + "&v=" + app.viewerVersion; }"#,
            ),
            (
                "0200_VersChkCode_XFACheck",
                r#"if (typeof(xfa_installed) == "undefined" || typeof(xfa_version) == "undefined" || xfa_version < 2.8) { if (app.alert("This form needs a newer viewer.", 1, 1) == 1) app.findComponent({cType: "Plugin", cName: "XFA", cVer: "2.8"}); }"#,
            ),
            ("globals", "var bar = 2; this.foo = 1; function helper() { return 40; } const K = 2; class Box { size() { return 3; } }"),
        ],
        Some(r#"getField("out").value = [ADBE.LANGUAGE, this.ADBE === ADBE, this.bar, foo, helper() + K, this.helper === helper, new Box().size()].join(",");"#),
        true,
    ));
    let report = fill_name(&mut doc, "Robin Okafor").unwrap();
    assert!(report.scripts.diagnostics.is_empty(), "{:?}", report.scripts.diagnostics);
    assert!(report.scripts.prompts.is_empty(), "an XFA form whose AcroForm fills here gets no version warning: {:?}", report.scripts.prompts);
    assert_eq!(text_value(&doc, "name"), "Robin Okafor");
    assert_eq!(text_value(&doc, "out"), "ENU,true,2,1,42,true,3");
}

#[test]
fn a_throwing_document_script_is_reported_once_and_costs_no_value() {
    let mut doc = open(names_form(&[("boom", "undefinedThing.x = 1;"), ("after", r#"this.after = "ran";"#)], Some("getField(\"out\").value = after;"), false));
    let report = fill_name(&mut doc, "Robin").unwrap();
    assert_eq!(text_value(&doc, "name"), "Robin");
    assert_eq!(report.filled[0].to, "Robin");
    assert_eq!(text_value(&doc, "out"), "ran", "the script after the one that threw ran, and its global reached the field's script");
    assert_eq!(report.scripts.diagnostics, ["document script boom: ReferenceError: Unknown identifier 'undefinedThing'."]);
}

#[test]
fn a_field_script_that_throws_keeps_the_value_and_one_that_refuses_it_writes_nothing() {
    let mut thrown = open(names_form(&[], Some("nope.x = 1;"), false));
    let report = fill_name(&mut thrown, "Robin").unwrap();
    assert_eq!(text_value(&thrown, "name"), "Robin");
    assert!(report.scripts.diagnostics.iter().any(|d| d.contains("Unknown identifier 'nope'")), "{:?}", report.scripts.diagnostics);

    let mut refused = open(names_form(&[], Some("event.rc = false;"), false));
    let err = fill_name(&mut refused, "Robin").unwrap_err();
    assert_eq!((err.code, err.field.as_deref()), ("validation_failed", Some("name")));
    assert_eq!(text_value(&refused, "name"), "");

    // A check that never ends is no answer: the fill fails, and nothing is written.
    let mut stuck = open(names_form(&[], Some("while (true) {}"), false));
    let err = fill_name(&mut stuck, "Robin").unwrap_err();
    assert_eq!(err.code, "script_error", "{err}");
    assert_eq!(text_value(&stuck, "name"), "");
}

#[test]
fn document_globals_never_rebind_the_document_api_or_reach_other_objects() {
    let mut doc = open(names_form(
        &[
            ("a", "function calculate() { return 1; } this.ADBE = {}; this.numPages = 100; this.after = 1;"),
            ("b", r#"getField("out").value = [typeof this.calculate, this.numPages, typeof this.getField, ({}).ADBE === undefined, typeof ADBE, typeof after].join(",");"#),
            ("c", "return;"),
        ],
        None,
        false,
    ));
    let report = fill_name(&mut doc, "Robin").unwrap();
    assert_eq!(text_value(&doc, "out"), "boolean,1,function,true,object,undefined");
    assert_eq!(text_value(&doc, "name"), "Robin");
    let diagnostics = &report.scripts.diagnostics;
    assert!(diagnostics.iter().any(|d| d.starts_with("document script a: TypeError")), "{diagnostics:?}");
    assert!(diagnostics.iter().any(|d| d.starts_with("document script c: SyntaxError")), "a top-level return is refused, not run: {diagnostics:?}");
}

#[test]
fn the_document_scripts_run_once_whatever_the_first_event() {
    let beeps = |effects: &[ActionEffect]| effects.iter().filter(|e| matches!(e, ActionEffect::Beep)).count();
    let bytes = names_form(&[("hello", r#"app.alert("hello"); app.beep();"#)], None, false);
    let mut doc = open(bytes.clone());
    let report = fill_name(&mut doc, "Robin").unwrap();
    assert_eq!((report.scripts.prompts.len(), beeps(&report.scripts.effects)), (1, 1), "{report:?}");

    // A focus before the document opens: the scripts ran for the focus, and opening doesn't run them again.
    let doc = open(bytes);
    let mut js = JsSession::new(&doc).unwrap();
    let mut host = Host { automatic: Some(PromptAnswer::Ok), ..Host::default() };
    let focused = js.focus(&doc, "name", &mut host, &answers());
    let opened = js.open(&doc, &mut host, &answers());
    assert_eq!(beeps(&focused.effects) + beeps(&opened.effects), 1, "{focused:?} {opened:?}");
}

#[test]
fn a_prompt_in_a_document_script_is_answered_on_the_replay_of_any_first_event() {
    // The document scripts ask first, then the field's check: an interactive host pauses on both,
    // and the replay with both answers gives each script its own.
    let bytes = names_form(
        &[("boom", "undefinedThing.x = 1;"), ("ask", r#"this.ans = app.response({cQuestion: "who?"}); getField("out").value = "doc:" + this.ans;"#)],
        Some(r#"var v = app.response({cQuestion: "val?"}); event.value = event.value + ":" + v;"#),
        false,
    );
    let mut doc = open(bytes);
    let mut js = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let paused = js.commit_text(&doc, "name", "Robin", 2, &mut host, &answers());
    assert!(!paused.js.complete && !paused.accepted, "{paused:?}");
    assert_eq!(paused.js.pending.len(), 2, "{:?}", paused.js.pending);
    let mut given = answers();
    given.insert(0, PromptAnswer::Text("ALICE".into()));
    given.insert(1, PromptAnswer::Text("V".into()));
    let done = js.commit_text(&doc, "name", "Robin", 2, &mut host, &given);
    assert!(done.js.complete && done.accepted, "{done:?}");
    assert!(done.js.diagnostics.iter().any(|d| d.starts_with("document script boom:")), "{:?}", done.js.diagnostics);
    apply(&mut doc, done.js);
    assert_eq!((text_value(&doc, "name"), text_value(&doc, "out")), ("Robin:V".to_string(), "doc:ALICE".to_string()));
}

#[test]
fn a_calculation_that_puts_a_filled_value_back_is_the_documents_doing_not_a_failure() {
    let calc = action(r#"if (Number(getField("name").value) < 0) getField("name").value = ""; event.value = "clamped";"#);
    let mut doc = open(form_with(&[], String::new(), format!("/AA << /C {calc} >>"), false));
    let report = fill_name(&mut doc, "-10").unwrap();
    assert_eq!((text_value(&doc, "name"), text_value(&doc, "out")), (String::new(), "clamped".to_string()), "{report:?}");
}

#[test]
fn bundling_keeps_a_scripts_statements_and_the_bundles_own_names_apart() {
    // A lifted function leaves its statement boundary behind (no ASI merge into a call), a script
    // can't shadow the bundle's bridges, a refused script leaves no global, and one that doesn't
    // parse is reported once: the field's check still runs and refuses.
    let mut doc = open(names_form(
        &[
            ("asi", "this.ADBE = new Object()\nfunction helper() { return 42; }\n(function () { ADBE.LANGUAGE = \"ENU\"; })()"),
            ("shadow", "var __docGlobal = 1; var __pdf_script_error = 2; __dl0g = 3; undefinedThing.x = 1;"),
            ("refused", "this.leaked = 1; return;"),
            ("broken", "function ("),
            ("after", r#"getField("out").value = [ADBE.LANGUAGE, helper(), "leaked" in this].join(",");"#),
        ],
        Some("event.rc = false;"),
        false,
    ));
    let err = fill_name(&mut doc, "Robin").unwrap_err();
    assert_eq!(err.code, "validation_failed", "{err}");

    let mut doc = open(names_form(&[("asi", "this.ADBE = new Object()\nfunction helper() { return 42; }\n(function () { ADBE.LANGUAGE = \"ENU\"; })()"), ("refused", "this.leaked = 1; return;"), ("broken", "function ("), ("scratch", "__tmp = 2;"), ("after", r#"getField("out").value = [ADBE.LANGUAGE, helper(), "leaked" in this, __tmp].join(",");"#)], None, false));
    let report = fill_name(&mut doc, "Robin").unwrap();
    assert_eq!(text_value(&doc, "out"), "ENU,42,false,2");
    let broken = report.scripts.diagnostics.iter().filter(|d| d.contains("broken") || d.contains("NamesInit")).count();
    assert_eq!(broken, 1, "{:?}", report.scripts.diagnostics);
}

#[test]
fn plugin_result_budgets_survive_mixed_logical_and_conditional_types() {
    use reader_js::plugin::{Failure, Program};

    let repeated = |name: &str| (1..=32).map(|i| format!("a{i}:{name}")).collect::<Vec<_>>().join(",");
    let logical = format!(
        "const s=0||\"{}\";const s1=s+s,s2=s1+s1,s3=s2+s2,s4=s3+s3;\
         const s5=s4+s4,s6=s5+s5,s7=s6+s6;const o1={{{}}};\
         const o2={{p:o1,q:o1,r:o1}};return {{u:o2,v:o2}};",
        "A".repeat(3800),
        repeated("s7")
    );
    let conditional = format!(
        "const s=\"{}\";const a={{a:s,b:s,c:s}};const b=true?a:0;\
         const c={{{}}};const d=true?c:0;return {{{}}};",
        "A".repeat(2000),
        repeated("b"),
        repeated("d")
    );
    for source in [logical, conditional] {
        assert!(matches!(Program::compile(&source), Err(Failure::Limit)));
    }
}

// ---------- scripted tabs (#648) ----------

/// A form whose "tabs" are push buttons, as some administrative forms make them: each calls a
/// document-level function that hides one tab's fields and shows another's. The document script
/// adds its own colours to `color`, calls its functions without a receiver (their `this` must be
/// the document), reads its state back from hidden fields with `eval` when it opens and writes it
/// with `toSource()` when the document is saved.
fn tabbed_form() -> Vec<u8> {
    let script = r##"
color.tabOn = ["RGB", 0.33, 0.53, 0.55];
color.tabOff = ["G", 0.75];
var activeTab;
var tabFields = [];
function start() { loadState(); }
function loadState() {
    var parts = this.getField("state").value.split("#");
    for (var i = 0; i < parts.length; i++) {
        if (parts[i] != "") eval(parts[i]);
    }
    tabFields = eval(this.getField("stateTabs").value);
}
function showTab(n) {
    if (n == activeTab) return;
    for (var i = 0; i < tabFields[activeTab].length; i++) this.getField(tabFields[activeTab][i]).display = display.hidden;
    for (var i = 0; i < tabFields[n].length; i++) this.getField(tabFields[n][i]).display = display.visible;
    this.getField("tab" + activeTab).fillColor = color.tabOff;
    this.getField("tab" + n).fillColor = color.tabOn;
    activeTab = n;
}
function saveState() {
    showTab(1);
    this.getField("state").value = "activeTab=" + activeTab + "#";
    this.getField("stateTabs").value = tabFields.toSource();
}
"##;
    // 1 catalog, 2 pages, 3 page, 4 contents, 5 font, 6 to 8 the scripts, then the widgets.
    let mut objects = vec![
        String::new(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>"#.to_string(),
        String::new(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"#.to_string(),
        action(script),
        action("this.start();"),
        action("saveState();"),
    ];
    let mut widgets = Vec::new();
    let mut add = |objects: &mut Vec<String>, body: String| {
        objects.push(body);
        widgets.push(objects.len());
    };
    for n in 1..=3 {
        let bg = if n == 1 { "0.33 0.53 0.55" } else { "0.75" };
        let rect = format!("{} 724 {} 744", 40 + (n - 1) * 154, 190 + (n - 1) * 154);
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (tab{n}) /Rect [{rect}] /P 3 0 R /F 4 /MK << /BG [{bg}] >> /DA (/Helv 9 Tf 0 g) /A {} >>", action(&format!("showTab({n});"))));
    }
    let inputs = [("claimantName", 1), ("claimantId", 1), ("projectLead", 2), ("projectRef", 2), ("tripFrom", 3), ("tripTo", 3)];
    for (i, (name, tab)) in inputs.iter().enumerate() {
        let y = 690 - (i as i32 % 2) * 24;
        let flags = if *tab == 1 { 4 } else { 2 };
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 1 /T ({name}Label) /V ({name}:) /Rect [40 {y} 114 {}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) >>", y + 16));
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [120 {y} 400 {}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) >>", y + 16));
    }
    let tabs = r#"[null, ["claimantNameLabel", "claimantName", "claimantIdLabel", "claimantId"], ["projectLeadLabel", "projectLead", "projectRefLabel", "projectRef"], ["tripFromLabel", "tripFrom", "tripToLabel", "tripTo"]]"#;
    for (name, value) in [("state", "activeTab=1#"), ("stateTabs", tabs)] {
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /V ({}) /Rect [0 0 0 0] /P 3 0 R /F 2 >>", esc(value)));
    }
    let refs: Vec<String> = widgets.iter().map(|n| format!("{n} 0 R")).collect();
    let refs = refs.join(" ");
    objects[0] = format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{refs}] /DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> /Names << /JavaScript << /Names [(tabs) 6 0 R] >> >> /OpenAction 7 0 R /AA << /WS 8 0 R >> >>");
    objects[2] = format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [{refs}] >>");
    pdf(&objects)
}

/// Which of the tabs' input fields are on screen.
fn shown(doc: &EditDoc) -> Vec<String> {
    let names = ["claimantName", "claimantId", "projectLead", "projectRef", "tripFrom", "tripTo"];
    forms::fields(doc)
        .into_iter()
        .filter(|f| names.contains(&f.name.as_str()) && f.widgets.iter().all(|w| w.is_visible()))
        .map(|f| f.name)
        .collect()
}

fn background(doc: &EditDoc, name: &str) -> Option<[f64; 3]> {
    forms::fields(doc).into_iter().find(|f| f.name == name).and_then(|f| f.widgets[0].background)
}

/// #648: pressing a tab did nothing. The document script stopped at `color.tabOn = …` (`color` was
/// frozen), `loadState()` called without a receiver had no `this`, and there was no `eval` (nor
/// `toSource()` for the save).
#[test]
fn push_button_tabs_switch_and_keep_their_state_across_a_save() {
    let mut doc = open(tabbed_form());
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let o = session.open(&doc, &mut host, &answers());
    assert!(o.diagnostics.is_empty(), "{:?}", o.diagnostics);
    apply(&mut doc, o);
    assert_eq!(shown(&doc), ["claimantName", "claimantId"]);

    let o = session.click_pushbutton(&doc, "tab2", &mut host, &answers());
    assert!(o.diagnostics.is_empty(), "{:?}", o.diagnostics);
    apply(&mut doc, o);
    assert_eq!(shown(&doc), ["projectLead", "projectRef"]);
    assert_eq!(background(&doc, "tab2"), Some([0.33, 0.53, 0.55]));
    assert_eq!(background(&doc, "tab1"), Some([0.75, 0.75, 0.75]));

    // Saving writes the state back with toSource(), in the format the form itself was written in.
    let o = session.will_save(&doc, &mut host, &answers());
    assert!(o.diagnostics.is_empty(), "{:?}", o.diagnostics);
    apply(&mut doc, o);
    assert_eq!(text_value(&doc, "state"), "activeTab=1#");
    assert_eq!(
        text_value(&doc, "stateTabs"),
        r#"[null, ["claimantNameLabel", "claimantName", "claimantIdLabel", "claimantId"], ["projectLeadLabel", "projectLead", "projectRefLabel", "projectRef"], ["tripFromLabel", "tripFrom", "tripToLabel", "tripTo"]]"#
    );
    let saved = doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }).unwrap();

    // Reopened, it reads that state back with eval and switches again.
    let mut doc = open(saved);
    let mut session = JsSession::new(&doc).unwrap();
    let o = session.open(&doc, &mut host, &answers());
    apply(&mut doc, o);
    let o = session.click_pushbutton(&doc, "tab3", &mut host, &answers());
    assert!(o.diagnostics.is_empty(), "{:?}", o.diagnostics);
    apply(&mut doc, o);
    assert_eq!(shown(&doc), ["tripFrom", "tripTo"]);
    assert!(session.diagnostics().is_empty(), "{:?}", session.diagnostics());
}

/// Run `code` as a link script on `doc` and read what it left in `out`.
fn run_out(session: &mut JsSession, doc: &mut EditDoc, code: &str) -> String {
    let mut host = Host::default();
    let o = session.run_script(doc, code, &mut host, &answers());
    apply(doc, o);
    text_value(doc, "out")
}

fn out_form() -> EditDoc {
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
    ];
    open(pdf(&objects))
}

/// What the tabs rely on, each on its own: `this` in a function called without a receiver, `eval`
/// in the caller's scope, `toSource()`, and a `color` a document can add to. Each document keeps
/// its own: what one adds to `color` or to a built-in prototype, another doesn't see. And `eval`
/// is a script like any other, under the same limits.
#[test]
fn eval_to_source_this_and_color_behave_as_legacy_forms_expect() {
    let mut doc = out_form();
    let mut session = JsSession::new(&doc).unwrap();
    // A snippet that throws says so, rather than leaving the last one's value.
    let mut run = |code: &str| run_out(&mut session, &mut doc, &format!("var v; try {{ v = String((function () {{ {code} }})()); }} catch (e) {{ v = 'THROW ' + e; }} this.getField('out').value = v;"));

    // A sloppy function called bare, or through `.call(null)`, gets the document; a receiver, a
    // strict function and a class method keep theirs.
    assert_eq!(run("function f() { return this === doc; } var o = {f: function () { return this === o; }}; return [f(), f.call(null), o.f()].join();"), "true,true,true");
    assert_eq!(run(r#"function s() { "use strict"; return typeof this; } class K { m() { return typeof this; } } var m = new K().m; return s() + " " + m();"#), "undefined undefined");

    // eval sees and writes the caller's bindings and the document's, and returns the last value.
    assert_eq!(run("var a = 1; function g() { var b = 2; eval('b = b + a; this.made = 5'); return b; } return g() + ':' + this.made + ':' + eval('1; 2');"), "3:5:2");
    assert_eq!(run("var e = eval; return e('typeof this.getField') + ':' + eval('\"x\"');"), "function:x");
    assert_eq!(run("try { eval('var = ;'); } catch (e) { return e.name; }"), "SyntaxError");
    // What it declares: its `var`s and functions land where a sloppy eval puts them (here, the
    // document), its `let` stays its own and its functions still see it.
    assert_eq!(run("return eval('let k = 2; function twice() { return k * 2; } var got = twice(); got') + ':' + this.got + ':' + typeof this.k;"), "4:4:undefined");
    // A `var` it declares is the caller's binding as it runs; what it calls, however it calls it,
    // gets no receiver of the transform's own; `delete` of a caller's binding deletes nothing.
    assert_eq!(run("var c = 1; function getC() { return c; } return eval('var c = 2; getC()') + ':' + c;"), "2:2");
    assert_eq!(run("function f() { return this === doc; } return [eval('f()'), eval('(f)()'), eval('f`x`')].join();"), "true,true,true");
    assert_eq!(run("var a = 1; return eval('delete a; a') + ':' + a;"), "1:1");
    // A name spelled with escapes is still the script's own, not the transform's.
    assert_eq!(run(r"function f() { var _\u005fdl0d = {fake: 1}; return this === doc; } return f();"), "true");

    // toSource prints what SpiderMonkey prints, and eval reads it back.
    assert_eq!(run(r#"return ({a: 1, "b c": [1, , "q\"é"], u: undefined}).toSource();"#), r#"({a:1, 'b c':[1, , "q\"\xE9"], u:(void 0)})"#);
    assert_eq!(run("var o = {a: [1, {b: 'c'}], 'd e': null}; return uneval(eval(o.toSource())) === o.toSource();"), "true");
    // Keys past an array index are quoted, so they read back as written; what a script adds to
    // Object.prototype changes nothing printed.
    assert_eq!(run(r#"var o = {"9007199254740993": 1}; return uneval(eval(o.toSource())) === o.toSource() && o.toSource();"#), r#"({'9007199254740993':1})"#);
    assert_eq!(run(r#"Object.prototype.a = "BOOM"; var s = uneval("a\nb"); delete Object.prototype.a; return s;"#), r#""a\nb""#);
    // A value that leads back to itself (only a getter can, here) stops at the repeat.
    assert_eq!(run("var o = {get me() { return o; }, n: [1]}; return o.toSource();"), "({me:{}, n:[1]})");
    // Neither adds anything a for..in sees.
    assert_eq!(run("var k = []; for (var p in {z: 1}) k.push(p); for (var q in [7]) k.push(q); return k.join();"), "z,0");

    // color takes new colours; its own stay as they are.
    assert_eq!(run(r#"color.tabOn = ["G", 0.5]; color.red = ["G", 0]; Object.prototype.planted = 1; return color.tabOn + " " + color.red;"#), "G,0.5 RGB,1,0,0");

    // Another document starts from its own `color` and its own built-ins.
    let mut other = out_form();
    let mut fresh = JsSession::new(&other).unwrap();
    let seen = run_out(&mut fresh, &mut other, "this.getField('out').value = typeof color.tabOn + ' ' + typeof ({}).planted;");
    assert_eq!(seen, "undefined undefined");

    // A runaway eval stops as any runaway script does: the session's limit, not the process.
    let mut host = Host::default();
    session.run_script(&doc, "eval('while (true) {}');", &mut host, &answers());
    assert!(session.is_poisoned());
}

/// A document script nested deeply enough overflowed the stack of the transforms that prepare it
/// (oxc's parser has no guard of its own), which aborted the app on opening the document. It is
/// refused as too deep now, and the rest of the document's scripts run; so is such a text in eval.
#[test]
fn a_deeply_nested_script_is_refused_without_overflowing_the_stack() {
    let deep = format!("var x = {}{};", "[".repeat(400_000), "]".repeat(400_000));
    let objects = vec![
        r#"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> /Names << /JavaScript << /Names [(a) 6 0 R (b) 7 0 R] >> >> >>"#.to_string(),
        r#"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>"#.to_string(),
        r#"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>"#.to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        r#"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>"#.to_string(),
        "<< /S /JavaScript /JS 8 0 R >>".to_string(),
        action("this.getField('out').value = 'ran';"),
        format!("<< /Length {} >>\nstream\n{deep}\nendstream", deep.len() + 1),
    ];
    let mut doc = open(pdf(&objects));
    let mut session = JsSession::new(&doc).unwrap();
    let mut host = Host::default();
    let o = session.open(&doc, &mut host, &answers());
    // Dropped from the bundle, the deep script is the session's report; the other one ran.
    assert!(session.diagnostics().iter().any(|d| d.contains("document script a") && d.contains("nested")), "{:?}", session.diagnostics());
    apply(&mut doc, o);
    assert_eq!(text_value(&doc, "out"), "ran");

    let code = r#"try { eval("[".repeat(400000)); this.getField("out").value = "parsed"; } catch (e) { this.getField("out").value = e.name; }"#;
    assert_eq!(run_out(&mut session, &mut doc, code), "SyntaxError");
}