//! Inverse search's editor launch, with no shell anywhere: the program runs directly with an
//! argument list, the source file is one whole argument of its own (or `--flag=` and it) and is
//! also handed over in `READER_SYNCTEX_FILE` (`_LINE`, `_COLUMN`), so a command an editor runs
//! (VimTeX's) reads it as a value, never as code. Shells, scripts and batch files are refused as
//! editors.
//!
//! The file comes from the `.synctex` file's `Input:` lines, which travel with the PDF: it must
//! name an existing regular file on this computer, without control or bidi characters, URL
//! schemes, UNC or device paths, alternate data streams, reserved device names or remote names
//! (`/ssh:host:…`), and it is handed over canonical (absolute, links resolved), so it can't read as
//! an option. One outside the PDF's folder is asked about first.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The editors offered by name, by their `synctex.editor` value, and what the menu calls them.
pub const PRESETS: &[(&str, &str)] = &[("vscode", "Visual Studio Code"), ("cursor", "Cursor"), ("zed", "Zed"), ("sublime", "Sublime Text"), ("emacs", "Emacs"), ("vimtex", "Neovim (VimTeX)")];
/// `synctex.editor` for a program and arguments of the person's own.
pub const CUSTOM: &str = "custom";

const FORBIDDEN_PROGRAMS: &[&str] = &["sh", "bash", "zsh", "fish", "dash", "ash", "ksh", "csh", "tcsh", "cmd", "powershell", "pwsh", "env", "osascript", "wscript", "cscript", "mshta", "rundll32"];
const FORBIDDEN_EXTENSIONS: &[&str] = &["cmd", "bat", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "sh"];
/// Options whose value is code to run: `%file` may never be their value.
const FORBIDDEN_VALUE_FLAGS: &[&str] = &["c", "e", "cmd", "eval", "command", "remote-send", "remote-expr"];

fn env_name(what: &str) -> String {
    crate::brand::env_var(&format!("SYNCTEX_{what}"))
}

fn is_bidi(c: char) -> bool {
    matches!(c as u32, 0x061C | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060 | 0x2066..=0x2069 | 0xFEFF)
}

fn unsafe_chars(s: &str) -> bool {
    s.chars().any(|c| c.is_control() || is_bidi(c))
}

fn reserved_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component).trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes().get(3).is_some_and(|b| b.is_ascii_digit() && *b != b'0'))
}

/// Where an `Input:` file is, once it checks out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// In the PDF's folder or one below it: opens on a click.
    Inside(PathBuf),
    /// Elsewhere on this computer: asked about first.
    Outside(PathBuf),
}

impl Source {
    pub fn path(&self) -> &Path {
        match self {
            Source::Inside(p) | Source::Outside(p) => p,
        }
    }
}

