//! Running one event: the host bridges the prelude calls, the event object it gets, and the
//! calculation cascade.
//!
//! Everything here runs inside one `LiveSession::enter_with`, so a form event is a handful of
//! direct Rust-to-JS calls: no JSON, no promises, no thread hand-off. The bridges borrow the
//! session's state only for the microseconds they need it; none of them calls back into JS while
//! holding it, which is what keeps a re-entrant `calculateNow()` (or a field setter called from
//! inside a handler) safe.

use std::cell::RefCell;
use std::rc::Rc;

use psychoscript::{Args, HostCtx, Val};
use reader_core::action::OcgStateChange;
use reader_ops::action::{ActionEffect, AlertKind, HostPrompt, PromptAnswer};
use reader_ops::edit::forms::{ColorSpec, Kind, Value};

use crate::bundle::Trigger;
use crate::limits::MAX_CALC_PASSES;
use crate::session::{HostState, Key};

/// What an event's `target` is.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    Doc,
    Page,
    Field(String),
}

/// One event to run, in the shape the prelude's `__mkEvent` expects.
#[derive(Clone, Debug)]
pub(crate) struct Spec {
    pub name: &'static str,
    pub target: Target,
    pub value: String,
    pub change: String,
    pub change_ex: Option<String>,
    pub sel_start: i64,
    pub sel_end: i64,
    pub will_commit: bool,
    pub commit_key: i64,
    pub key_down: bool,
    pub field_full: bool,
    pub rc: bool,
}

impl Spec {
    pub fn new(name: &'static str, target: Target) -> Spec {
        Spec {
            name,
            target,
            value: String::new(),
            change: String::new(),
            change_ex: None,
            sel_start: -1,
            sel_end: -1,
            will_commit: false,
            commit_key: 0,
            key_down: false,
            field_full: false,
            rc: true,
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Spec {
        self.value = value.into();
        self
    }
}

/// What a handler left behind.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ran {
    pub rc: bool,
    pub value: String,
}

/// What the session knows about the document when the VM starts.
#[derive(Clone, Debug, Default)]
pub(crate) struct HostInfo {
    pub info: std::collections::HashMap<&'static str, String>,
    pub pages: usize,
    pub page: usize,
    pub page_size: [f64; 2],
    pub file_size: u64,
}

// ---------- bridges ----------

/// Install every host bridge, then report the document metadata to the state.
pub(crate) fn install(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
    info: HostInfo,
) -> Result<(), String> {
    {
        let mut st = state.borrow_mut();
        st.info = info.info;
        st.pages = info.pages;
        st.page = info.page;
        st.page_size = info.page_size;
        st.file_size = info.file_size;
    }
    bridge(ctx, state, "__pdf_get", get_field)?;
    bridge(ctx, state, "__pdf_set", set_field)?;
    bridge(ctx, state, "__pdf_field_id", field_id)?;
    bridge(ctx, state, "__pdf_name_of", name_of)?;
    bridge(ctx, state, "__pdf_num_fields", num_fields)?;
    bridge(ctx, state, "__pdf_nth_field", nth_field)?;
    bridge(ctx, state, "__pdf_get_array", get_array)?;
    bridge(ctx, state, "__pdf_check", check_box)?;
    bridge(ctx, state, "__pdf_is_checked", is_checked)?;
    bridge(ctx, state, "__pdf_default_checked", default_checked)?;
    bridge(ctx, state, "__pdf_doc_get", doc_get)?;
    bridge(ctx, state, "__pdf_doc_set", doc_set)?;
    bridge(ctx, state, "__pdf_info", info_get)?;
    bridge(ctx, state, "__pdf_alert", alert)?;
    bridge(ctx, state, "__pdf_response", response)?;
    bridge(ctx, state, "__pdf_beep", beep)?;
    bridge(ctx, state, "__pdf_launch", launch)?;
    bridge(ctx, state, "__pdf_menu", menu)?;
    bridge(ctx, state, "__pdf_focus", focus)?;
    bridge(ctx, state, "__pdf_calculate_now", calculate_now)?;
    bridge(ctx, state, "__pdf_reset", reset)?;
    bridge(ctx, state, "__pdf_print", print_doc)?;
    bridge(ctx, state, "__pdf_submit", submit)?;
    bridge(ctx, state, "__pdf_ocg_count", ocg_count)?;
    bridge(ctx, state, "__pdf_ocg_name", ocg_name)?;
    bridge(ctx, state, "__pdf_ocg_state", ocg_state)?;
    bridge(ctx, state, "__pdf_ocg_init_state", ocg_init_state)?;
    bridge(ctx, state, "__pdf_ocg_locked", ocg_locked)?;
    bridge(ctx, state, "__pdf_ocg_set_state", ocg_set_state)?;
    bridge(ctx, state, "__pdf_goto", goto)?;
    bridge(ctx, state, "__pdf_now", now)?;
    bridge(ctx, state, "__pdf_random", random)?;
    bridge(ctx, state, "__pdf_publish_event", publish_event)?;
    bridge(ctx, state, "__pdf_script_error", script_error)?;
    bridge(ctx, state, "__pdf_eval", eval)?;
    Ok(())
}

fn bridge<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    name: &str,
    f: impl for<'b> Fn(&mut HostCtx<'b>, &Rc<RefCell<HostState>>, Args<'b>) -> Result<Val<'b>, Val<'b>>
    + 'static,
) -> Result<(), String> {
    let held = Rc::clone(state);
    let function = ctx
        .local_fn(name, move |ctx, args| f(ctx, &held, args))
        .map_err(|_| format!("the engine refused to register {name}"))?;
    ctx.set_global(name, function)
        .map_err(|_| format!("the engine refused to publish {name}"))?;
    Ok(())
}

