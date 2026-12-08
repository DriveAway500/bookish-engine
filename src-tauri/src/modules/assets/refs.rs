use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::modules::paths::ProjectPath;

/// One image reference found in a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    /// Destination as the parser understands it (unescaped, no angle brackets).
    pub dest: String,
    /// Byte span of the destination in the source when it can be replaced in
    /// place (inline images, reference definitions, `<img src>`).
    pub span: Option<Range<usize>>,
}

/// Whether a reference leaves the project or points at a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefTarget {
    /// `http:`, `https:`, `data:`, `file:`... URLs, `//host/x` and `#anchors`.
    /// They are never touched.
    External,
    /// A file path (percent-decoded, without `?query` / `#fragment`).
    Local(String),
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
}

struct Open {
    range: Range<usize>,
    link_type: LinkType,
    dest: String,
    label: String,
    alt_end: usize,
    depth: usize,
}

/// Finds every image reference of `source`: `![a](x)`, `![a][ref]` (through its
/// definition) and `<img src="x">`. Code spans and code blocks are skipped
/// because the Markdown parser, not a pattern, decides what is an image.
pub fn scan_image_refs(source: &str) -> Vec<ImageRef> {
    let mut iter = Parser::new_ext(source, options()).into_offset_iter();
    let mut out: Vec<ImageRef> = Vec::new();
    let mut pending: Vec<(usize, String)> = Vec::new();
    let mut open: Option<Open> = None;

    while let Some((event, range)) = iter.next() {
        match event {
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                id,
                ..
            }) => match open.as_mut() {
                Some(o) => o.depth += 1,
                None => {
                    let alt_end = range.start + 2;
                    open = Some(Open {
                        range,
                        link_type,
                        dest: dest_url.to_string(),
                        label: id.to_string(),
                        alt_end,
                        depth: 0,
                    });
                }
            },
            Event::End(TagEnd::Image) => {
                let Some(o) = open.as_mut() else { continue };
                if o.depth > 0 {
                    o.depth -= 1;
                    continue;
                }
                if let Some(o) = open.take() {
                    if matches!(o.link_type, LinkType::Inline) {
                        let span = inline_dest_span(source, &o.range, o.alt_end);
                        out.push(ImageRef { dest: o.dest, span });
                    } else {
                        pending.push((out.len(), o.label));
                        out.push(ImageRef {
                            dest: o.dest,
                            span: None,
                        });
                    }
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => {
                if let Some(text) = source.get(range.clone()) {
                    scan_html(text, range.start, &mut out);
                }
            }
            _ => {
                if let Some(o) = open.as_mut() {
                    o.alt_end = o.alt_end.max(range.end.min(o.range.end));
                }
            }
        }
    }

    let defs = iter.reference_definitions();
    for (index, label) in pending {
        let span = defs
            .get(&label)
            .and_then(|def| def_dest_span(source, &def.span));
        if let Some(r) = out.get_mut(index) {
            r.span = span;
        }
    }
    out
}

fn skip_ws(b: &[u8], mut i: usize, limit: usize) -> usize {
    while i < limit && matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

/// Raw span of a link destination starting at `from` (CommonMark rules: either
/// `<...>` or a run without whitespace and with balanced parentheses).
fn scan_dest(src: &str, from: usize, limit: usize) -> Option<Range<usize>> {
    let b = src.as_bytes();
    let start = skip_ws(b, from, limit);
    if start >= limit {
        return None;
    }
    if b.get(start) == Some(&b'<') {
        let mut k = start + 1;
        while k < limit {
            match b.get(k)? {
                b'\\' => k += 2,
                b'>' => return (k > start + 1).then(|| start + 1..k),
                b'\n' | b'\r' => return None,
                _ => k += 1,
            }
        }
        return None;
    }
    let mut k = start;
    let mut depth = 0i32;
    while k < limit {
        match b.get(k) {
            Some(b'\\') => k += 2,
            Some(b'(') => {
                depth += 1;
                k += 1;
            }
            Some(b')') => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                k += 1;
            }
            Some(c) if c.is_ascii_whitespace() => break,
            Some(_) => k += 1,
            None => break,
        }
    }
    let end = k.min(limit);
    (end > start).then_some(start..end)
}

fn inline_dest_span(src: &str, image: &Range<usize>, alt_end: usize) -> Option<Range<usize>> {
    let b = src.as_bytes();
    let i = skip_ws(b, alt_end, image.end);
    if b.get(i) != Some(&b']') || b.get(i + 1) != Some(&b'(') {
        return None;
    }
    scan_dest(src, i + 2, image.end)
}