/// Check an `Input:` name (`raw`, as TeX wrote it; `resolved`, as reader-core resolved it) and
/// place it against `pdf`'s folder.
pub fn check_source(raw: &str, resolved: &Path, pdf: &Path) -> Result<Source, String> {
    if raw.is_empty() || unsafe_chars(raw) {
        return Err("the source file's name has characters that can't be in a file name".into());
    }
    // TeX on Windows may write `\\?\C:\…`; any other `\\?\`, `\\.\` or `\\host\` is a device or
    // another computer, and asking for it is a network request.
    let norm = raw.strip_prefix(r"\\?\").filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(raw).replace('\\', "/");
    if norm.starts_with("//") {
        return Err("the source file is on another computer or a device".into());
    }
    let (drive, rest) = match norm.as_bytes() {
        [d, b':', b'/', ..] if d.is_ascii_alphabetic() => (true, &norm[3..]),
        _ => (false, norm.as_str()),
    };
    if !drive && norm.as_bytes().get(1) == Some(&b':') {
        return Err("the source file's name is relative to a drive".into());
    }
    // A colon past the drive: a URL scheme, an alternate data stream or a remote name (TRAMP's
    // `/ssh:host:/…`). On Windows a reserved device name (`aux.tex`) opens the device; elsewhere
    // it's a file like any other.
    if rest.contains(':') || (cfg!(windows) && rest.split('/').any(reserved_name)) {
        return Err("the source file's name isn't a plain file name".into());
    }
    let canon = std::fs::canonicalize(resolved).map(plain).map_err(|_| format!("{} isn't there", resolved.display()))?;
    if !std::fs::metadata(&canon).is_ok_and(|m| m.is_file()) {
        return Err(format!("{} isn't a file", canon.display()));
    }
    let shown = canon.to_string_lossy();
    if !canon.is_absolute() || unsafe_chars(&shown) || shown.starts_with(['-', '+']) {
        return Err("the source file's name has characters that can't be in a file name".into());
    }
    // The file itself, links followed, held to the same rules as its name: on this computer's
    // own disks, no colon past the drive, no device name on Windows.
    for c in canon.components() {
        match c {
            std::path::Component::Prefix(p) if !matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)) => {
                return Err("the source file is on another computer or a device".into());
            }
            std::path::Component::Normal(n) => {
                let n = n.to_string_lossy();
                if n.contains(':') || (cfg!(windows) && reserved_name(&n)) {
                    return Err("the source file's name isn't a plain file name".into());
                }
            }
            _ => {}
        }
    }
    let dir = pdf.parent().and_then(|d| std::fs::canonicalize(d).ok()).map(plain);
    Ok(if dir.is_some_and(|d| canon.starts_with(d)) { Source::Inside(canon) } else { Source::Outside(canon) })
}

/// A canonical path as editors take it: Windows hands back `\\?\C:\…`, which not all do, for
/// the same file as `C:\…`.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if cfg!(windows) && rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

fn check_program(program: &Path) -> Result<(), String> {
    let raw = program.to_string_lossy();
    if raw.trim().is_empty() || unsafe_chars(&raw) {
        return Err("the editor program's name isn't a program name".into());
    }
    if program.extension().and_then(OsStr::to_str).is_some_and(|ext| FORBIDDEN_EXTENSIONS.iter().any(|e| ext.eq_ignore_ascii_case(e))) {
        return Err("a script or batch file can't be the editor".into());
    }
    let name = program.file_name().and_then(OsStr::to_str).unwrap_or(&raw);
    let stem = name.len().checked_sub(4).filter(|&n| name.is_char_boundary(n) && name[n..].eq_ignore_ascii_case(".exe")).map_or(name, |n| &name[..n]);
    if FORBIDDEN_PROGRAMS.iter().any(|s| stem.eq_ignore_ascii_case(s)) {
        return Err("a shell can't be the editor".into());
    }
    Ok(())
}

fn with_suffix(file: &Path, suffix: &str) -> OsString {
    let mut out = OsString::from(file.as_os_str());
    out.push(suffix);
    out
}