fn text_of<'a>(ctx: &HostCtx<'a>, value: Val<'a>) -> String {
    match ctx.type_of(value) {
        "string" => ctx.text(value).map(|s| s.into_owned()).unwrap_or_default(),
        "number" => number_text(value.as_f64().unwrap_or(0.0)),
        "boolean" => {
            if value.as_bool() == Some(true) {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        "undefined" | "null" => String::new(),
        _ => ctx.text(value).map(|s| s.into_owned()).unwrap_or_default(),
    }
}

/// A number as JavaScript's ToString writes it (integers without a fractional part).
fn number_text(n: f64) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n < 0.0 {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        if n.abs() <= i64::MAX as f64 {
            return format!("{}", n as i64);
        }
        return format!("{n}");
    }
    format!("{n}")
}

fn loose_text<'a>(ctx: &HostCtx<'a>, value: Val<'a>) -> String {
    if value.is_undefined() || value.is_null() {
        return String::new();
    }
    text_of(ctx, value)
}

fn number(value: Val<'_>) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

fn denied<'a>(ctx: &mut HostCtx<'a>, what: &str) -> Val<'a> {
    ctx.string(&format!("NotAllowedError: {what}"))
}

fn field_index(state: &Rc<RefCell<HostState>>, id: f64) -> Option<usize> {
    let st = state.borrow();
    let index = id as usize;
    if id >= 0.0 && index < st.shadow.len() {
        Some(index)
    } else {
        None
    }
}

fn colors<'a>(ctx: &mut HostCtx<'a>, color: Option<ColorSpec>) -> Val<'a> {
    match color {
        Some(ColorSpec::Transparent) => {
            let space = ctx.string("T");
            ctx.array(&[space])
        }
        Some(ColorSpec::Gray(g)) => {
            let space = ctx.string("G");
            ctx.array(&[space, Val::num(f64::from(g))])
        }
        Some(ColorSpec::Rgb(r, g, b)) => {
            let space = ctx.string("RGB");
            ctx.array(&[
                space,
                Val::num(f64::from(r)),
                Val::num(f64::from(g)),
                Val::num(f64::from(b)),
            ])
        }
        Some(ColorSpec::Cmyk(c, m, y, k)) => {
            let space = ctx.string("CMYK");
            ctx.array(&[
                space,
                Val::num(f64::from(c)),
                Val::num(f64::from(m)),
                Val::num(f64::from(y)),
                Val::num(f64::from(k)),
            ])
        }
        None => {
            let space = ctx.string("G");
            ctx.array(&[space, Val::num(0.0)])
        }
    }
}

fn parse_color<'a>(ctx: &mut HostCtx<'a>, value: Val<'a>) -> Option<ColorSpec> {
    if !ctx.is_array(value) {
        return None;
    }
    let space = match ctx.get_index(value, 0) {
        Ok(space) => text_of(ctx, space),
        Err(_) => return None,
    };
    let mut component = |index: u32| -> f32 {
        match ctx.get_index(value, index) {
            Ok(item) => number(item) as f32,
            Err(_) => 0.0,
        }
    };
    Some(match space.as_str() {
        "T" => ColorSpec::Transparent,
        "G" => ColorSpec::Gray(component(1).clamp(0.0, 1.0)),
        "RGB" => ColorSpec::Rgb(
            component(1).clamp(0.0, 1.0),
            component(2).clamp(0.0, 1.0),
            component(3).clamp(0.0, 1.0),
        ),
        "CMYK" => ColorSpec::Cmyk(
            component(1).clamp(0.0, 1.0),
            component(2).clamp(0.0, 1.0),
            component(3).clamp(0.0, 1.0),
            component(4).clamp(0.0, 1.0),
        ),
        _ => return None,
    })
}

fn value_for<'a>(ctx: &mut HostCtx<'a>, kind: &Kind, value: Val<'a>) -> Value {
    match kind {
        Kind::Check | Kind::Radio => {
            if value.as_bool().is_some() {
                return Value::On(value.as_bool().unwrap_or(false).then(|| "Yes".to_string()));
            }
            let name = loose_text(ctx, value);
            Value::On(if name.is_empty() || name == "Off" {
                None
            } else {
                Some(name)
            })
        }
        Kind::Combo { .. } | Kind::List { .. } => {
            if ctx.is_array(value) {
                let mut list = Vec::new();
                let mut i = 0u32;
                loop {
                    match ctx.get_index(value, i) {
                        Ok(item) if !item.is_undefined() => list.push(loose_text(ctx, item)),
                        _ => break,
                    }
                    i += 1;
                }
                Value::Choice(list)
            } else {
                let one = loose_text(ctx, value);
                Value::Choice(if one.is_empty() {
                    Vec::new()
                } else {
                    vec![one]
                })
            }
        }
        _ => Value::Text(loose_text(ctx, value)),
    }
}

