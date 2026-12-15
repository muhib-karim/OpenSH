//! Deterministic shell normalizer & zero-copy command segmenter for the OpenSH guard.

use std::borrow::Cow;

/// One simple command segment split on `;`, `&&`, `||`, `&`, `|`, `|&`, and `\n`.
#[derive(Debug, Clone)]
pub struct SimpleCommand<'a> {
    pub tokens: Vec<&'a str>,
    pub redirects: Vec<(&'a str, &'a str)>,
}

/// Normalized forms of a shell command.
/// When `stripped` is `None`, the stripped view is identical to `raw` (avoiding duplicate scans).
#[derive(Debug, Clone)]
pub struct NormalizedCommand<'a> {
    pub raw: Cow<'a, str>,
    pub stripped: Option<String>,
}

#[inline]
fn needs_raw_norm(cmd: &str) -> bool {
    if !cmd.is_ascii() {
        return true;
    }
    let bytes = cmd.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() && (bytes[i + 1] == b'\n' || bytes[i + 1] == b'\r') {
            return true;
        }
    }
    false
}

#[inline]
fn needs_strip_norm(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    let mut prev_space = false;
    for i in 0..bytes.len() {
        let b = bytes[i];
        match b {
            b'$' | b'"' | b'\'' | b'`' | b'^' | b'\\' | b'\t' => return true,
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => return true,
            b' ' => {
                if prev_space {
                    return true;
                }
                prev_space = true;
            }
            _ => prev_space = false,
        }
    }
    false
}

/// Normalize Unicode dashes/smart quotes and shell line continuations (`\\\r?\n`),
/// then produce the quote/escape/comment/$IFS-stripped view only when it differs.
pub fn normalize_views<'a>(cmd: &'a str) -> NormalizedCommand<'a> {
    let raw: Cow<'a, str> = if !needs_raw_norm(cmd) {
        Cow::Borrowed(cmd)
    } else {
        let mut mapped = String::with_capacity(cmd.len());
        let mut chars = cmd.chars().peekable();
        while let Some(c) = chars.next() {
            let m = match c {
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}'
                | '\u{2212}' => '-',
                '\u{201c}' | '\u{201d}' | '\u{201e}' => '"',
                '\u{2018}' | '\u{2019}' | '\u{201a}' => '\'',
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        if next == '\n' {
                            chars.next();
                            continue;
                        }
                        if next == '\r' {
                            let mut clone = chars.clone();
                            clone.next();
                            if clone.peek() == Some(&'\n') {
                                chars.next();
                                chars.next();
                                continue;
                            }
                        }
                    }
                    '\\'
                }
                other => other,
            };
            mapped.push(m);
        }
        Cow::Owned(mapped)
    };

    if !needs_strip_norm(&raw) {
        return NormalizedCommand {
            raw,
            stripped: None,
        };
    }

    let s1 = strip_sql_comments(&raw);
    let s2 = expand_ifs_and_empty_vars(&s1);

    // Strip `$(?=['"])`, quotes/backticks/carets (`"'`^`), backslash before ASCII letter or `-`,
    // and collapse horizontal whitespace (`[ \t]+` -> ` `).
    let mut stripped = String::with_capacity(s2.len());
    let chars: Vec<char> = s2.chars().collect();
    let n = chars.len();
    let mut i = 0;
    let mut prev_space = false;
    while i < n {
        let ch = chars[i];
        if ch == '$' && i + 1 < n && (chars[i + 1] == '\'' || chars[i + 1] == '"') {
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'' | '`' | '^') {
            i += 1;
            continue;
        }
        if ch == '\\' && i + 1 < n && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '-') {
            i += 1;
            continue;
        }
        if ch == ' ' || ch == '\t' {
            if !prev_space {
                stripped.push(' ');
                prev_space = true;
            }
            i += 1;
            continue;
        }
        prev_space = false;
        stripped.push(ch);
        i += 1;
    }

    if stripped == raw.as_ref() {
        NormalizedCommand {
            raw,
            stripped: None,
        }
    } else {
        NormalizedCommand {
            raw,
            stripped: Some(stripped),
        }
    }
}

fn strip_sql_comments<'a>(s: &'a str) -> Cow<'a, str> {
    if !s.contains("/*") {
        return Cow::Borrowed(s);
    }
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    while i < n {
        if i + 1 < n && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            if let Some(rel_end) = s[i + 2..].find("*/") {
                out.push(' ');
                i = i + 2 + rel_end + 2;
                continue;
            }
        }
        let rest = &s[i..];
        if let Some(c) = rest.chars().next() {
            out.push(c);
            i += c.len_utf8();
        } else {
            break;
        }
    }
    Cow::Owned(out)
}

fn expand_ifs_and_empty_vars<'a>(s: &'a str) -> Cow<'a, str> {
    if !s.contains('$') {
        return Cow::Borrowed(s);
    }
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    while i < n {
        if bytes[i] == b'$' {
            if s[i..].starts_with("${IFS}") {
                out.push(' ');
                i += 6;
                continue;
            }
            if s[i..].starts_with("$IFS")
                && (i + 4 == n || !(bytes[i + 4].is_ascii_alphanumeric() || bytes[i + 4] == b'_'))
            {
                out.push(' ');
                i += 4;
                continue;
            }
            if i + 1 < n && bytes[i + 1] == b'{' {
                let mut j = i + 2;
                while j < n && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                if j < n && bytes[j] == b'}' {
                    i = j + 1;
                    continue;
                }
            }
        }
        let rest = &s[i..];
        if let Some(c) = rest.chars().next() {
            out.push(c);
            i += c.len_utf8();
        } else {
            break;
        }
    }
    Cow::Owned(out)
}

