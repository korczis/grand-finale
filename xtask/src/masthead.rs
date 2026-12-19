//! The picture of a page's head (rule project.masthead-picture-fills-its-edge, drawn by
//! site/templates/gf/parts/masthead.html). Every page says whether its head shows one: `masthead`
//! is a field of every generated page, so a new kind of page cannot leave it out, and a page model
//! whose head shows a picture implements [`Masthead`]. Its size is read from the file
//! ([`measure`]), never typed. The front matter carries it as `extra.masthead`, which
//! site/front-matter.schema.json checks and tests/e2e/masthead.spec.mjs measures in a browser.

use serde::Serialize;
use std::path::Path;

/// Where a crop keeps a picture: around its middle, or on its right side, where a drawn scene's
/// story ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Focus {
    Center,
    Right,
}

/// The picture a page's head shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// The file, under site/static.
    pub src: String,
    /// Its twin for the dark scheme, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
    /// The size the file states, which the browser reserves before the file arrives: 0 until
    /// [`measure`] reads it, and the schema refuses a page that still carries 0.
    pub width: u32,
    pub height: u32,
    pub focus: Focus,
    /// The first thing a reader sees: it loads at once rather than when it comes near.
    pub first: bool,
}

impl Picture {
    /// A picture whose size [`measure`] reads from its file.
    pub fn new(src: String, dark: Option<String>, focus: Focus, first: bool) -> Self {
        Picture {
            src,
            dark,
            width: 0,
            height: 0,
            focus,
            first,
        }
    }
}

/// A page model whose head shows a picture.
pub trait Masthead {
    /// The picture of this page's head.
    fn masthead(&self) -> Picture;
}

/// The drawn scene of an audience (`gen/audience-<motif>.svg`, a twin for the dark scheme), which
/// a simulation of that audience's story shows in its head. Its story runs left to right, so a
/// crop keeps its right side.
pub(super) struct Scene<'a>(pub(super) &'a super::Audience);

impl Masthead for Scene<'_> {
    fn masthead(&self) -> Picture {
        Picture::new(
            format!("gen/audience-{}.svg", self.0.motif),
            Some(format!("gen/audience-{}-dark.svg", self.0.motif)),
            Focus::Right,
            false,
        )
    }
}

/// Reads a picture's size from its file, and says what is wrong: a file that is not under
/// site/static, one whose size cannot be read, or a dark twin of another size than its picture
/// (the scheme would move the text).
pub fn measure(root: &Path, p: &mut Picture) -> Vec<String> {
    let mut out = Vec::new();
    let mut sizes = Vec::new();
    for file in std::iter::once(&p.src).chain(p.dark.iter()) {
        match std::fs::read(root.join("site/static").join(file)) {
            Err(_) => out.push(format!("masthead: {file} is not under site/static")),
            Ok(bytes) => match size(file, &bytes) {
                Some(found) => sizes.push((file, found)),
                None => out.push(format!("masthead: the size of {file} cannot be read")),
            },
        }
    }
    if let [(_, (w, h)), (dark, (dw, dh))] = sizes[..] {
        if (w, h) != (dw, dh) {
            out.push(format!(
                "masthead: {dark} is {dw}x{dh}, its picture {w}x{h}"
            ));
        }
    }
    if let (true, Some((_, (w, h)))) = (out.is_empty(), sizes.first()) {
        (p.width, p.height) = (*w, *h);
    }
    out
}