fn get_field<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::undefined());
    };
    let code = number(args.get(1)) as u32;
    // The field is borrowed, not cloned: this is the hot path of every script property read, and
    // nothing below runs JavaScript (string/number/array construction only), so a bridge cannot
    // re-enter and borrow the state again.
    let st = state.borrow();
    let Some(field) = st.shadow.fields.get(index) else {
        return Ok(Val::undefined());
    };
    Ok(match code {
        0 => ctx.string(&field.text()),
        1 => ctx.string(&field.display_text()),
        2 => match &field.default {
            Some(value) => match value {
                Value::Text(t) => ctx.string(t),
                Value::On(Some(on)) => ctx.string(on),
                Value::On(None) => ctx.string("Off"),
                Value::Choice(list) => ctx.string(&list.join(",")),
            },
            None => Val::undefined(),
        },
        3 => Val::num(f64::from(field.display)),
        4 => Val::bool(field.readonly),
        5 => Val::bool(field.required),
        6 => colors(ctx, field.text_color),
        7 => colors(ctx, field.fill_color),
        8 => colors(ctx, field.stroke_color),
        9 => Val::num(field.text_size),
        10 => Val::num(field.options.len() as f64),
        11 => {
            if field.multi {
                let mut items = Vec::new();
                for &i in &field.selected {
                    items.push(Val::num(i as f64));
                }
                ctx.array(&items)
            } else {
                Val::num(field.selected.first().copied().unwrap_or(0) as f64)
            }
        }
        12 => {
            let mut items = Vec::new();
            for (export, _) in &field.options {
                items.push(ctx.string(export));
            }
            ctx.array(&items)
        }
        13 => Val::num(field.max_len.unwrap_or(0) as f64),
        14 => Val::bool(field.multiline),
        15 => Val::bool(field.password),
        16 => Val::bool(field.comb),
        17 => Val::bool(field.editable),
        18 => ctx.string(&field.name),
        19 => ctx.string(kind_name(&field.kind)),
        20 => Val::num(field.page.map(|p| p as f64).unwrap_or(-1.0)),
        21 => {
            let r = field.rect;
            ctx.array(&[
                Val::num(r[0]),
                Val::num(r[1]),
                Val::num(r[2]),
                Val::num(r[3]),
            ])
        }
        22 => ctx.string("solid"),
        23 => Val::num(1.0),
        24 => Val::num(f64::from(field.display)),
        25 => match &field.label {
            Some(label) => ctx.string(label),
            None => Val::undefined(),
        },
        26 => Val::bool(field.display == 1),
        27 => Val::bool(false),
        28 => Val::bool(field.multi),
        29 => Val::num(field.calc_order.map(|i| i as f64).unwrap_or(-1.0)),
        30 => Val::bool(false),
        31 => match &field.caption {
            Some(caption) => ctx.string(caption),
            None => Val::undefined(),
        },
        32 => {
            let mut items = Vec::new();
            for (export, shown) in &field.options {
                let export = ctx.string(export);
                let shown = ctx.string(shown);
                items.push(ctx.array(&[export, shown]));
            }
            ctx.array(&items)
        }
        33 => Val::undefined(),
        34 => match &field.font {
            Some(font) => ctx.string(font),
            None => ctx.string(""),
        },
        _ => Val::undefined(),
    })
}
fn kind_name(kind: &Kind) -> &'static str {
    match kind {
        Kind::Text { .. } => "text",
        Kind::Check => "checkbox",
        Kind::Radio => "radiobutton",
        Kind::Combo { .. } => "combobox",
        Kind::List { .. } => "listbox",
        Kind::PushButton => "pushbutton",
        Kind::Signature => "signature",
        Kind::Unknown => "unknown",
    }
}

fn set_field<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::bool(false));
    };
    if state.borrow().readonly {
        return Err(denied(
            ctx,
            "this document is certified read-only; its fields cannot change.",
        ));
    }
    let code = number(args.get(1)) as u32;
    let value = args.get(2);
    let kind = {
        let st = state.borrow();
        match st.shadow.fields.get(index) {
            Some(field) => field.kind.clone(),
            None => return Ok(Val::bool(false)),
        }
    };
    match code {
        0 => {
            let converted = value_for(ctx, &kind, value);
            let mut st = state.borrow_mut();
            let field = &mut st.shadow.fields[index];
            field.value = converted;
            field.formatted = None;
            st.shadow.touched[index] = true;
            st.shadow.value_touched = true;
        }
        1 => {
            let text = loose_text(ctx, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].formatted = if text.is_empty() { None } else { Some(text) };
            st.shadow.touched[index] = true;
        }
        2 => {
            let converted = value_for(ctx, &kind, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].default = Some(converted);
            st.shadow.touched[index] = true;
        }
        3 => {
            let display = number(value).clamp(0.0, 3.0) as u8;
            let mut st = state.borrow_mut();
            st.shadow.fields[index].display = display;
            st.shadow.touched[index] = true;
        }
        4 => {
            let readonly = value.as_bool().unwrap_or(false);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].readonly = readonly;
            st.shadow.touched[index] = true;
        }
        5 => {
            let required = value.as_bool().unwrap_or(false);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].required = required;
            st.shadow.touched[index] = true;
        }
        6 => {
            let color = parse_color(ctx, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].text_color = color;
            st.shadow.touched[index] = true;
        }
        7 => {
            let color = parse_color(ctx, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].fill_color = color;
            st.shadow.touched[index] = true;
        }
        8 => {
            let color = parse_color(ctx, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].stroke_color = color;
            st.shadow.touched[index] = true;
        }
        9 => {
            let size = number(value).max(0.0);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].text_size = size;
            st.shadow.touched[index] = true;
        }
        11 => {
            let mut selected = Vec::new();
            if ctx.is_array(value) {
                let mut i = 0u32;
                loop {
                    match ctx.get_index(value, i) {
                        Ok(item) if !item.is_undefined() => {
                            selected.push(number(item).max(0.0) as usize)
                        }
                        _ => break,
                    }
                    i += 1;
                }
            } else {
                selected.push(number(value).max(0.0) as usize);
            }
            let mut st = state.borrow_mut();
            let field = &mut st.shadow.fields[index];
            field.selected = selected;
            if matches!(field.value, Value::Choice(_)) {
                let options = field.options.clone();
                field.value = Value::Choice(
                    field
                        .selected
                        .iter()
                        .filter_map(|&i| options.get(i).map(|(e, _)| e.clone()))
                        .collect(),
                );
            }
            st.shadow.touched[index] = true;
        }
        26 => {
            let display = if value.as_bool().unwrap_or(false) {
                1
            } else {
                0
            };
            let mut st = state.borrow_mut();
            st.shadow.fields[index].display = display;
            st.shadow.touched[index] = true;
        }
        31 => {
            let caption = loose_text(ctx, value);
            let mut st = state.borrow_mut();
            st.shadow.fields[index].caption = Some(caption);
            st.shadow.touched[index] = true;
        }
        32 => {
            let mut options = Vec::new();
            if ctx.is_array(value) {
                let mut i = 0u32;
                while let Ok(item) = ctx.get_index(value, i) {
                    if item.is_undefined() {
                        break;
                    }
                    if ctx.is_array(item) {
                        let export = match ctx.get_index(item, 0) {
                            Ok(v) => loose_text(ctx, v),
                            Err(_) => String::new(),
                        };
                        let shown = match ctx.get_index(item, 1) {
                            Ok(v) => loose_text(ctx, v),
                            Err(_) => export.clone(),
                        };
                        options.push((export, shown));
                    } else {
                        let text = loose_text(ctx, item);
                        options.push((text.clone(), text));
                    }
                    i += 1;
                }
            }
            let mut st = state.borrow_mut();
            st.shadow.fields[index].options = options;
            st.shadow.touched[index] = true;
        }
        _ => return Ok(Val::bool(false)),
    }
    Ok(Val::bool(true))
}
fn field_id<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let name = args.get(0);
    let st = state.borrow();
    let key = _ctx.text(name).map(|s| s.into_owned()).unwrap_or_default();
    Ok(match st.shadow.find(&key) {
        Some(index) => Val::num(index as f64),
        None => Val::num(-1.0),
    })
}

