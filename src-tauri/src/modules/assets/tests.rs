use super::*;
use crate::modules::paths::ProjectPath;

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn two_frame_gif() -> Vec<u8> {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, Rgba, RgbaImage};
    let mut buf = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut buf);
        let red = RgbaImage::from_pixel(4, 3, Rgba([255, 0, 0, 255]));
        let blue = RgbaImage::from_pixel(4, 3, Rgba([0, 0, 255, 255]));
        enc.encode_frame(Frame::from_parts(
            red,
            0,
            0,
            Delay::from_numer_denom_ms(100, 1),
        ))
        .expect("f1");
        enc.encode_frame(Frame::from_parts(
            blue,
            0,
            0,
            Delay::from_numer_denom_ms(100, 1),
        ))
        .expect("f2");
    }
    buf
}

#[test]
fn kinds_by_extension_and_signature() {
    assert_eq!(ImageKind::from_extension("PNG"), Some(ImageKind::Png));
    assert_eq!(ImageKind::from_extension("jpeg"), Some(ImageKind::Jpeg));
    assert_eq!(ImageKind::from_extension("svg"), None);
    assert!(is_image_path(&p("a/b.WebP")));
    assert!(!is_image_path(&p("a/b.md")));
    assert_eq!(
        ImageKind::sniff(b"\x89PNG\r\n\x1a\nxx"),
        Some(ImageKind::Png)
    );
    assert_eq!(
        ImageKind::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]),
        Some(ImageKind::Jpeg)
    );
    assert_eq!(
        ImageKind::sniff(b"RIFF\0\0\0\0WEBPVP8 "),
        Some(ImageKind::Webp)
    );
    assert_eq!(ImageKind::sniff(b"GIF89a.."), Some(ImageKind::Gif));
    assert_eq!(ImageKind::sniff(b"<svg>"), None);
}

#[test]
fn a_gif_becomes_a_static_png_of_its_first_frame() {
    let gif = two_frame_gif();
    assert_eq!(ImageKind::sniff(&gif), Some(ImageKind::Gif));
    let st = to_static(gif).expect("static");
    assert_eq!(st.kind, ImageKind::Png);
    assert_eq!(ImageKind::sniff(&st.bytes), Some(ImageKind::Png));
    let img = image::load_from_memory(&st.bytes)
        .expect("decode")
        .to_rgba8();
    assert_eq!((img.width(), img.height()), (4, 3));
    assert_eq!(
        img.get_pixel(0, 0).0,
        [255, 0, 0, 255],
        "first frame, not the last"
    );
}

#[test]
fn static_formats_pass_through_and_garbage_is_rejected() {
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
    assert_eq!(to_static(png.clone()).expect("png").bytes, png);
    assert!(to_static(b"not an image".to_vec()).is_err());
    assert!(
        to_static(b"GIF89a-truncated".to_vec()).is_err(),
        "corrupt GIF"
    );
}

#[test]
fn names_are_valid_deterministic_and_collision_free() {
    assert_eq!(sanitize_stem("My Photo (1)"), "My-Photo-1");
    assert_eq!(sanitize_stem("   "), "image");
    assert_eq!(sanitize_stem("CON"), "image-CON");
    assert_eq!(alt_text("example-image"), "Example image");
    assert_eq!(alt_text("a_b-c"), "A b c");
    assert_eq!(escape_alt("a [b] *c*"), "a \\[b\\] \\*c\\*");
    assert_eq!(encode_href("my image é.png"), "my%20image%20%C3%A9.png");
    let mut n = NameAllocator::new();
    assert_eq!(n.allocate("pic", "png"), "pic.png");
    assert_eq!(n.allocate("pic", "png"), "pic-2.png");
    assert_eq!(n.allocate("PIC", "png"), "PIC-3.png", "case-insensitive");
    n.reserve("x.png");
    assert_eq!(n.allocate("x", "png"), "x-2.png");
}

fn dests(src: &str) -> Vec<String> {
    scan_image_refs(src).into_iter().map(|r| r.dest).collect()
}

