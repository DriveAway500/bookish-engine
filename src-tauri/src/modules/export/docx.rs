use std::io::Cursor;

use docx_rs::{
    AbstractNumbering, AlignmentType, BreakType, Docx, IndentLevel, Level, LevelJc, LevelText,
    NumberFormat, Numbering, NumberingId, Paragraph, Run, RunFonts, SpecialIndentType, Start,
    Style, StyleType,
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use super::bundle::AssetPlan;
use super::markdown::{doc_title, number_chapters, Doc};
use super::ExportWarning;
use crate::modules::error::{MosaicError, MosaicResult};
use crate::modules::paths::ProjectPath;

const BULLET_ABSTRACT: usize = 1;
const DECIMAL_ABSTRACT: usize = 2;
const BULLET_NUM: usize = 1;
const FIRST_DECIMAL_NUM: usize = 2;
const MAX_LEVELS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Fmt {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
}

struct Span {
    text: String,
    fmt: Fmt,
}

enum ListKind {
    Bullet,
    Decimal(usize),
}

struct Builder {
    docx: Docx,
    spans: Vec<Span>,
    fmt: Fmt,
    lists: Vec<ListKind>,
    quote_depth: usize,
    heading: Option<usize>,
    in_code_block: bool,
    code_text: String,
    next_decimal: usize,
    decimal_ids: Vec<usize>,
}

fn heading_number(l: HeadingLevel) -> usize {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn run_for(span: &Span) -> Run {
    let mut r = Run::new().add_text(&span.text);
    if span.fmt.bold {
        r = r.bold();
    }
    if span.fmt.italic {
        r = r.italic();
    }
    if span.fmt.strike {
        r = r.strike();
    }
    if span.fmt.code {
        r = r.fonts(RunFonts::new().ascii("Courier New").hi_ansi("Courier New"));
    }
    r
}

impl Builder {
    fn new() -> Self {
        let mut docx = Docx::new();
        for (n, size) in [
            (1usize, 40usize),
            (2, 32),
            (3, 28),
            (4, 26),
            (5, 24),
            (6, 22),
        ] {
            docx = docx.add_style(
                Style::new(format!("Heading{n}"), StyleType::Paragraph)
                    .name(format!("Heading {n}"))
                    .size(size)
                    .bold(),
            );
        }
        docx = docx.add_style(
            Style::new("Quote", StyleType::Paragraph)
                .name("Quote")
                .italic(),
        );
        for (abstract_id, bullet) in [(BULLET_ABSTRACT, true), (DECIMAL_ABSTRACT, false)] {
            let mut a = AbstractNumbering::new(abstract_id);
            for lvl in 0..MAX_LEVELS {
                let (fmt, text) = if bullet {
                    ("bullet".to_string(), "\u{2022}".to_string())
                } else {
                    ("decimal".to_string(), format!("%{}.", lvl + 1))
                };
                a = a.add_level(
                    Level::new(
                        lvl,
                        Start::new(1),
                        NumberFormat::new(fmt),
                        LevelText::new(text),
                        LevelJc::new("left"),
                    )
                    .indent(
                        Some(720 * (lvl as i32 + 1)),
                        Some(SpecialIndentType::Hanging(360)),
                        None,
                        None,
                    ),
                );
            }
            docx = docx.add_abstract_numbering(a);
        }
        docx = docx.add_numbering(Numbering::new(BULLET_NUM, BULLET_ABSTRACT));
        Self {
            docx,
            spans: Vec::new(),
            fmt: Fmt::default(),
            lists: Vec::new(),
            quote_depth: 0,
            heading: None,
            in_code_block: false,
            code_text: String::new(),
            next_decimal: FIRST_DECIMAL_NUM,
            decimal_ids: Vec::new(),
        }
    }

    fn push_paragraph(&mut self, p: Paragraph) {
        self.docx = std::mem::take(&mut self.docx).add_paragraph(p);
    }

    fn take_runs(&mut self, p: Paragraph) -> Paragraph {
        let mut p = p;
        for s in self.spans.drain(..) {
            p = p.add_run(run_for(&s));
        }
        p
    }

    fn flush_text_block(&mut self) {
        if self.spans.is_empty() {
            return;
        }
        let mut p = Paragraph::new();
        if let Some(level) = self.heading {
            p = p.style(&format!("Heading{level}"));
        } else if let Some(list) = self.lists.last() {
            let depth = (self.lists.len() - 1).min(MAX_LEVELS - 1);
            let id = match list {
                ListKind::Bullet => BULLET_NUM,
                ListKind::Decimal(id) => *id,
            };
            p = p.numbering(NumberingId::new(id), IndentLevel::new(depth));
        } else if self.quote_depth > 0 {
            p = p
                .style("Quote")
                .indent(Some(720 * self.quote_depth as i32), None, None, None);
        }
        let p = self.take_runs(p);
        self.push_paragraph(p);
    }

    fn text(&mut self, t: &str) {
        if self.in_code_block {
            self.code_text.push_str(t);
        } else {
            self.spans.push(Span {
                text: t.to_string(),
                fmt: self.fmt,
            });
        }
    }

    fn flush_code_block(&mut self) {
        let text = std::mem::take(&mut self.code_text);
        for line in text.trim_end_matches('\n').split('\n') {
            let p = Paragraph::new().add_run(
                Run::new()
                    .add_text(line)
                    .fonts(RunFonts::new().ascii("Courier New").hi_ansi("Courier New")),
            );
            self.push_paragraph(p);
        }
    }

    fn handle(&mut self, ev: Event<'_>) {
        match ev {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => self.heading = Some(heading_number(level)),
                Tag::Emphasis => self.fmt.italic = true,
                Tag::Strong => self.fmt.bold = true,
                Tag::Strikethrough => self.fmt.strike = true,
                Tag::BlockQuote(_) => self.quote_depth += 1,
                Tag::CodeBlock(kind) => {
                    self.in_code_block = true;
                    let _ = matches!(kind, CodeBlockKind::Fenced(_));
                }
                Tag::List(start) => {
                    self.flush_text_block();
                    match start {
                        Some(_) => {
                            let id = self.next_decimal;
                            self.next_decimal += 1;
                            self.decimal_ids.push(id);
                            self.lists.push(ListKind::Decimal(id));
                        }
                        None => self.lists.push(ListKind::Bullet),
                    }
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Heading(_) => {
                    self.flush_text_block();
                    self.heading = None;
                }
                TagEnd::Paragraph | TagEnd::Item => self.flush_text_block(),
                TagEnd::Emphasis => self.fmt.italic = false,
                TagEnd::Strong => self.fmt.bold = false,
                TagEnd::Strikethrough => self.fmt.strike = false,
                TagEnd::BlockQuote(_) => {
                    self.flush_text_block();
                    self.quote_depth = self.quote_depth.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    self.flush_code_block();
                    self.in_code_block = false;
                }
                TagEnd::List(_) => {
                    self.flush_text_block();
                    self.lists.pop();
                }
                _ => {}
            },
            Event::Text(t) => self.text(&t),
            Event::Code(t) => {
                let saved = self.fmt;
                self.fmt.code = true;
                self.text(&t);
                self.fmt = saved;
            }
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.text("\n"),
            Event::Rule => {
                self.flush_text_block();
                self.push_paragraph(
                    Paragraph::new()
                        .align(AlignmentType::Center)
                        .add_run(Run::new().add_text("\u{2014}\u{2014}\u{2014}")),
                );
            }
            Event::TaskListMarker(done) => self.text(if done { "\u{2611} " } else { "\u{2610} " }),
            Event::Html(_) | Event::InlineHtml(_) => {} // raw HTML has no Word equivalent
            _ => {}
        }
    }

    fn page_break(&mut self) {
        self.push_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)));
    }
}