fn name_of<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let index = number(args.get(0)).max(0.0) as usize;
    let st = state.borrow();
    Ok(match st.shadow.fields.get(index) {
        Some(field) => ctx.string(&field.name),
        None => Val::undefined(),
    })
}

fn num_fields<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::num(state.borrow().shadow.len() as f64))
}

fn nth_field<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let index = number(args.get(0)).max(0.0) as usize;
    let st = state.borrow();
    Ok(match st.shadow.fields.get(index) {
        Some(field) => ctx.string(&field.name),
        None => Val::null(),
    })
}

fn get_array<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::null());
    };
    let (names, has_children) = {
        let st = state.borrow();
        let has = !st.shadow.children[index].is_empty();
        let names = st
            .shadow
            .descendants(index)
            .into_iter()
            .filter_map(|i| st.shadow.fields.get(i).map(|f| f.name.clone()))
            .collect::<Vec<_>>();
        (names, has)
    };
    if !has_children {
        return Ok(Val::null());
    }
    let mut items = Vec::new();
    for name in &names {
        items.push(ctx.string(name));
    }
    Ok(ctx.array(&items))
}

fn check_box<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::bool(false));
    };
    if state.borrow().readonly {
        return Err(denied(
            ctx,
            "this document is certified read-only; its fields cannot change.",
        ));
    }
    let widget = number(args.get(1)).max(0.0) as usize;
    let checked = args.get(2).as_bool().unwrap_or(false);
    let on = {
        let st = state.borrow();
        st.shadow.fields[index].on_states.get(widget).cloned()
    };
    let value = Value::On(if checked { on } else { None });
    state.borrow_mut().shadow.set_value(index, value);
    Ok(Val::bool(true))
}

fn is_checked<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::bool(false));
    };
    let widget = number(args.get(1)).max(0.0) as usize;
    Ok(Val::bool(
        state.borrow().shadow.fields[index].is_checked(widget),
    ))
}

fn default_checked<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = field_index(state, number(args.get(0))) else {
        return Ok(Val::bool(false));
    };
    let widget = number(args.get(1)).max(0.0) as usize;
    Ok(Val::bool(
        state.borrow().shadow.fields[index].default_checked(widget),
    ))
}

fn doc_get<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let code = number(args.get(0)) as u32;
    let st = state.borrow();
    Ok(match code {
        0 => Val::num(st.pages as f64),
        1 => Val::num(st.page as f64),
        2 => Val::num(100.0),
        3 => Val::num(0.0),
        4 => Val::num(st.file_size as f64),
        5 => Val::num(st.page_size[0]),
        6 => Val::num(st.page_size[1]),
        // `this.dirty`: the person's unsaved changes, with the one their own event is making.
        7 => Val::bool(st.unsaved || (st.user && st.shadow.touched.iter().any(|t| *t))),
        _ => Val::undefined(),
    })
}

fn doc_set<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let code = number(args.get(0)) as u32;
    if code == 1 {
        let mut st = state.borrow_mut();
        let page = (number(args.get(1)).max(0.0) as usize).min(st.pages.saturating_sub(1));
        st.page = page;
        st.effects.push(ActionEffect::GoTo { page, top: None });
    }
    Ok(Val::bool(true))
}

fn info_get<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let key = loose_text(ctx, args.get(0));
    let st = state.borrow();
    let value = st.info.get(key.as_str()).cloned().unwrap_or_default();
    Ok(ctx.string(&value))
}

fn ask(state: &Rc<RefCell<HostState>>, prompt: HostPrompt) -> PromptAnswer {
    let mut st = state.borrow_mut();
    let id = st.asked;
    st.asked += 1;
    if let Some(answer) = st.answers.get(&id).cloned() {
        return answer;
    }
    st.pending.push((id, prompt));
    st.paused = true;
    PromptAnswer::Cancel
}

fn alert<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let title = loose_text(ctx, args.get(0));
    let message = loose_text(ctx, args.get(1));
    let icon = number(args.get(2)) as i64;
    let buttons = (number(args.get(3)) as i64).clamp(0, 3) as u8;
    let kind = match icon {
        1 => AlertKind::Warning,
        2 => AlertKind::Info,
        3 => AlertKind::Status,
        _ => AlertKind::Error,
    };
    let answer = ask(
        state,
        HostPrompt::Alert {
            title: if title.is_empty() { None } else { Some(title) },
            message,
            kind,
            buttons,
        },
    );
    Ok(Val::num(match answer {
        PromptAnswer::Ok => 1.0,
        PromptAnswer::Cancel => 2.0,
        PromptAnswer::Text(_) => 3.0,
    }))
}

fn response<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let question = loose_text(ctx, args.get(0));
    let title = loose_text(ctx, args.get(1));
    let default = loose_text(ctx, args.get(2));
    let password = args.get(3).as_bool().unwrap_or(false);
    let answer = ask(
        state,
        HostPrompt::Response {
            title: if title.is_empty() { None } else { Some(title) },
            question,
            default,
            password,
        },
    );
    Ok(match answer {
        PromptAnswer::Text(text) => ctx.string(&text),
        _ => Val::null(),
    })
}

fn beep<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    state.borrow_mut().effects.push(ActionEffect::Beep);
    Ok(Val::undefined())
}

fn launch<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let uri = loose_text(ctx, args.get(0));
    // Every request goes to the host, whatever its scheme: the host's allowlist refuses what it
    // won't open, and says so, rather than the request vanishing here.
    if !uri.is_empty() {
        state
            .borrow_mut()
            .effects
            .push(ActionEffect::OpenUri { uri });
    }
    Ok(Val::undefined())
}

