use std::collections::HashMap;

use crate::modules::paths::ProjectPath;

/// Parses an ATX heading line: `(level, text)`.
pub(super) fn parse_heading(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let level = trimmed.chars().take_while(|&c| c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let mut text = rest.trim().to_string();
    // optional closing sequence: `# Title ##`
    let stripped = text.trim_end_matches('#');
    if stripped.len() != text.len() && (stripped.is_empty() || stripped.ends_with(' ')) {
        text = stripped.trim_end().to_string();
    }
    Some((level, text))
}

/// For each line: is it inside (or part of) a fenced code block?
fn fence_flags(lines: &[&str]) -> Vec<bool> {
    let mut flags = Vec::with_capacity(lines.len());
    let mut open: Option<(char, usize)> = None;
    for line in lines {
        let t = line.trim_start_matches(' ');
        let indent_ok = line.len() - t.len() <= 3;
        let fence = t
            .chars()
            .next()
            .filter(|c| *c == '`' || *c == '~')
            .map(|c| (c, t.chars().take_while(|x| *x == c).count()))
            .filter(|(_, n)| *n >= 3);
        match (&open, fence) {
            (None, Some(f)) if indent_ok => {
                open = Some(f);
                flags.push(true);
            }
            (Some((c, n)), Some((c2, n2)))
                if c == &c2 && n2 >= *n && t.trim_end().chars().all(|x| x == c2) =>
            {
                open = None;
                flags.push(true);
            }
            (Some(_), _) => flags.push(true),
            _ => flags.push(false),
        }
    }
    flags
}

fn normalize(content: &str) -> String {
    content.replace("\r\n", "\n").replace('\r', "\n")
}

/// First heading (any level) outside code fences.
pub(super) fn first_heading(content: &str) -> Option<String> {
    let norm = normalize(content);
    let lines: Vec<&str> = norm.lines().collect();
    let flags = fence_flags(&lines);
    lines
        .iter()
        .zip(flags)
        .filter(|(_, f)| !f)
        .find_map(|(l, _)| parse_heading(l).map(|(_, t)| t))
}

/// Prefixes top-level headings with `Chapter N: ` (counter spans documents).
/// Returns the new contents.
pub(super) fn number_chapters(docs: &[(ProjectPath, String)]) -> Vec<(ProjectPath, String)> {
    let mut n = 0usize;
    docs.iter()
        .map(|(p, content)| {
            let norm = normalize(content);
            let lines: Vec<&str> = norm.lines().collect();
            let flags = fence_flags(&lines);
            let mut out: Vec<String> = Vec::with_capacity(lines.len());
            for (line, in_fence) in lines.iter().zip(flags) {
                match (in_fence, parse_heading(line)) {
                    (false, Some((1, text))) => {
                        n += 1;
                        out.push(format!("# Chapter {n}: {text}"));
                    }
                    _ => out.push((*line).to_string()),
                }
            }
            let mut joined = out.join("\n");
            if norm.ends_with('\n') {
                joined.push('\n');
            }
            (p.clone(), joined)
        })
        .collect()
}

/// GitHub-style slug (without de-duplication).
pub(super) fn slugify(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_alphanumeric() || c == '-' || c == '_' {
            out.push(c);
        } else if c.is_whitespace() {
            out.push('-');
        }
    }
    out
}

/// Slug allocator with GitHub's `-1`, `-2` de-duplication.
pub(super) struct Slugger(HashMap<String, usize>);

impl Slugger {
    pub fn new() -> Self {
        Self(HashMap::new())
    }
    pub fn next(&mut self, text: &str) -> String {
        let base = slugify(text);
        let count = self.0.entry(base.clone()).or_insert(0);
        let slug = if *count == 0 {
            base.clone()
        } else {
            format!("{base}-{count}")
        };
        *count += 1;
        slug
    }
}

/// Title of a document for the TOC: first heading, else the file stem.
pub(super) fn doc_title(path: &ProjectPath, content: &str) -> (String, bool) {
    match first_heading(content) {
        Some(t) => (t, true),
        None => {
            let name = path.file_name();
            (name.strip_suffix(".md").unwrap_or(name).to_string(), false)
        }
    }
}

pub(super) fn render(docs: &[(ProjectPath, String)], include_toc: bool, number: bool) -> String {
    let docs: Vec<(ProjectPath, String)> = if number {
        number_chapters(docs)
    } else {
        docs.iter()
            .map(|(p, c)| (p.clone(), normalize(c)))
            .collect()
    };
    let mut body_parts = Vec::with_capacity(docs.len());
    for (_, c) in &docs {
        body_parts.push(c.trim_end_matches('\n').to_string());
    }
    let body = body_parts.join("\n\n---\n\n");

    let mut out = String::new();
    if include_toc {
        // Slugs are allocated over every heading of the final output, in order.
        let mut slugger = Slugger::new();
        slugger.next("Table of Contents");
        let mut first_slug: Vec<Option<String>> = Vec::new();
        for (_, c) in &docs {
            let lines: Vec<&str> = c.lines().collect();
            let flags = fence_flags(&lines);
            let mut first = None;
            for (l, in_fence) in lines.iter().zip(flags) {
                if in_fence {
                    continue;
                }
                if let Some((_, text)) = parse_heading(l) {
                    let s = slugger.next(&text);
                    if first.is_none() {
                        first = Some(s);
                    }
                }
            }
            first_slug.push(first);
        }
        out.push_str("## Table of Contents\n\n");
        for ((path, c), slug) in docs.iter().zip(first_slug) {
            let (title, _) = doc_title(path, c);
            match slug {
                Some(s) => out.push_str(&format!("- [{title}](#{s})\n")),
                None => out.push_str(&format!("- {title}\n")),
            }
        }
        out.push_str("\n---\n\n");
    }
    out.push_str(&body);
    out.push('\n');
    out
}
