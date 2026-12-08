//! The pasteboard path codec. Writing is plain text, one path per line, `~` for home: what `files`'
//! `C` puts on the pasteboard. Reading takes every form a path arrives in: plain lines, Finder's or a
//! terminal drag's shell-escaped paths, quoted paths and `file://` URLs. A line that exists on disk
//! as typed wins before any unescaping (frameio's `typed_paths` rule), so a name that only looks
//! escaped is still found.

use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// `~` and `~/…` under `home`; anything else (`~other/x` too) as it is.
fn expand(s: &str, home: &Path) -> PathBuf {
    match s.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(s),
    }
}

/// A `file://` URL's path, percent-decoded; `None` if `s` isn't one.
fn from_url(s: &str) -> Option<PathBuf> {
    let rest = s.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let mut bytes = Vec::with_capacity(rest.len());
    let mut it = rest.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex: Vec<u8> = it.clone().take(2).collect();
            if let Some(v) = std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                bytes.push(v);
                it.nth(1);
                continue;
            }
        }
        bytes.push(b);
    }
    Some(PathBuf::from(OsString::from_vec(bytes)))
}

/// `s` split into words the way a shell would: whitespace separates, `\` escapes the next
/// character, `'…'` is literal, `"…"` escapes only `\ " $` and a backquote. `None` on an unclosed
/// quote.
fn shell_words(s: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => words.extend(word.take()),
            '\\' => word.get_or_insert_default().extend(chars.next()),
            '\'' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            c @ ('\\' | '"' | '$' | '`') => w.push(c),
                            c => w.extend(['\\', c]),
                        },
                        c => w.push(c),
                    }
                }
            }
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Some(words)
}

/// One pasted line's paths.
fn read_line(line: &str, home: &Path) -> Vec<PathBuf> {
    let as_typed = expand(line, home);
    if as_typed.exists() {
        return vec![as_typed];
    }
    if line.starts_with("file://") {
        return line.split_whitespace().map(|u| from_url(u).unwrap_or_else(|| expand(u, home))).collect();
    }
    // Paths dragged in with nothing to escape: each word is there on disk.
    let words: Vec<PathBuf> = line.split_whitespace().map(|w| expand(w, home)).collect();
    if words.len() > 1 && words.iter().all(|p| p.exists()) {
        return words;
    }
    if line.contains(['\\', '\'', '"'])
        && let Some(words) = shell_words(line)
    {
        return words.iter().map(|w| expand(w, home)).collect();
    }
    vec![as_typed]
}

/// The paths in pasted `text`, one or more per line, in order. `home` is what `~` means.
pub fn read(text: &str, home: &Path) -> Vec<PathBuf> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).flat_map(|l| read_line(l, home)).collect()
}

/// A path as written: `~` for `home` and below it, otherwise as it is.
pub fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Paths as the pasteboard gets them: one plain path per line, `~` for home.
pub fn write(paths: &[PathBuf], home: &Path) -> String {
    paths.iter().map(|p| tilde(p, home)).collect::<Vec<_>>().join("\n")
}

/// A path quoted for a shell (and for [`read`]) when it needs it: `'it'\''s here'`.
pub fn quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "/._-~+,:@%".contains(c)) {
        return s.into();
    }
    quote_always(s)
}

/// A path in single quotes for a shell (and for [`read`]), needed or not.
pub fn quote_always(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The user's home folder, for `~`.
pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// Puts `text` on the macOS pasteboard through `pbcopy`. It can wait on the pasteboard, so an app
/// calls it off its UI thread.
pub fn to_pasteboard(text: &str) -> io::Result<()> {
    let mut child = Command::new("pbcopy").stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    child.stdin.take().expect("piped").write_all(text.as_bytes())?;
    child.wait()?;
    Ok(())
}