fn menu<'a>(
    ctx: &mut HostCtx<'a>,
    _state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let name = loose_text(ctx, args.get(0));
    let allowed = [
        "SaveAs",
        "FirstPage",
        "LastPage",
        "NextPage",
        "PrevPage",
        "ZoomViewIn",
        "ZoomViewOut",
        "FitPage",
        "Print",
        "Close",
    ];
    Ok(Val::bool(allowed.contains(&name.as_str())))
}

fn focus<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let field = loose_text(ctx, args.get(0));
    state
        .borrow_mut()
        .effects
        .push(ActionEffect::SetFocus { field });
    Ok(Val::undefined())
}

fn now<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::num(state.borrow().now as f64))
}

fn random<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let mut st = state.borrow_mut();
    st.random_counter = st.random_counter.wrapping_add(1);
    // splitmix64: a fixed sequence from the event's seed, so a replay asks the same questions.
    let mut z = st
        .seed
        .wrapping_add(st.random_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    Ok(Val::num((z >> 11) as f64 / (1u64 << 53) as f64))
}

fn publish_event<'a>(
    ctx: &mut HostCtx<'a>,
    _state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let event = args.get(0);
    let _ = ctx.set_global("event", event);
    Ok(Val::undefined())
}

/// A document script threw: its `catch` in the bundle reports it here, by the script's index, and
/// the next script runs.
fn script_error<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let index = number(args.get(0));
    let message = ctx.format_val(args.get(1));
    let mut st = state.borrow_mut();
    let label = (index >= 0.0).then(|| st.script_labels.get(index as usize).cloned()).flatten().unwrap_or_else(|| "document script".to_string());
    st.diagnostics.push(format!("{label}: {message}"));
    Ok(Val::undefined())
}

/// `__pdf_eval(source, scope, this)`, what `eval` calls (dom.js): `source` prepared by
/// `compat::prepare_eval` against the names `scope` reaches, compiled into this document's VM, and
/// called with `this`, `scope` and the document. It runs as every script of the document runs: in
/// the same VM, inside the event that called it and under that event's limits (its steps, time, heap
/// and the engine's own stack depth), with the same bridges and nothing more.
///
/// The engine keeps every module it loads for the life of the VM, outside the heap its limit
/// measures. So each text compiles once (by its scope's names and its text), and the code a
/// document has evaluated counts against a budget of its own, as large as the heap: past it `eval`
/// throws a RangeError, as a script past its heap stops, rather than letting a timer that evaluates
/// a new text on every tick grow the process without end.
fn eval<'a>(ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    let (source, scope, this) = (args.get(0), args.get(1), args.get(2));
    let strict = args.get(3).as_bool() == Some(true);
    let Some(text) = ctx.text(source).map(|text| text.into_owned()) else {
        return Ok(source);
    };
    let mut names = std::collections::BTreeSet::new();
    if !scope.is_undefined() && !scope.is_null() {
        for key in ctx.keys(scope) {
            if let Some(name) = ctx.text(key) {
                names.insert(name.into_owned());
            }
        }
    }
    // Each name with its length first, so no two scopes and texts make the same key.
    let mut key = String::new();
    for name in &names {
        key.push_str(&format!("{}:{name}", name.len()));
    }
    key.push(if strict { '\u{1}' } else { '\0' });
    key.push_str(&text);
    let cached = state.borrow().eval_cache.get(&key).copied();
    let function = match cached.and_then(|root| ctx.get_root(root)) {
        Some(function) => function,
        None => {
            if text.len() > crate::limits::MAX_SOURCE_BYTES {
                return Err(thrown(ctx, "RangeError", &format!("Program is larger than {} bytes.", crate::limits::MAX_SOURCE_BYTES)));
            }
            let globals = eval_globals(ctx, state);
            let code = crate::compat::prepare_eval(&text, &names, strict, &globals).map_err(|message| thrown(ctx, "SyntaxError", &message))?;
            let cost = code.len() + key.len();
            if state.borrow().eval_bytes.saturating_add(cost) > crate::limits::MAX_HEAP_BYTES as usize {
                return Err(thrown(ctx, "RangeError", "Out of memory: the document's scripts evaluated more code than its memory limit."));
            }
            let function = ctx.eval_module(&code, "eval")?;
            if let Some(root) = ctx.root(function) {
                let mut st = state.borrow_mut();
                st.eval_cache.insert(key, root);
                st.eval_bytes += cost;
            }
            function
        }
    };
    let Some(doc) = doc_value(ctx, state) else {
        return Err(ctx.error("the document object is not available"));
    };
    ctx.call(function, this, &[scope, doc])
}

/// The names this VM has as globals, of those a script may take for one: evaluated code leaves
/// them as they are, and reads any other free name from the document. Asked once per session.
fn eval_globals(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>) -> Rc<std::collections::BTreeSet<String>> {
    if let Some(globals) = state.borrow().eval_globals.clone() {
        return globals;
    }
    let mut globals = std::collections::BTreeSet::new();
    for name in crate::compat::global_candidates() {
        if let Ok(value) = ctx.get_global(name)
            && (!value.is_undefined() || name == "undefined")
        {
            globals.insert(name.to_string());
        }
    }
    let globals = Rc::new(globals);
    state.borrow_mut().eval_globals = Some(Rc::clone(&globals));
    globals
}

/// An error of the engine's own `kind` (`SyntaxError`, `RangeError`), as a script would throw it.
fn thrown<'a>(ctx: &mut HostCtx<'a>, kind: &str, message: &str) -> Val<'a> {
    let text = ctx.string(message);
    match ctx.get_global(kind) {
        Ok(constructor) => ctx.call(constructor, Val::undefined(), &[text]).unwrap_or_else(|error| error),
        Err(_) => ctx.error(message),
    }
}

fn print_doc<'a>(
    _ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    state.borrow_mut().effects.push(ActionEffect::Print);
    Ok(Val::undefined())
}