fn rewrite(src: &str, to: &str) -> String {
    let edits = scan_image_refs(src)
        .into_iter()
        .filter_map(|r| r.span.map(|s| (s, to.to_string())))
        .collect();
    apply_edits(src, edits)
}

#[test]
fn scans_inline_reference_and_html_images() {
    let src = "a ![one](img/a.png \"t\") b\n\n![two][r]\n\n[r]: ../b.jpg \"T\"\n\n<img src=\"c.webp\" alt=x>\n";
    assert_eq!(dests(src), ["img/a.png", "../b.jpg", "c.webp"]);
    assert!(scan_image_refs(src).iter().all(|r| r.span.is_some()));
}

#[test]
fn code_is_not_an_image() {
    let src = "`![x](a.png)`\n\n```\n![y](b.png)\n```\n\n    ![z](c.png)\n";
    assert!(dests(src).is_empty());
}

#[test]
fn rewriting_replaces_only_the_destination() {
    assert_eq!(rewrite("![a](x/y.png)", "N.png"), "![a](N.png)");
    assert_eq!(
        rewrite("![](x.png \"title\")", "N.png"),
        "![](N.png \"title\")"
    );
    assert_eq!(rewrite("![a *b*](x.png)", "N.png"), "![a *b*](N.png)");
    assert_eq!(rewrite("![a \\] b](x.png)", "N.png"), "![a \\] b](N.png)");
    assert_eq!(rewrite("![a](<my pic.png>)", "N.png"), "![a](<N.png>)");
    assert_eq!(rewrite("![a](p(1).png)", "N.png"), "![a](N.png)");
    assert_eq!(
        rewrite("![a][r]\n\n[r]: <a b.png> \"t\"\n", "N.png"),
        "![a][r]\n\n[r]: <N.png> \"t\"\n"
    );
    assert_eq!(
        rewrite("<p><img class=x src='a.png'></p>", "N.png"),
        "<p><img class=x src='N.png'></p>"
    );
    assert_eq!(
        rewrite("![a][r] ![b][r]\n\n[r]: x.png\n", "N.png"),
        "![a][r] ![b][r]\n\n[r]: N.png\n"
    );
    let untouched = "text [link](x.png) and ![a](http://h/x.png)";
    assert_eq!(
        rewrite(untouched, "N.png").matches("N.png").count(),
        1,
        "links are not images"
    );
}

#[test]
fn classification_keeps_external_references_intact() {
    for ext in [
        "http://x/a.png",
        "https://x/a.png",
        "data:image/png;base64,AA",
        "file:///a.png",
        "//cdn/x.png",
        "#frag",
        "mailto:a@b",
    ] {
        assert_eq!(classify(ext), RefTarget::External, "{ext}");
    }
    assert_eq!(
        classify("img/a%20b.png?raw=1#x"),
        RefTarget::Local("img/a b.png".into())
    );
    assert_eq!(
        classify("C:\\pics\\a.png"),
        RefTarget::Local("C:\\pics\\a.png".into())
    );
}

#[test]
fn project_resolution_is_relative_to_the_document() {
    assert_eq!(
        resolve_in_project(&p("book/ch1"), "pic.png"),
        Some(p("book/ch1/pic.png"))
    );
    assert_eq!(
        resolve_in_project(&p("book/ch1"), "../shared/pic.png"),
        Some(p("book/shared/pic.png"))
    );
    assert_eq!(
        resolve_in_project(&p("book/ch1"), "/top.png"),
        Some(p("top.png"))
    );
    assert_eq!(
        resolve_in_project(&ProjectPath::root(), "./a/b.png"),
        Some(p("a/b.png"))
    );
    assert_eq!(resolve_in_project(&p("a"), "../../escape.png"), None);
}

#[test]
fn edits_dedupe_and_skip_overlaps() {
    let out = apply_edits(
        "abcdef",
        vec![
            (1..3, "X".into()),
            (1..3, "X".into()),
            (2..4, "Y".into()),
            (4..5, "Z".into()),
        ],
    );
    assert_eq!(out, "aXdZf");
}
