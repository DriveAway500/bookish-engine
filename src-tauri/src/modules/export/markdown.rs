use crate::modules::paths::ProjectPath;

pub(super) fn render(documents: &[(ProjectPath, String)], include_toc: bool, number_chapters: bool) -> String {
    let mut rendered = Vec::with_capacity(documents.len());
    let mut toc = Vec::with_capacity(documents.len());
    let mut chapter_number = 0usize;

    for (path, content) in documents {
        let heading = first_heading(content).unwrap_or_else(|| path.file_name().to_owned());
        toc.push(format!("- [{}](#{})", heading.trim_start_matches('#').trim(), slug(&heading)));
        let body = if number_chapters {
            number_headings(content, &mut chapter_number)
        } else {
            content.clone()
        };
        rendered.push(body);
    }

    let mut output = String::new();
    if include_toc {
        output.push_str("# Contents\n\n");
        output.push_str(&toc.join("\n"));
        output.push_str("\n\n---\n\n");
    }
    output.push_str(&rendered.join("\n\n---\n\n"));
    output
}

fn first_heading(content: &str) -> Option<String> {
    content.lines().find(|line| line.starts_with("# ")).map(str::to_owned)
}

fn number_headings(content: &str, chapter_number: &mut usize) -> String {
    content.lines().map(|line| {
        if let Some(heading) = line.strip_prefix("# ") {
            *chapter_number += 1;
            format!("# Chapter {}: {}", *chapter_number, heading)
        } else {
            line.to_owned()
        }
    }).collect::<Vec<_>>().join("\n")
}

fn slug(heading: &str) -> String {
    heading.trim_start_matches('#').trim().to_lowercase().chars()
        .map(|ch| if ch.is_alphanumeric() { ch } else { '-' })
        .collect::<String>()
        .split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_toc_and_numbers_top_level_headings() {
        let docs = vec![
            (ProjectPath::new("one.md").unwrap(), "# First\ntext".into()),
            (ProjectPath::new("two.md").unwrap(), "plain\n# Second".into()),
        ];
        let output = render(&docs, true, true);
        assert!(output.contains("[First](#first)"));
        assert!(output.contains("# Chapter 1: First"));
        assert!(output.contains("# Chapter 2: Second"));
        assert!(output.contains("\n\n---\n\n"));
    }
}