/// Expand a custom argument list: `%line` and `%column` anywhere; `%file`, `%file:%line` or
/// `%file:%line:%column` only as a whole argument (after a `--` put in if the list has none) or
/// as the value of a `--flag=`, never inside other words, where it would be read as code.
pub fn build_template_args(template: &[String], file: &Path, line: u32, column: Option<u32>) -> Result<Vec<OsString>, String> {
    let (line_s, col_s) = (line.to_string(), column.unwrap_or(1).to_string());
    let located = |v: &str| match v {
        "%file" => Some(OsString::from(file.as_os_str())),
        "%file:%line" => Some(with_suffix(file, &format!(":{line_s}"))),
        "%file:%line:%column" => Some(with_suffix(file, &format!(":{line_s}:{col_s}"))),
        _ => None,
    };
    let mut out = Vec::with_capacity(template.len() + 1);
    let (mut dashes, mut saw_file) = (false, false);
    for tok in template {
        if unsafe_chars(tok) {
            return Err("an editor argument has control characters".into());
        }
        if tok == "--" {
            dashes = true;
            out.push(OsString::from("--"));
        } else if let Some(arg) = located(tok) {
            if !dashes {
                out.push(OsString::from("--"));
                dashes = true;
            }
            out.push(arg);
            saw_file = true;
        } else if tok.contains("%file") {
            let interpolated = || "%file must be an argument of its own (use $".to_string() + &env_name("FILE") + " in a command)";
            let (flag, val) = tok.split_once('=').ok_or_else(interpolated)?;
            let name = flag.strip_prefix("--").or_else(|| flag.strip_prefix('-')).unwrap_or("");
            let ok = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) && !FORBIDDEN_VALUE_FLAGS.iter().any(|f| name.eq_ignore_ascii_case(f));
            let arg = located(val).filter(|_| ok).ok_or_else(interpolated)?;
            let mut s = OsString::from(flag);
            s.push("=");
            s.push(arg);
            out.push(s);
            saw_file = true;
        } else {
            out.push(OsString::from(tok.replace("%line", &line_s).replace("%column", &col_s)));
        }
    }
    if !saw_file {
        return Err("the editor's arguments need %file".into());
    }
    Ok(out)
}

/// Split what's typed in Settings into arguments, quotes and backslashes as a shell reads them
/// (only to split: nothing is run through one).
pub fn split_args_input(input: &str) -> Vec<String> {
    let (mut args, mut cur, mut active, mut quote) = (Vec::new(), String::new(), false, None::<char>);
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => {
                quote = Some(ch);
                active = true;
            }
            (None | Some('"'), '\\') if chars.peek().is_some() => {
                let next = chars.next().unwrap_or('\\');
                if quote.is_none() || matches!(next, '"' | '\\') {
                    cur.push(next);
                } else {
                    cur.push('\\');
                    cur.push(next);
                }
                active = true;
            }
            (None, c) if c.is_whitespace() => {
                if active {
                    args.push(std::mem::take(&mut cur));
                    active = false;
                }
            }
            _ => {
                cur.push(ch);
                active = true;
            }
        }
    }
    if active {
        args.push(cur);
    }
    args
}