fn def_dest_span(src: &str, def: &Range<usize>) -> Option<Range<usize>> {
    let b = src.as_bytes();
    let mut i = def.start + 1; // after `[`
    while i < def.end {
        match b.get(i)? {
            b'\\' => i += 2,
            b']' => {
                return if b.get(i + 1) == Some(&b':') {
                    scan_dest(src, i + 2, def.end)
                } else {
                    None
                };
            }
            _ => i += 1,
        }
    }
    None
}

/// Collects the `src` of every `<img>` tag inside a raw HTML fragment.
fn scan_html(text: &str, base: usize, out: &mut Vec<ImageRef>) {
    let lower = text.to_ascii_lowercase();
    let b = text.as_bytes();
    let mut from = 0;
    while let Some(pos) = lower.get(from..).and_then(|s| s.find("<img")) {
        let tag = from + pos;
        let after = tag + 4;
        from = after;
        if !matches!(b.get(after), Some(c) if c.is_ascii_whitespace() || *c == b'/' || *c == b'>') {
            continue;
        }
        let end = lower
            .get(after..)
            .and_then(|s| s.find('>'))
            .map_or(text.len(), |e| after + e);
        let mut i = after;
        while i < end {
            let Some(rel) = lower.get(i..end).and_then(|s| s.find("src")) else {
                break;
            };
            let at = i + rel;
            i = at + 3;
            let preceded = at > 0 && b.get(at - 1).is_some_and(u8::is_ascii_whitespace);
            if !preceded {
                continue;
            }
            let eq = skip_ws(b, at + 3, end);
            if b.get(eq) != Some(&b'=') {
                continue;
            }
            let v = skip_ws(b, eq + 1, end);
            let (s, e) = match b.get(v) {
                Some(q @ (b'"' | b'\'')) => {
                    let Some(close) = text.get(v + 1..end).and_then(|t| t.find(*q as char)) else {
                        break;
                    };
                    (v + 1, v + 1 + close)
                }
                Some(_) => {
                    let mut k = v;
                    while k < end && !b.get(k).is_some_and(u8::is_ascii_whitespace) {
                        k += 1;
                    }
                    (v, k)
                }
                None => break,
            };
            if let Some(value) = text.get(s..e).filter(|v| !v.is_empty()) {
                out.push(ImageRef {
                    dest: value.to_string(),
                    span: Some(base + s..base + e),
                });
            }
            break;
        }
    }
}

/// Splits `path?query#fragment` into the path and the rest (`?...` / `#...`).
pub fn split_suffix(dest: &str) -> (&str, &str) {
    match dest.find(['?', '#']) {
        Some(i) => dest.split_at(i),
        None => (dest, ""),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |x: Option<&u8>| x.and_then(|c| (*c as char).to_digit(16));
        if b.get(i) == Some(&b'%') {
            if let (Some(h), Some(l)) = (hex(b.get(i + 1)), hex(b.get(i + 2))) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        if let Some(c) = b.get(i) {
            out.push(*c);
        }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// Decides whether `dest` is a file path or something that must stay intact.
pub fn classify(dest: &str) -> RefTarget {
    let dest = dest.trim();
    if dest.is_empty() || dest.starts_with('#') || dest.starts_with("//") {
        return RefTarget::External;
    }
    if let Some(colon) = dest.find(':') {
        let scheme = dest.get(..colon).unwrap_or_default();
        let is_scheme = scheme.len() >= 2
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if is_scheme {
            return RefTarget::External;
        }
    }
    let (path, _) = split_suffix(dest);
    if path.is_empty() {
        return RefTarget::External;
    }
    RefTarget::Local(percent_decode(path))
}

/// Resolves a local reference found in a document living in `doc_dir`: a leading
/// `/` means the project root, anything else is relative to the document.
/// `None` when it climbs out of the project or is not a valid project path.
pub fn resolve_in_project(doc_dir: &ProjectPath, local: &str) -> Option<ProjectPath> {
    let local = local.replace('\\', "/");
    let mut parts: Vec<String> = if local.starts_with('/') {
        Vec::new()
    } else {
        doc_dir
            .to_string_lossy()
            .split('/')
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()
    };
    for comp in local.split('/') {
        match comp {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other.to_string()),
        }
    }
    if parts.is_empty() {
        return None;
    }
    ProjectPath::new(parts.join("/")).ok()
}

/// Applies span replacements to `source`. Identical spans are applied once and
/// overlapping ones are dropped, so the result is always well formed.
pub fn apply_edits(source: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    edits.dedup_by(|a, b| a.0 == b.0);
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for (range, text) in edits {
        if range.start < cursor {
            continue;
        }
        let (Some(before), true) = (
            source.get(cursor..range.start),
            source.is_char_boundary(range.end),
        ) else {
            continue;
        };
        out.push_str(before);
        out.push_str(&text);
        cursor = range.end;
    }
    out.push_str(source.get(cursor..).unwrap_or_default());
    out
}