fn submit<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let url = loose_text(ctx, args.get(0));
    let mut fields = Vec::new();
    let list = args.get(1);
    if ctx.is_array(list) {
        let mut i = 0u32;
        loop {
            match ctx.get_index(list, i) {
                Ok(item) if !item.is_undefined() => fields.push(loose_text(ctx, item)),
                _ => break,
            }
            i += 1;
        }
    }
    let flags = number(args.get(2)) as u32;
    if !url.is_empty() {
        state
            .borrow_mut()
            .effects
            .push(ActionEffect::SubmitForm { url, fields, flags });
    }
    Ok(Val::undefined())
}

fn ocg_at(state: &Rc<RefCell<HostState>>, value: Val<'_>) -> Option<usize> {
    let index = number(value).max(0.0) as usize;
    let st = state.borrow();
    (index < st.ocgs.len()).then_some(index)
}

fn ocg_count<'a>(_ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, _args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::num(state.borrow().ocgs.len() as f64))
}

fn ocg_name<'a>(ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    Ok(match ocg_at(state, args.get(0)) {
        Some(index) => ctx.string(&state.borrow().ocgs[index].name),
        None => Val::undefined(),
    })
}

fn ocg_state<'a>(_ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::bool(ocg_at(state, args.get(0)).is_some_and(|i| state.borrow().ocgs[i].state)))
}

fn ocg_init_state<'a>(_ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::bool(ocg_at(state, args.get(0)).is_some_and(|i| state.borrow().ocgs[i].init_state)))
}

fn ocg_locked<'a>(_ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    Ok(Val::bool(ocg_at(state, args.get(0)).is_some_and(|i| state.borrow().ocgs[i].locked)))
}

/// `ocg.state = v`: the layer turns on or off, as a `SetOCGState` effect the host applies. The
/// target is the group's id (a `Document::apply_ocg_state_changes` resolves it), else its name.
fn ocg_set_state<'a>(_ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, args: Args<'a>) -> Result<Val<'a>, Val<'a>> {
    let Some(index) = ocg_at(state, args.get(0)) else { return Ok(Val::bool(false)) };
    let on = args.get(1).as_bool().unwrap_or(false);
    let (id, name) = {
        let st = state.borrow();
        (st.ocgs[index].id.clone(), st.ocgs[index].name.clone())
    };
    let target = if id.is_empty() { name } else { id };
    let change = if on { OcgStateChange::On(vec![target]) } else { OcgStateChange::Off(vec![target]) };
    let mut st = state.borrow_mut();
    st.ocgs[index].state = on;
    st.effects.push(ActionEffect::SetOcgState { changes: vec![change], preserve_rb: true });
    Ok(Val::bool(true))
}
fn goto<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let name = loose_text(ctx, args.get(0));
    if !name.is_empty() {
        state.borrow_mut().goto_name = Some(name);
    }
    Ok(Val::undefined())
}

fn reset<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    let list = args.get(0);
    let mut only: Option<Vec<String>> = None;
    if ctx.is_array(list) {
        let mut names = Vec::new();
        let mut i = 0u32;
        loop {
            match ctx.get_index(list, i) {
                Ok(item) if !item.is_undefined() => names.push(loose_text(ctx, item)),
                _ => break,
            }
            i += 1;
        }
        only = Some(names);
    }
    reset_fields(ctx, state, only)?;
    Ok(Val::undefined())
}

/// Put fields back at their defaults, then recompute (a reset is one calculation).
pub(crate) fn reset_document(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>) {
    let _ = reset_fields(ctx, state, None);
    calculate(ctx, state);
}

pub(crate) fn reset_fields<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    only: Option<Vec<String>>,
) -> Result<(), Val<'a>> {
    if state.borrow().readonly {
        return Err(denied(
            ctx,
            "this document is certified read-only; its fields cannot change.",
        ));
    }
    let mut st = state.borrow_mut();
    let targets: Vec<usize> = match &only {
        Some(names) => names.iter().filter_map(|n| st.shadow.find(n)).collect(),
        None => (0..st.shadow.len()).collect(),
    };
    for index in targets {
        let (default, is_text) = {
            let field = &st.shadow.fields[index];
            (
                field.default.clone(),
                matches!(field.kind, Kind::Text { .. }),
            )
        };
        if let Some(default) = default {
            st.shadow.set_value(index, default);
        } else if is_text {
            st.shadow.set_value(index, Value::Text(String::new()));
        }
    }
    Ok(())
}
fn calculate_now<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
    _args: Args<'a>,
) -> Result<Val<'a>, Val<'a>> {
    calculate(ctx, state);
    Ok(Val::undefined())
}

// ---------- the pipeline ----------

/// The document object.
pub(crate) fn doc_value<'a>(
    ctx: &mut HostCtx<'a>,
    state: &Rc<RefCell<HostState>>,
) -> Option<Val<'a>> {
    let root = state.borrow().doc_root?;
    ctx.get_root(root)
}

/// The handler for one owner/trigger, as a JS function.
fn handler<'a>(ctx: &mut HostCtx<'a>, state: &Rc<RefCell<HostState>>, key: Key) -> Option<Val<'a>> {
    let (root, index) = {
        let st = state.borrow();
        (st.handlers_root?, *st.by_key.get(&key)?)
    };
    let array = ctx.get_root(root)?;
    ctx.get_index(array, index as u32).ok().filter(|f| ctx.type_of(*f) == "function")
}

fn make_event<'a>(
    ctx: &mut HostCtx<'a>,
    _state: &Rc<RefCell<HostState>>,
    spec: &Spec,
) -> Result<Val<'a>, String> {
    let marker = ctx
        .get_global("__mkEvent")
        .map_err(|_| "the prelude's event factory is missing".to_string())?;
    let object = ctx.object();
    let (target_name, kind) = match &spec.target {
        Target::Doc => (String::new(), "Doc"),
        Target::Page => (String::new(), "Page"),
        Target::Field(name) => (name.clone(), "Field"),
    };
    let assignments: Vec<(&str, Val<'a>)> = vec![
        ("name", ctx.string(spec.name)),
        ("targetName", ctx.string(&target_name)),
        ("type", ctx.string(kind)),
        ("value", ctx.string(&spec.value)),
        ("change", ctx.string(&spec.change)),
        (
            "changeEx",
            match &spec.change_ex {
                Some(c) => ctx.string(c),
                None => Val::null(),
            },
        ),
        ("selStart", Val::num(spec.sel_start as f64)),
        ("selEnd", Val::num(spec.sel_end as f64)),
        ("willCommit", Val::bool(spec.will_commit)),
        ("commitKey", Val::num(spec.commit_key as f64)),
        ("keyDown", Val::bool(spec.key_down)),
        ("fieldFull", Val::bool(spec.field_full)),
        ("rc", Val::bool(spec.rc)),
    ];
    for (name, value) in assignments {
        ctx.set(object, name, value)
            .map_err(|_| format!("the event's {name} could not be set"))?;
    }
    ctx.call(marker, Val::undefined(), &[object])
        .map_err(|_| "the prelude could not build the event".to_string())
}

