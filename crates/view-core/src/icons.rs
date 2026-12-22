use rune::Icon;

pub static HIGHLIGHT: Icon = Icon { name: "markup-highlight", view: 16.0, body: r#"<path d="M9.5 2.5L13.5 6.5L8 12H4V8L9.5 2.5Z" stroke="currentColor" stroke-linejoin="round"/><path d="M2.5 14H13.5" stroke="currentColor" stroke-linecap="round"/>"# };
pub static UNDERLINE: Icon = Icon { name: "markup-underline", view: 16.0, body: r#"<path d="M4.5 2.5V7.5C4.5 9.43 6.07 11 8 11C9.93 11 11.5 9.43 11.5 7.5V2.5M3 13.5H13" stroke="currentColor" stroke-linecap="round"/>"# };
pub static STRIKE: Icon = Icon { name: "markup-strike", view: 16.0, body: r#"<path d="M11 4.5C10.5 3.3 9.4 2.5 8 2.5C6.3 2.5 5 3.6 5 5C5 6.4 6.2 7.2 8 7.6M5 11.5C5.5 12.7 6.6 13.5 8 13.5C9.7 13.5 11 12.4 11 11C11 10.2 10.6 9.6 10 9.2M2.5 8.5H13.5" stroke="currentColor" stroke-linecap="round"/>"# };
pub static INK: Icon = Icon { name: "markup-ink", view: 16.0, body: r#"<path d="M2.5 11.5C4 8 5.5 6 7 8C8.5 10 9.5 11 11 8C12 6 13 4.5 13.5 4.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"# };
pub static REDACT: Icon = Icon { name: "markup-redact", view: 16.0, body: r#"<rect x="2.5" y="4.5" width="11" height="7" rx="0.5" fill="currentColor"/><path d="M2.5 2.5H13.5M2.5 13.5H9.5" stroke="currentColor" stroke-linecap="round"/>"# };
pub static UNDO: Icon = Icon { name: "markup-undo", view: 16.0, body: r#"<path d="M5.5 3.5L2.5 6.5L5.5 9.5M2.5 6.5H10C11.93 6.5 13.5 8.07 13.5 10C13.5 11.93 11.93 13.5 10 13.5H8" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"# };
pub static REDO: Icon = Icon {
    name: "markup-redo",
    view: 16.0,
    body: r#"<path d="M10.5 3.5L13.5 6.5L10.5 9.5M13.5 6.5H6C4.07 6.5 2.5 8.07 2.5 10C2.5 11.93 4.07 13.5 6 13.5H8" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
pub static SIGN: Icon = Icon { name: "markup-sign", view: 16.0, body: r#"<path d="M2.5 10C3.5 6.5 5 4 6 5C7 6 4.8 10.5 6.2 10.5C7.5 10.5 8 7.5 9 8C10 8.5 9.6 10 10.6 10C11.5 10 12.3 8.8 13.5 8.8" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.5 13H13.5" stroke="currentColor" stroke-linecap="round"/>"# };