/// An argument list as Settings shows it, quoted where `split_args_input` needs it.
pub fn format_args_input(args: &[String]) -> String {
    args.iter()
        .map(|a| if a.is_empty() || a.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\')) { format!("\"{}\"", a.replace('\\', r"\\").replace('"', r#"\""#)) } else { a.clone() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The program and arguments that open `file` at `line` (and `column`) in `editor`: a preset's
/// id, or `CUSTOM` with `program` and `template`.
pub fn resolve_command(editor: &str, program: &str, template: &[String], file: &Path, line: u32, column: Option<u32>) -> Result<(PathBuf, Vec<OsString>), String> {
    let at = column.map_or_else(|| with_suffix(file, &format!(":{line}")), |c| with_suffix(file, &format!(":{line}:{c}")));
    let os = |s: &str| OsString::from(s);
    let (program, args) = match editor {
        "vscode" => (find_program("code", "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code", Some(("Microsoft VS Code", "Code.exe"))), vec![os("--goto"), os("--"), at]),
        "cursor" => (find_program("cursor", "/Applications/Cursor.app/Contents/Resources/app/bin/cursor", Some(("cursor", "Cursor.exe"))), vec![os("--goto"), os("--"), at]),
        "zed" => (find_program("zed", "/Applications/Zed.app/Contents/MacOS/cli", None), vec![os("--"), at]),
        // subl reads `--` as a file: the path is absolute, so it can't read as an option anyway.
        "sublime" => (find_program("subl", "/Applications/Sublime Text.app/Contents/SharedSupport/bin/subl", None), vec![at]),
        "emacs" => (find_program("emacsclient", "/Applications/Emacs.app/Contents/MacOS/bin/emacsclient", None), vec![os("--no-wait"), os(&column.map_or_else(|| format!("+{line}"), |c| format!("+{line}:{c}"))), os("--"), OsString::from(file.as_os_str())]),
        // VimTeX's own inverse search finds the Neovim the document is open in, then quits; the
        // file reaches it as an environment variable's value, never inside the command.
        "vimtex" => (
            find_program("nvim", "/opt/homebrew/bin/nvim", None),
            vec![os("--headless"), os("-c"), OsString::from(format!("call vimtex#view#inverse_search_cmd({line}, ${}, {})", env_name("FILE"), column.unwrap_or(0)))],
        ),
        CUSTOM if !program.trim().is_empty() => {
            let args = if template.is_empty() { vec![os(&format!("+{line}")), os("--"), OsString::from(file.as_os_str())] } else { build_template_args(template, file, line, column)? };
            (PathBuf::from(program.trim()), args)
        }
        _ => return Err("no TeX editor is chosen".into()),
    };
    check_program(&program)?;
    Ok((program, args))
}

fn find_program(name: &str, mac_fallback: &str, win_install: Option<(&str, &str)>) -> PathBuf {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            #[cfg(not(windows))]
            if dir.join(name).is_file() {
                return dir.join(name);
            }
            // Never the `.cmd` or `.bat` launcher on PATH (cmd.exe would read the arguments): the
            // `.exe`, or the one that launcher starts, a folder up.
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return exe;
                }
                if let Some((_, win_exe)) = win_install
                    && let Some(up) = dir.parent().map(|p| p.join(win_exe))
                    && up.is_file()
                {
                    return up;
                }
            }
        }
    }
    #[cfg(windows)]
    if let Some((folder, win_exe)) = win_install
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        let p = PathBuf::from(local).join("Programs").join(folder).join(win_exe);
        if p.is_file() {
            return p;
        }
    }
    #[cfg(target_os = "macos")]
    {
        // GUI apps launched from Finder or the Dock get a minimal PATH: check the usual install
        // folders, and the per-user Applications copy of the app bundle's binary.
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let mut candidates = vec![PathBuf::from(mac_fallback)];
        if let Some(rest) = mac_fallback.strip_prefix("/Applications/")
            && let Some(home) = &home
        {
            candidates.push(home.join("Applications").join(rest));
        }
        candidates.push(Path::new("/opt/homebrew/bin").join(name));
        candidates.push(Path::new("/usr/local/bin").join(name));
        if let Some(home) = &home {
            candidates.push(home.join(".local/bin").join(name));
        }
        for p in candidates {
            if p.is_file() {
                return p;
            }
        }
    }
    let _ = (mac_fallback, win_install);
    PathBuf::from(name)
}