/// Run one handler for `key`. `None` when the document has no script for it.
pub(crate) fn run(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
    key: Key,
    spec: &Spec,
) -> Option<Ran> {
    let function = handler(ctx, state, key)?;
    let event = match make_event(ctx, state, spec) {
        Ok(event) => event,
        Err(message) => {
            state.borrow_mut().diagnostics.push(message);
            return Some(Ran {
                rc: false,
                value: spec.value.clone(),
            });
        }
    };
    let Some(doc) = doc_value(ctx, state) else {
        return Some(Ran {
            rc: false,
            value: spec.value.clone(),
        });
    };
    // A limit's error is no value: the session reports the limit itself.
    if let Err(thrown) = ctx.call(function, doc, &[event])
        && !ctx.is_fatal()
    {
        let message = ctx.format_val(thrown);
        state.borrow_mut().diagnostics.push(message);
    }
    let rc = ctx
        .get(event, "rc")
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let value = ctx
        .get(event, "value")
        .ok()
        .map(|v| text_of(ctx, v))
        .unwrap_or_else(|| spec.value.clone());
    Some(Ran { rc, value })
}

/// Run a link's or widget's JavaScript source with the document as `this` and a Mouse Up event of
/// type Link, as a viewer reports it. The source is prepared like a document's own script.
pub(crate) fn run_source(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>, source: &str) -> Result<(), String> {
    let tag = crate::compat::tag_for([source]);
    let prepared = crate::compat::prepare(source, crate::compat::Place::Handler(&Default::default()), &tag).source;
    let event = make_event(ctx, state, &Spec::new("Mouse Up", Target::Doc))?;
    let kind = ctx.string("Link");
    ctx.set(event, "type", kind).map_err(|_| "the event's type could not be set".to_string())?;
    let Some(doc) = doc_value(ctx, state) else {
        return Err("the document object is not available".into());
    };
    // The module returns its handler (this engine's modules return a value rather than export
    // one); the handler is called with the event just made, as a document's own handler is, so
    // `event.type` and `event.name` reach it whatever global `event` holds.
    let code = format!("const {tag}d = doc, {tag}v = __evalAt;\nfunction __link(event) {{\n{prepared}\n}}\nreturn __link;");
    let function = ctx.eval_module(&code, "link-script").map_err(|thrown| ctx.format_val(thrown))?;
    ctx.call(function, doc, &[event]).map_err(|thrown| ctx.format_val(thrown))?;
    Ok(())
}
pub(crate) fn field_key(id: u32, trigger: Trigger) -> Key {
    (4, id, trigger.key())
}

pub(crate) fn annotation_key(id: u32, trigger: Trigger) -> Key {
    (3, id, trigger.key())
}

pub(crate) fn page_key(page: usize, trigger: Trigger) -> Key {
    (2, page as u32, trigger.key())
}

pub(crate) fn catalog_key(trigger: Trigger) -> Key {
    (0, 0, trigger.key())
}

/// Recompute the `/CO` cascade until it settles, then format every field it touched.
pub(crate) fn calculate(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>) -> bool {
    {
        let st = state.borrow();
        if st.calc_running {
            return true;
        }
    }
    if !doc_calculate(ctx, state) {
        return true;
    }
    state.borrow_mut().calc_running = true;
    let order = { state.borrow().shadow.order.clone() };
    let mut converged = false;
    for _pass in 0..MAX_CALC_PASSES {
        if state.borrow().paused {
            break;
        }
        if !doc_calculate(ctx, state) {
            converged = true;
            break;
        }
        let mut changed = false;
        let asked_before = state.borrow().asked;
        for &index in &order {
            let (id, field_name, value, has) = {
                let st = state.borrow();
                let Some(field) = st.shadow.fields.get(index) else {
                    continue;
                };
                (
                    field.field.num,
                    field.name.clone(),
                    field.text(),
                    st.by_key
                        .contains_key(&field_key(field.field.num, Trigger::Calculate)),
                )
            };
            if !has {
                continue;
            }
            let spec = Spec::new("Calculate", Target::Field(field_name)).value(value);
            if let Some(ran) = run(ctx, state, field_key(id, Trigger::Calculate), &spec)
                && ran.rc
            {
                // Security invariant: on a certified read-only (/DocMDP /P = 1) document no path
                // may write a field value — the /CO cascade's own event.value results included.
                // A handler that merely assigns `event.value` never reaches set_field's gate, so
                // its result is refused here, before the shadow is touched.
                if state.borrow().readonly {
                    state
                        .borrow_mut()
                        .diagnostics
                        .push("NotAllowedError: this document is certified read-only; its fields cannot change.".to_string());
                } else {
                    let kind = {
                        let st = state.borrow();
                        st.shadow.fields.get(index).map(|f| f.kind.clone())
                    };
                    if let Some(kind) = kind {
                        let written = ctx.string(&ran.value);
                        let converted = value_for(ctx, &kind, written);
                        if state.borrow_mut().shadow.set_value(index, converted) {
                            changed = true;
                        }
                    }
                }
            }
            if ctx.is_fatal() {
                state.borrow_mut().calc_running = false;
                return false;
            }
            if state.borrow().paused {
                break;
            }
        }
        // A calculation that showed a dialog has had its side effect once; repeating the pass
        // would ask the same question again, so it is treated as settled.
        if state.borrow().paused || state.borrow().asked > asked_before {
            converged = true;
            break;
        }
        if !changed {
            converged = true;
            break;
        }
    }
    let paused = {
        let mut st = state.borrow_mut();
        st.calc_running = false;
        st.converged = converged;
        st.paused
    };
    if !paused {
        format_touched(ctx, state);
    }
    converged
}

