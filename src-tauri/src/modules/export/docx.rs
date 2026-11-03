use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;
use docx_rs::{Docx, Paragraph, Run, Section};
use std::io::Cursor;

pub(super) fn render(
    documents: &[(ProjectPath, String)],
    include_toc: bool,
    number_chapters: bool,
) -> MosaicResult<Vec<u8>> {
    let mut docx = Docx::new();
    if include_toc {
        docx = docx.add_paragraph(
            Paragraph::new().add_run(Run::new().add_text("Contents")).style("Heading1"),
        );
        for (path, content) in documents {
            let title = content
                .lines()
                .find(|line| line.starts_with("# "))
                .map(|line| line.trim_start_matches('#').trim().to_owned())
                .unwrap_or_else(|| path.file_name().to_owned());
            docx = docx.add_paragraph(Paragraph::new().add_run(Run::new().add_text(title)));
        }
        docx = docx.add_paragraph(Paragraph::new());
    }

    let mut chapter = 0usize;
    for (_path, content) in documents {
        let mut section = Section::new();
        for line in content.lines() {
            let mut text = line.to_owned();
            let mut paragraph = Paragraph::new();
            if let Some(heading) = line.strip_prefix("# ") {
                if number_chapters {
                    chapter += 1;
                    text = format!("Chapter {chapter}: {heading}");
                }
                paragraph = paragraph.style("Heading1");
            } else if let Some(heading) = line.strip_prefix("## ") {
                paragraph = paragraph.style("Heading2");
                text = heading.to_owned();
            } else if let Some(heading) = line.strip_prefix("### ") {
                paragraph = paragraph.style("Heading3");
                text = heading.to_owned();
            }
            section = section.add_paragraph(paragraph.add_run(Run::new().add_text(text)));
        }
        docx = docx.add_section(section);
    }

    let mut cursor = Cursor::new(Vec::new());
    docx.build().pack(&mut cursor).map_err(|error| MosaicError::Export {
        reason: format!("could not build DOCX: {error}"),
    })?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_a_valid_docx_package() {
        let documents = vec![(ProjectPath::new("chapter.md").unwrap(), "# Chapter\nText".to_owned())];
        let bytes = render(&documents, true, true).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
    }
}
