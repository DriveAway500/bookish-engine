use std::collections::HashSet;

use crate::modules::paths::ProjectPath;

const MAX_STEM_CHARS: usize = 100;

/// File stem that is valid on every platform and safe inside a Markdown link:
/// letters, digits, `-`, `_` and inner dots are kept; anything else becomes `-`.
/// Never empty, never a name Windows reserves.
pub fn sanitize_stem(stem: &str) -> String {
    let mut out = String::new();
    for c in stem.chars() {
        let keep = c.is_alphanumeric() || c == '_' || c == '.' || c == '-';
        let c = if keep { c } else { '-' };
        if c == '-' && out.ends_with('-') {
            continue;
        }
        out.push(c);
    }
    let trimmed = out.trim_matches(|c| c == '-' || c == '.');
    let mut stem: String = trimmed.chars().take(MAX_STEM_CHARS).collect();
    if stem.is_empty() {
        stem = "image".into();
    }
    // `CON`, `NUL`... are rejected by `ProjectPath`; reuse its verdict.
    if ProjectPath::new(format!("{stem}.png")).is_err() {
        stem = format!("image-{stem}");
    }
    stem
}

/// Human-readable alt text derived from a file stem: `example-image` becomes
/// `Example image`.
pub fn alt_text(stem: &str) -> String {
    let spaced: String = stem
        .chars()
        .map(|c| if c == '-' || c == '_' { ' ' } else { c })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let joined = words.join(" ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Escapes text for use as Markdown image alt text.
pub fn escape_alt(alt: &str) -> String {
    let mut out = String::with_capacity(alt.len());
    for c in alt.chars() {
        if matches!(c, '\\' | '[' | ']' | '`' | '*' | '_' | '<' | '>' | '&') {
            out.push('\\');
        }
        if c == '\n' || c == '\r' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// Percent-encodes a file name for use as a link destination: ASCII letters,
/// digits and `-._~` stay, every other byte becomes `%XX`.
pub fn encode_href(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Hands out file names that never collide, comparing case-insensitively
/// because Windows and macOS file systems do.
#[derive(Debug, Default)]
pub struct NameAllocator {
    taken: HashSet<String>,
}

impl NameAllocator {
    /// Empty allocator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `name` as used (for names that already exist).
    pub fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_lowercase());
    }

    /// Whether `name` is already used.
    pub fn is_taken(&self, name: &str) -> bool {
        self.taken.contains(&name.to_lowercase())
    }

    /// Returns `stem.ext`, or `stem-2.ext`, `stem-3.ext`... when that is taken,
    /// and reserves the result. Deterministic for a given call order.
    pub fn allocate(&mut self, stem: &str, ext: &str) -> String {
        let mut name = format!("{stem}.{ext}");
        let mut n = 2u32;
        while self.is_taken(&name) {
            name = format!("{stem}-{n}.{ext}");
            n += 1;
        }
        self.reserve(&name);
        name
    }
}