fn markdown_options() -> Options {
    Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

const MAX_IMAGE_WIDTH_EMU: u64 = 6 * 914_400; // 6 inches
const EMU_PER_PIXEL: u64 = 9_525;

/// A PNG picture for Word, scaled down to the page width. `None` when the
/// image cannot be decoded (Word has no WebP support either).
fn picture(bytes: &[u8]) -> Option<docx_rs::Pic> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let (w, h) = (u64::from(decoded.width()), u64::from(decoded.height()));
    let mut png = Cursor::new(Vec::new());
    decoded.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let (mut w_emu, mut h_emu) = (w * EMU_PER_PIXEL, h * EMU_PER_PIXEL);
    if w_emu > MAX_IMAGE_WIDTH_EMU {
        h_emu = h_emu * MAX_IMAGE_WIDTH_EMU / w_emu;
        w_emu = MAX_IMAGE_WIDTH_EMU;
    }
    let pic = docx_rs::Pic::new(&png.into_inner());
    Some(pic.size(u32::try_from(w_emu).ok()?, u32::try_from(h_emu).ok()?))
}

pub(super) fn render(
    blocks: &[Doc],
    include_toc: bool,
    number: bool,
    plan: &AssetPlan<'_>,
    warnings: &mut Vec<ExportWarning>,
) -> MosaicResult<Vec<u8>> {
    let texts: Vec<(ProjectPath, String)> = blocks
        .iter()
        .filter_map(|b| match b {
            Doc::Text(p, c) => Some((p.clone(), c.clone())),
            Doc::Image(..) => None,
        })
        .collect();
    let docs: Vec<(ProjectPath, String)> = if number {
        number_chapters(&texts)
    } else {
        texts
    };
    let mut b = Builder::new();

    if include_toc {
        b.push_paragraph(
            Paragraph::new()
                .style("Heading1")
                .add_run(Run::new().add_text("Contents")),
        );
        for (path, content) in &docs {
            let (title, _) = doc_title(path, content);
            b.push_paragraph(
                Paragraph::new()
                    .numbering(NumberingId::new(BULLET_NUM), IndentLevel::new(0))
                    .add_run(Run::new().add_text(title)),
            );
        }
        b.page_break();
    }

    let mut texts = docs.iter();
    let mut previous_was_text = false;
    for block in blocks {
        match block {
            Doc::Text(..) => {
                let Some((_, content)) = texts.next() else {
                    continue;
                };
                if previous_was_text {
                    b.page_break();
                }
                for ev in Parser::new_ext(content, markdown_options()) {
                    b.handle(ev);
                }
                b.flush_text_block();
                previous_was_text = true;
            }
            Doc::Image(path, _) => {
                // Images flow with the text around them: no page breaks.
                let pic = plan
                    .static_bytes(path)
                    .ok()
                    .and_then(|st| picture(&st.bytes));
                match pic {
                    Some(pic) => b.push_paragraph(
                        Paragraph::new()
                            .align(AlignmentType::Center)
                            .add_run(Run::new().add_image(pic)),
                    ),
                    None => {
                        warnings.push(ExportWarning::ImageNotEmbedded { path: path.clone() });
                        let name = path.file_name();
                        b.push_paragraph(Paragraph::new().add_run(Run::new().add_text(name)));
                    }
                }
                previous_was_text = false;
            }
        }
    }

    let ids = std::mem::take(&mut b.decimal_ids);
    let mut docx = b.docx;
    for id in ids {
        docx = docx.add_numbering(Numbering::new(id, DECIMAL_ABSTRACT));
    }
    let mut buf = Cursor::new(Vec::new());
    docx.build()
        .pack(&mut buf)
        .map_err(|e| MosaicError::Export {
            reason: format!("could not build DOCX: {e}"),
        })?;
    Ok(buf.into_inner())
}