/// The width and height a picture states: an SVG's width and height attributes, a PNG's header, or
/// a WebP's (lossy, lossless or extended).
pub fn size(file: &str, bytes: &[u8]) -> Option<(u32, u32)> {
    let le16 = |i: usize| u32::from(bytes[i]) | u32::from(bytes[i + 1]) << 8;
    let le24 = |i: usize| le16(i) | u32::from(bytes[i + 2]) << 16;
    if file.ends_with(".svg") {
        let text = std::str::from_utf8(bytes).ok()?;
        let tag = &text[text.find("<svg")?..];
        let tag = &tag[..tag.find('>')?];
        let attr = |name: &str| -> Option<u32> {
            let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
            tag[at..].split('"').next()?.parse().ok()
        };
        return Some((attr("width")?, attr("height")?));
    }
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let be =
            |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        return Some((be(16), be(20)));
    }
    if bytes.len() < 30 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    match &bytes[12..16] {
        b"VP8 " => Some((le16(26) & 0x3fff, le16(28) & 0x3fff)),
        b"VP8L" => {
            let bits = le16(21) | le16(23) << 16;
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8X" => Some((le24(24) + 1, le24(27) + 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WebP header of the given chunk, holding a picture of 768 x 480.
    fn webp(chunk: &[u8; 4]) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
        b.extend_from_slice(chunk);
        b.resize(30, 0);
        match chunk {
            b"VP8 " => {
                b[26..28].copy_from_slice(&768u16.to_le_bytes());
                b[28..30].copy_from_slice(&480u16.to_le_bytes());
            }
            b"VP8L" => {
                let bits: u32 = 767 | 479 << 14;
                b[21..25].copy_from_slice(&bits.to_le_bytes());
            }
            _ => {
                b[24..27].copy_from_slice(&767u32.to_le_bytes()[..3]);
                b[27..30].copy_from_slice(&479u32.to_le_bytes()[..3]);
            }
        }
        b
    }

    #[test]
    fn every_kind_of_picture_states_its_size() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 400" width="640" height="400">"#;
        assert_eq!(size("a.svg", svg), Some((640, 400)));
        assert_eq!(
            size("a.svg", b"<svg viewBox=\"0 0 1 1\">"),
            None,
            "no width"
        );
        assert_eq!(size("a.svg", &[0xff, 0xfe]), None, "not text");
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&1200u32.to_be_bytes());
        png.extend_from_slice(&630u32.to_be_bytes());
        assert_eq!(size("a.png", &png), Some((1200, 630)));
        for chunk in [b"VP8 ", b"VP8L", b"VP8X"] {
            assert_eq!(size("a.webp", &webp(chunk)), Some((768, 480)), "{chunk:?}");
        }
        assert_eq!(size("a.webp", &webp(b"ALPH")), None, "an unknown chunk");
        assert_eq!(size("a.webp", b"RIFF"), None, "too short");
        assert_eq!(
            size("a.jpg", &[0xff, 0xd8, 0xff]),
            None,
            "not a picture the site uses"
        );
    }

    #[test]
    fn the_size_comes_from_the_file_and_a_bad_file_is_refused() {
        let root = std::env::temp_dir().join(format!("gf-masthead-{}", std::process::id()));
        let dir = root.join("site/static/img");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.webp"), webp(b"VP8 ")).unwrap();
        std::fs::write(dir.join("a-dark.webp"), webp(b"VP8L")).unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400">"#;
        std::fs::write(dir.join("b-dark.svg"), svg).unwrap();
        std::fs::write(dir.join("c.webp"), b"RIFF").unwrap();
        let p = |src: &str, dark: Option<&str>| {
            Picture::new(src.into(), dark.map(Into::into), Focus::Center, true)
        };
        let mut a = p("img/a.webp", Some("img/a-dark.webp"));
        assert!(measure(&root, &mut a).is_empty());
        assert_eq!((a.width, a.height), (768, 480));
        assert_eq!(
            serde_json::to_value(&a).unwrap(),
            serde_json::json!({"src": "img/a.webp", "dark": "img/a-dark.webp", "width": 768,
                               "height": 480, "focus": "center", "first": true})
        );
        let refused = |mut q: Picture| {
            let found = measure(&root, &mut q);
            assert_eq!(
                (q.width, q.height),
                (0, 0),
                "a refused picture keeps no size"
            );
            found
        };
        assert_eq!(
            refused(p("img/a.webp", Some("img/b-dark.svg"))),
            ["masthead: img/b-dark.svg is 640x400, its picture 768x480"]
        );
        assert_eq!(
            refused(p("img/c.webp", Some("img/x-dark.webp"))),
            [
                "masthead: the size of img/c.webp cannot be read",
                "masthead: img/x-dark.webp is not under site/static"
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