/// Split a shell string into simple command AST segments across `;`, `&&`, `||`, `&`, `|`, `|&`, `\n`.
pub fn split_commands<'a>(view: &'a str) -> Vec<SimpleCommand<'a>> {
    let bytes = view.as_bytes();
    let n = bytes.len();
    let mut out = Vec::with_capacity(2);
    let mut seg_start = 0usize;
    let mut i = 0usize;

    let push_seg = |slice: &'a str, out: &mut Vec<SimpleCommand<'a>>| {
        let trimmed = slice.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut tokens: Vec<&'a str> = Vec::with_capacity(6);
        let mut redirects: Vec<(&'a str, &'a str)> = Vec::new();
        let mut iter = trimmed.split_whitespace();
        while let Some(tok) = iter.next() {
            if let Some((op, inline_target)) = parse_redirect_token(tok) {
                if !inline_target.is_empty() {
                    redirects.push((op, inline_target));
                } else if let Some(next_tok) = iter.next() {
                    redirects.push((op, next_tok));
                }
                continue;
            }
            tokens.push(tok);
        }
        out.push(SimpleCommand { tokens, redirects });
    };

    while i < n {
        let b = bytes[i];
        if (b == b'<' || b == b'>') && i + 1 < n && bytes[i + 1] == b'(' {
            i += 2;
            continue;
        }
        if b == b'>' && i + 1 < n && bytes[i + 1] == b'|' {
            i += 2;
            continue;
        }
        if b == b'$' && i + 1 < n && bytes[i + 1] == b'(' {
            i += 2;
            continue;
        }
        if b == b'|' {
            if i + 1 < n && (bytes[i + 1] == b'|' || bytes[i + 1] == b'&') {
                push_seg(&view[seg_start..i], &mut out);
                i += 2;
                seg_start = i;
                continue;
            }
            push_seg(&view[seg_start..i], &mut out);
            i += 1;
            seg_start = i;
            continue;
        }
        if b == b'&' {
            if i + 1 < n && bytes[i + 1] == b'>' {
                i += 2;
                continue;
            }
            if i + 1 < n && bytes[i + 1] == b'&' {
                push_seg(&view[seg_start..i], &mut out);
                i += 2;
                seg_start = i;
                continue;
            }
            push_seg(&view[seg_start..i], &mut out);
            i += 1;
            seg_start = i;
            continue;
        }
        if b == b';' || b == b'\n' {
            push_seg(&view[seg_start..i], &mut out);
            i += 1;
            seg_start = i;
            continue;
        }
        i += 1;
    }
    push_seg(&view[seg_start..n], &mut out);
    out
}

#[inline]
fn parse_redirect_token(tok: &str) -> Option<(&'static str, &str)> {
    for pfx in ["1>|", "1>>", "1>", "2>>", "2>", "&>>", "&>", ">|", ">>", ">"] {
        if let Some(rest) = tok.strip_prefix(pfx) {
            return Some((pfx, rest));
        }
    }
    None
}

/// Strip leading command wrappers (`sudo`, `env`, `command`, `builtin`, `exec`, `nohup`,
/// `time`, `doas`, `pkexec`, `watch`, `timeout`, `cmd /c`, `(` / `{`) to find the real executable slice.
pub fn unwrap_command_tokens<'a>(tokens: &'a [&'a str]) -> &'a [&'a str] {
    let mut idx = 0usize;
    while idx < tokens.len() {
        let t = tokens[idx].trim_start_matches(['(', '{']);
        if t.is_empty() {
            idx += 1;
            continue;
        }
        if t.contains('=') && !t.starts_with('-') && !t.to_ascii_lowercase().starts_with("of=") {
            idx += 1;
            continue;
        }
        if t.eq_ignore_ascii_case("sudo")
            || t.eq_ignore_ascii_case("doas")
            || t.eq_ignore_ascii_case("pkexec")
        {
            idx += 1;
            while idx < tokens.len() && tokens[idx].starts_with('-') {
                let flag = tokens[idx];
                idx += 1;
                if matches!(flag, "-u" | "-g" | "-C" | "-h" | "-p") && idx < tokens.len() {
                    idx += 1;
                }
            }
        } else if t.eq_ignore_ascii_case("env") {
            idx += 1;
            while idx < tokens.len() && (tokens[idx].starts_with('-') || tokens[idx].contains('=')) {
                idx += 1;
            }
        } else if t.eq_ignore_ascii_case("command")
            || t.eq_ignore_ascii_case("builtin")
            || t.eq_ignore_ascii_case("exec")
            || t.eq_ignore_ascii_case("nohup")
            || t.eq_ignore_ascii_case("time")
        {
            idx += 1;
            while idx < tokens.len() && tokens[idx].starts_with('-') {
                idx += 1;
            }
        } else if t.eq_ignore_ascii_case("timeout") || t.eq_ignore_ascii_case("watch") {
            idx += 1;
            while idx < tokens.len() && tokens[idx].starts_with('-') {
                idx += 1;
            }
            if idx < tokens.len()
                && tokens[idx]
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_digit)
            {
                idx += 1;
            }
        } else if t.eq_ignore_ascii_case("cmd") || t.eq_ignore_ascii_case("cmd.exe") {
            idx += 1;
            if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("/c") {
                idx += 1;
            }
        } else {
            break;
        }
    }
    &tokens[idx..]
}

/// Extract lowercase basename of a command token (stripping paths and grouping parens/braces).
#[inline]
pub fn cmd_basename(tok: &str) -> Cow<'_, str> {
    let trimmed = tok.trim_start_matches(['(', '{']).trim_end_matches([')', '}']);
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    if base.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(base.to_ascii_lowercase())
    } else {
        Cow::Borrowed(base)
    }
}