/// Open `file` (checked by `check_source`) at `line` in the editor `editor` names.
pub fn launch(editor: &str, program: &str, template: &[String], file: &Path, line: u32, column: Option<u32>) -> Result<(), String> {
    let (program, args) = resolve_command(editor, program, template, file, line, column)?;
    let mut c = Command::new(&program);
    c.args(&args)
        .env(env_name("FILE"), file)
        .env(env_name("LINE"), line.to_string())
        .env(env_name("COLUMN"), column.unwrap_or(0).to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // A console editor (emacsclient, a headless Neovim) started from the app, which has no
    // console, would get a console window of its own; a windowed editor ignores the flag.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = c.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    // Reaped when it ends, so a short-lived launcher (`code`, `emacsclient`) leaves no zombie.
    let _ = std::thread::Builder::new().name("synctex-editor".into()).spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    // Security review of #550 (H3): editor commands went through `sh -c` with the `Input:` name
    // pasted in, so a name like `$(id).tex` or `;rm -rf ~;.tex` ran. Now nothing is a shell, the
    // name is one argument, and a template can't paste it into a command.
    #[test]
    fn editor_arguments_never_paste_the_source_into_code() {
        let f = Path::new("/proj/my paper/$(id);rm -rf ~;`x`|y.tex");
        let (_, args) = resolve_command("vscode", "", &[], f, 42, Some(7)).unwrap();
        assert_eq!(args, os(&["--goto", "--", "/proj/my paper/$(id);rm -rf ~;`x`|y.tex:42:7"]));
        assert_eq!(resolve_command("emacs", "", &[], f, 5, Some(3)).unwrap().1, os(&["--no-wait", "+5:3", "--", "/proj/my paper/$(id);rm -rf ~;`x`|y.tex"]));
        let (_, vimtex) = resolve_command("vimtex", "", &[], f, 12, None).unwrap();
        assert!(vimtex.iter().all(|a| !a.to_string_lossy().contains("$(id)")));
        assert_eq!(build_template_args(&["+%line".into(), "%file".into()], f, 9, None).unwrap(), os(&["+9", "--", "/proj/my paper/$(id);rm -rf ~;`x`|y.tex"]));
        assert!(build_template_args(&["-c".into(), "VimtexInverseSearch %line '%file'".into()], f, 20, Some(4)).is_err());
        assert!(build_template_args(&["--eval=%file".into()], f, 20, None).is_err());
        assert!(build_template_args(&["+%line".into()], f, 20, None).is_err());
        for bad in ["sh", "/bin/bash", "zsh", "cmd", "cmd.exe", "powershell", r"C:\bin\code.cmd", "run.bat"] {
            assert!(resolve_command(CUSTOM, bad, &[], f, 1, None).is_err(), "{bad} must not be an editor");
        }
        assert!(resolve_command(CUSTOM, "", &[], f, 1, None).is_err());
    }

    #[test]
    fn source_names_are_checked_and_placed() {
        let root = std::env::temp_dir().join(format!("reader-synctex-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (proj, elsewhere) = (root.join("proj"), root.join("proj-other"));
        std::fs::create_dir_all(proj.join("chapters")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let (pdf, main, outside) = (proj.join("doc.pdf"), proj.join("main.tex"), elsewhere.join("shared.tex"));
        for f in [&pdf, &main, &outside, &proj.join("-c!id.tex")] {
            std::fs::write(f, b"x").unwrap();
        }
        let canon = |p: &Path| plain(std::fs::canonicalize(p).unwrap());
        assert_eq!(check_source("./main.tex", &main, &pdf), Ok(Source::Inside(canon(&main))));
        assert_eq!(check_source("../proj-other/shared.tex", &outside, &pdf), Ok(Source::Outside(canon(&outside))));
        // An option-looking name is handed over absolute: it can't read as an option.
        assert!(check_source("-c!id.tex", &proj.join("-c!id.tex"), &pdf).unwrap().path().is_absolute());
        for raw in [r"\\evil.host\share\a.tex", r"\\.\pipe\evil", "file:///etc/passwd", "/ssh:host:/a.tex", "main.tex:evil", "C:main.tex", "main.tex\n--cmd=!id", "main\u{202e}xet.tex"] {
            assert!(check_source(raw, &main, &pdf).is_err(), "{raw:?} must be refused");
        }
        assert_eq!(check_source("CON.tex", &main, &pdf).is_err(), cfg!(windows));
        assert!(check_source("chapters", &proj.join("chapters"), &pdf).is_err());
        assert!(check_source("missing.tex", &proj.join("missing.tex"), &pdf).is_err());
        #[cfg(unix)]
        {
            let fifo = proj.join("pipe.tex");
            let c = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(fifo.as_os_str())).unwrap();
            assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
            assert!(check_source("pipe.tex", &fifo, &pdf).is_err());
            let link = proj.join("escape.tex");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            assert_eq!(check_source("escape.tex", &link, &pdf), Ok(Source::Outside(canon(&outside))));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}