fn doc_calculate(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>) -> bool {
    let Some(doc) = doc_value(ctx, state) else {
        return false;
    };
    ctx.get(doc, "calculate")
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

/// Run `/F` for every field a calculation wrote, so `/AP` shows the formatted text while `/V`
/// keeps the raw value.
pub(crate) fn format_touched(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>) {
    let indexes: Vec<usize> = {
        let st = state.borrow();
        (0..st.shadow.len())
            .filter(|&i| st.shadow.touched[i])
            .collect()
    };
    format_fields(ctx, state, &indexes);
}

pub(crate) fn format_fields(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
    indexes: &[usize],
) {
    for &index in indexes {
        let (id, name, value, has) = {
            let st = state.borrow();
            let Some(field) = st.shadow.fields.get(index) else {
                continue;
            };
            let has = st
                .by_key
                .contains_key(&field_key(field.field.num, Trigger::Format));
            (field.field.num, field.name.clone(), field.text(), has)
        };
        if !has {
            continue;
        }
        let spec = Spec::new("Format", Target::Field(name)).value(value);
        if let Some(ran) = run(ctx, state, field_key(id, Trigger::Format), &spec) {
            let text = ran.value;
            state.borrow_mut().shadow.set_formatted(
                index,
                if text.is_empty() { None } else { Some(text) },
                true,
            );
        }
        if ctx.is_fatal() {
            return;
        }
    }
}

/// Run a page's `/AA /O` and every widget's `/AA /PO` on it.
pub(crate) fn page_open(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>, page: usize) {
    let _ = run(
        ctx,
        state,
        page_key(page, Trigger::PageOpen),
        &Spec::new("Open", Target::Page),
    );
    widget_page_event(ctx, state, page, Trigger::PageOpenAnnot, "Open");
}

/// Run every widget's `/AA /PC`, then the page's `/AA /C`.
pub(crate) fn page_close(ctx: &mut HostCtx<'_>, state: &Rc<RefCell<HostState>>, page: usize) {
    widget_page_event(ctx, state, page, Trigger::PageCloseAnnot, "Close");
    let _ = run(
        ctx,
        state,
        page_key(page, Trigger::PageClose),
        &Spec::new("Close", Target::Page),
    );
}

fn widget_page_event(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
    page: usize,
    trigger: Trigger,
    name: &'static str,
) {
    let mut widgets: Vec<(u32, String)> = Vec::new();
    {
        let st = state.borrow();
        for field in &st.shadow.fields {
            if field.page != Some(page) {
                continue;
            }
            for widget in &field.widgets {
                widgets.push((widget.num, field.name.clone()));
            }
        }
    }
    for (widget, field_name) in widgets {
        let _ = run(
            ctx,
            state,
            annotation_key(widget, trigger),
            &Spec::new(name, Target::Field(field_name)),
        );
        if ctx.is_fatal() {
            return;
        }
    }
}

/// Run the document module's names scripts at open, and keep its handler closures. When that
/// fails as a whole (the bundle itself, not one script: each of those is caught on its own), the
/// document gets no handlers rather than none yet: its fields still take values, and the failure
/// is reported once instead of retried, and failing again, on every event.
pub(crate) fn start_document(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
) -> Result<(), String> {
    let started = run_document_scripts(ctx, state);
    if started.is_err() && state.borrow().handlers_root.is_none() {
        let none = ctx.object();
        if let Some(root) = ctx.root(none) {
            state.borrow_mut().handlers_root = Some(root);
        }
    }
    started
}

fn run_document_scripts(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
) -> Result<(), String> {
    let function = {
        let root = state
            .borrow()
            .bundle_root
            .ok_or("the document module is not loaded")?;
        ctx.get_root(root).ok_or("the document module is gone")?
    };
    let spec = Spec::new("Open", Target::Doc);
    let event = make_event(ctx, state, &spec)?;
    let Some(doc) = doc_value(ctx, state) else {
        return Err("the document object is not available".into());
    };
    let handlers = match ctx.call(function, doc, &[event]) {
        Ok(handlers) => handlers,
        // A limit ends the session, which reports it.
        Err(_) if ctx.is_fatal() => return Ok(()),
        Err(thrown) => return Err(ctx.format_val(thrown)),
    };
    let root = ctx
        .root(handlers)
        .ok_or("the document's handlers could not be pinned")?;
    state.borrow_mut().handlers_root = Some(root);
    Ok(())
}

/// A field's widget-level trigger (`Focus`, `Blur`, `Mouse *`), falling back to the field's own.
pub(crate) fn widget_event(
    ctx: &mut HostCtx<'_>,
    state: &Rc<RefCell<HostState>>,
    index: usize,
    trigger: Trigger,
    name: &'static str,
) {
    let (widget, field_name, id, value) = {
        let st = state.borrow();
        let Some(field) = st.shadow.fields.get(index) else {
            return;
        };
        (
            field.widgets.first().copied(),
            field.name.clone(),
            field.field.num,
            field.text(),
        )
    };
    let key = match widget {
        Some(widget) => annotation_key(widget.num, trigger),
        None => field_key(id, trigger),
    };
    let _ = run(
        ctx,
        state,
        key,
        &Spec::new(name, Target::Field(field_name)).value(value),
    );
    // Any widget script (focus, blur, hover or click) that wrote a field's value triggers the
    // `/CO` cascade (subject to `this.calculate` and `calc_running`). Visual-only changes such
    // as hover `fillColor` still format and commit without recalculating the form.
    let (touched, value_touched) = {
        let st = state.borrow();
        (st.shadow.touched.iter().any(|t| *t), st.shadow.value_touched)
    };
    if value_touched {
        calculate(ctx, state);
    }
    if touched {
        format_touched(ctx, state);
    }
}
