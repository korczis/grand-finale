//! Synthetic portraits for the audience social cards: one painted person per audience, drawn as
//! layered vector shapes with soft blurred light and shadow (head, face, hair strands, clothing
//! folds, an accessory) plus a badge that names the audience's deciding moment. Every person is
//! invented; none depicts a real individual. The drawing is deterministic: a seeded generator
//! places the hair strands, so the same registry always yields the same bytes.

use std::fmt::Write as _;

macro_rules! w {
    ($s:expr, $($t:tt)*) => {
        let _ = writeln!($s, $($t)*);
    };
}

/// Who stands on an audience's card.
pub struct Persona {
    pub skin: &'static str,
    pub hair: &'static str,
    pub eyes: &'static str,
    pub hair_style: Hair,
    pub cloth: &'static str,
    pub wear: Wear,
    pub extra: Extra,
    pub badge: Badge,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hair {
    Short,
    Long,
    /// A bob: ends at the jaw, with a fringe.
    Bob,
    Bun,
    Curly,
    Hooded,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wear {
    Cardigan,
    Sweater,
    Jacket,
    Parka,
    Leathers,
    Hoodie,
    Scarf,
    Shirt,
    /// An open collar and lapels over a shirt: an overshirt, a mountain or a waxed jacket.
    Coat,
    /// Lapels over a light blouse.
    Blazer,
    /// A linen apron with straps over a shirt.
    Apron,
    /// A winter coat with a navy scarf.
    CoatScarf,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    None,
    Glasses,
    Beard,
    /// A short beard and glasses.
    Scholar,
    /// The straps of a backpack.
    Straps,
    Headset,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Badge {
    Letter,
    Confirm,
    Clock,
    NoSignal,
    Lock,
    Partition,
    Terminal,
    Branch,
    /// A book of the workshop.
    Book,
    /// A measuring station that sends by itself.
    Station,
    /// A refused stamp: a reply that is not hers.
    Refused,
    /// Ridges and a path.
    Ridge,
    /// A lit street lamp.
    Lamp,
}

/// White hair; the brows are drawn darker, or they would vanish on a light face.
const WHITE_HAIR: &str = "#dedbd5";

/// The person of an audience motif (`registry/audiences.toml` `motif`).
pub fn persona(motif: &str) -> Result<Persona, String> {
    use {Badge as B, Extra as E, Hair as H, Wear as W};
    let p = |skin, hair, eyes, hair_style, cloth, wear, extra, badge| Persona {
        skin,
        hair,
        eyes,
        hair_style,
        cloth,
        wear,
        extra,
        badge,
    };
    Ok(match motif {
        "archive" => p(
            "#efc3a0",
            "#b9b7b4",
            "#5b7896",
            H::Short,
            "#7c4a2d",
            W::Cardigan,
            E::Glasses,
            B::Letter,
        ),
        "friend" => p(
            "#c68b62",
            "#2b1d16",
            "#5a3a22",
            H::Long,
            "#0f766e",
            W::Sweater,
            E::None,
            B::Confirm,
        ),
        "away" => p(
            "#f0c7a6",
            "#8a4b25",
            "#4b6b4f",
            H::Long,
            "#b45309",
            W::Parka,
            E::None,
            B::Confirm,
        ),
        "ride" => p(
            "#e8b48f",
            "#5a3a1e",
            "#3f5f7a",
            H::Short,
            "#27324a",
            W::Leathers,
            E::None,
            B::Clock,
        ),
        "outage" => p(
            "#e3ad86",
            "#3b2a20",
            "#6b5a2e",
            H::Short,
            "#4d5a2a",
            W::Jacket,
            E::Beard,
            B::NoSignal,
        ),
        "bundle" => p(
            "#a86b45",
            "#1c1917",
            "#3b2416",
            H::Hooded,
            "#1f2937",
            W::Hoodie,
            E::None,
            B::Lock,
        ),
        "partition" => p(
            "#8d5a3b",
            "#16110e",
            "#2e1c12",
            H::Curly,
            "#92400e",
            W::Scarf,
            E::None,
            B::Partition,
        ),
        "nodes" => p(
            "#f1cfb4",
            "#6b3f22",
            "#3f6f5a",
            H::Bun,
            "#1d4ed8",
            W::Shirt,
            E::Headset,
            B::Terminal,
        ),
        "successor" => p(
            "#c99a74",
            "#17120f",
            "#3b2416",
            H::Curly,
            "#2f4a3a",
            W::Coat,
            E::None,
            B::Branch,
        ),
        "steady" => p(
            "#f0cdb2",
            WHITE_HAIR,
            "#5b7896",
            H::Short,
            "#1e3a5f",
            W::Cardigan,
            E::None,
            B::Confirm,
        ),
        "workshop" => p(
            "#7a4b30",
            "#4b4643",
            "#2e1c12",
            H::Short,
            "#3b6ea5",
            W::Apron,
            E::None,
            B::Book,
        ),
        "station" => p(
            "#b07b52",
            "#1a1512",
            "#3b2416",
            H::Short,
            "#5b5a35",
            W::Coat,
            E::Scholar,
            B::Station,
        ),
        "forgery" => p(
            "#cf9a72",
            "#2a1a13",
            "#4a2f1c",
            H::Long,
            "#1b2a4a",
            W::Blazer,
            E::None,
            B::Refused,
        ),
        "ridge" => p(
            "#f2c9ab",
            "#8a3f1d",
            "#4f7a5c",
            H::Bun,
            "#22406b",
            W::Coat,
            E::Straps,
            B::Ridge,
        ),
        "lamplight" => p(
            "#f0c8a2",
            "#12100f",
            "#2e1c12",
            H::Bob,
            "#b98a56",
            W::CoatScarf,
            E::None,
            B::Lamp,
        ),
        // The roles of the guide (registry/catalog/people.toml), keyed by entry id.
        "principal" => p(
            "#e8b896",
            "#4a3426",
            "#5b7896",
            H::Bun,
            "#be185d",
            W::Sweater,
            E::None,
            B::Confirm,
        ),
        "trusted-friend" => p(
            "#c68b62",
            "#1c1917",
            "#3b2416",
            H::Short,
            "#0e7490",
            W::Sweater,
            E::Glasses,
            B::Confirm,
        ),
        "coordinator" => p(
            "#f1cfb4",
            "#9ca3af",
            "#4b6a88",
            H::Short,
            "#334155",
            W::Shirt,
            E::Headset,
            B::Partition,
        ),
        "recipient" => p(
            "#8d5a3b",
            "#16110e",
            "#2e1c12",
            H::Long,
            "#7c3aed",
            W::Sweater,
            E::None,
            B::Letter,
        ),
        "independent-witness" => p(
            "#e3ad86",
            "#6b3f22",
            "#6b5a2e",
            H::Curly,
            "#15803d",
            W::Cardigan,
            E::Glasses,
            B::Confirm,
        ),
        "operator" => p(
            "#a86b45",
            "#1c1917",
            "#3b2416",
            H::Short,
            "#1e293b",
            W::Hoodie,
            E::Beard,
            B::Terminal,
        ),
        "adversary" => p(
            "#d4a07a",
            "#27272a",
            "#3f3f46",
            H::Hooded,
            "#3f3f46",
            W::Hoodie,
            E::None,
            B::Lock,
        ),
        other => {
            return Err(format!(
                "no persona for motif '{other}' (xtask/src/portrait.rs)"
            ))
        }
    })
}

/// A colour scaled toward black (`f` < 1) or white (`f` > 1).
fn shade(hex: &str, f: f64) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let ch = |c: u32| -> u32 {
        let c = c as f64;
        let out = if f <= 1.0 {
            c * f
        } else {
            c + (255.0 - c) * (f - 1.0)
        };
        out.round().clamp(0.0, 255.0) as u32
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        ch(v >> 16 & 255),
        ch(v >> 8 & 255),
        ch(v & 255)
    )
}

/// The colour `t` of the way from `a` to `b`.
fn mix(a: &str, b: &str, t: f64) -> String {
    let p = |h: &str| u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0);
    let (a, b) = (p(a), p(b));
    let c = |sh: u32| {
        let (x, y) = ((a >> sh & 255) as f64, (b >> sh & 255) as f64);
        (x + (y - x) * t).round() as u32
    };
    format!("#{:02x}{:02x}{:02x}", c(16), c(8), c(0))
}

/// A small deterministic generator for strand placement.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

const HEAD: &str = "M220 160 C266 160 298 194 300 250 C302 292 294 320 280 344 \
C264 370 244 384 220 386 C196 384 176 370 160 344 C146 320 138 292 140 250 \
C142 194 174 160 220 160 Z";
const NECK: &str = "M180 336 C182 384 178 418 168 446 L272 446 C262 418 258 384 260 336 Z";

/// Hair strands fanned from the crown, clipped to the hair shape `clip`.
fn strands(s: &mut String, p: &Persona, clip: &str, reach: f64, n: usize) {
    let mut r = Rng(p
        .skin
        .bytes()
        .chain(p.hair.bytes())
        .fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
    let (hi, lo) = (shade(p.hair, 1.45), shade(p.hair, 0.6));
    w!(
        s,
        "<g clip-path=\"url(#{clip})\" fill=\"none\" stroke-linecap=\"round\">"
    );
    for i in 0..n {
        let t = r.next() * 2.0 - 1.0;
        let (x0, y0) = (220.0 + t * 26.0, 150.0 + r.next() * 14.0);
        let (cx, cy) = (220.0 + t * 96.0, 150.0 + r.next() * 20.0);
        let (x1, y1) = (
            220.0 + t * 118.0 + (r.next() - 0.5) * 16.0,
            220.0 + t.abs() * reach + r.next() * 40.0,
        );
        let col = if i % 3 == 0 { &hi } else { &lo };
        let op = 0.12 + r.next() * 0.22;
        let wd = 0.8 + r.next() * 1.4;
        w!(s, "<path d=\"M{x0:.1} {y0:.1} Q{cx:.1} {cy:.1} {x1:.1} {y1:.1}\" stroke=\"{col}\" stroke-width=\"{wd:.1}\" opacity=\"{op:.2}\"/>");
    }
    s.push_str("</g>\n");
}

/// The people a page is for, in the 440x630 box at (`x`, 0) of a card: one portrait as `draw`
/// gives it, or a group of two or three, the first standing in front with its badge and the
/// others behind it, smaller and dimmed like a group photograph. Each portrait's ids carry their
/// own prefix (`g0p`, `g1p`, ...), so several portraits share one SVG without colliding.
pub fn group(s: &mut String, people: &[&Persona], x: f64) {
    // (scale, left, top, dim) of each place, front first.
    let places: &[(f64, f64, f64, f64)] = match people.len() {
        0 => &[],
        1 => &[(1.0, 0.0, 0.0, 0.0)],
        2 => &[(0.84, -40.0, 101.0, 0.0), (0.62, 170.0, 150.0, 0.38)],
        _ => &[
            (0.82, 34.0, 113.0, 0.0),
            (0.6, -90.0, 162.0, 0.4),
            (0.6, 230.0, 162.0, 0.4),
        ],
    };
    // Those behind are painted first, so the one in front covers them.
    for (i, (p, &(k, dx, dy, dim))) in people.iter().zip(places).enumerate().rev() {
        if k == 1.0 {
            paint(s, p, x, true);
            continue;
        }
        let mut one = String::new();
        paint(&mut one, p, 0.0, i == 0);
        let ns = format!("g{i}p");
        let one = one
            .replace("id=\"p", &format!("id=\"{ns}"))
            .replace("url(#p", &format!("url(#{ns}"));
        let slope = 1.0 - dim;
        w!(
            s,
            "<g transform=\"translate({:.1} {dy:.1}) scale({k})\">",
            x + dx
        );
        if dim > 0.0 {
            w!(s, "<filter id=\"{ns}dim\"><feComponentTransfer><feFuncR type=\"linear\" slope=\"{slope:.2}\"/><feFuncG type=\"linear\" slope=\"{slope:.2}\"/><feFuncB type=\"linear\" slope=\"{slope:.2}\" intercept=\"0.04\"/></feComponentTransfer></filter>");
            w!(s, "<g filter=\"url(#{ns}dim)\">");
        } else {
            s.push_str("<g>");
        }
        s.push_str(&one);
        s.push_str("</g></g>\n");
    }
}

/// One portrait; `with_badge` marks the person in front, who carries the badge and the glow.
fn paint(s: &mut String, p: &Persona, x: f64, with_badge: bool) {
    let skin = p.skin;
    let (skin_lo, skin_lo2, skin_hi) = (shade(skin, 0.82), shade(skin, 0.66), shade(skin, 1.18));
    let (cloth_hi, cloth_lo) = (shade(p.cloth, 1.3), shade(p.cloth, 0.62));
    let (hair_hi, hair) = (shade(p.hair, 1.3), p.hair);
    let lip = mix(skin, "#a8404c", 0.45);
    let (lip_dk, lip_hi) = (shade(&lip, 0.72), shade(&lip, 1.25));
    let eye_hi = shade(p.eyes, 1.6);
    w!(s, "<defs>\
<filter id=\"pb1\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"1.2\"/></filter>\
<filter id=\"pb3\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"3\"/></filter>\
<filter id=\"pb8\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"8\"/></filter>\
<filter id=\"pb24\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"24\"/></filter>\
<radialGradient id=\"pglow\" cx=\"0.5\" cy=\"0.45\" r=\"0.5\"><stop offset=\"0\" stop-color=\"#60a5fa\" stop-opacity=\"0.42\"/><stop offset=\"1\" stop-color=\"#60a5fa\" stop-opacity=\"0\"/></radialGradient>\
<linearGradient id=\"pskin\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0.3\"><stop offset=\"0\" stop-color=\"{skin_hi}\"/><stop offset=\"0.55\" stop-color=\"{skin}\"/><stop offset=\"1\" stop-color=\"{skin_lo}\"/></linearGradient>\
<linearGradient id=\"pneck\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{skin_lo2}\"/><stop offset=\"0.5\" stop-color=\"{skin_lo}\"/><stop offset=\"1\" stop-color=\"{skin}\"/></linearGradient>\
<linearGradient id=\"pcloth\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"{cloth_hi}\"/><stop offset=\"1\" stop-color=\"{cloth_lo}\"/></linearGradient>\
<linearGradient id=\"phair\" x1=\"0.2\" y1=\"0\" x2=\"0.8\" y2=\"1\"><stop offset=\"0\" stop-color=\"{hair_hi}\"/><stop offset=\"1\" stop-color=\"{hair}\"/></linearGradient>\
<radialGradient id=\"piris\" cx=\"0.45\" cy=\"0.55\" r=\"0.6\"><stop offset=\"0\" stop-color=\"{eye_hi}\"/><stop offset=\"1\" stop-color=\"{}\"/></radialGradient>\
<clipPath id=\"phead\"><path d=\"{HEAD}\"/></clipPath><clipPath id=\"pneckc\"><path d=\"{NECK}\"/></clipPath>\
</defs>", p.eyes);
    w!(s, "<g transform=\"translate({x} 0)\">");
    if with_badge {
        // The light behind the person in front; those behind stand in its glow.
        w!(
            s,
            "<circle cx=\"220\" cy=\"290\" r=\"250\" fill=\"url(#pglow)\"/>"
        );
    }
    w!(s, "<ellipse cx=\"236\" cy=\"440\" rx=\"190\" ry=\"210\" fill=\"#000\" opacity=\"0.28\" filter=\"url(#pb24)\"/>");
    behind_head(s, p);
    torso(s, p, &cloth_hi);
    // Neck, its shadow under the jaw, ears.
    w!(s, "<path d=\"{NECK}\" fill=\"url(#pneck)\"/>");
    w!(s, "<ellipse cx=\"226\" cy=\"372\" rx=\"60\" ry=\"30\" fill=\"{skin_lo2}\" opacity=\"0.7\" clip-path=\"url(#pneckc)\" filter=\"url(#pb8)\"/>");
    w!(s, "<path d=\"M144 262 C126 250 118 276 123 294 C128 312 140 320 150 316 Z\" fill=\"{skin}\"/><path d=\"M140 274 C132 272 130 286 134 296\" fill=\"none\" stroke=\"{skin_lo2}\" stroke-width=\"3\" opacity=\"0.6\" filter=\"url(#pb1)\"/>");
    w!(s, "<path d=\"M296 262 C314 250 322 276 317 294 C312 312 300 320 290 316 Z\" fill=\"{skin_lo}\"/><path d=\"M300 274 C308 272 310 286 306 296\" fill=\"none\" stroke=\"{skin_lo2}\" stroke-width=\"3\" opacity=\"0.6\" filter=\"url(#pb1)\"/>");
    // Head with light from the upper left.
    w!(s, "<path d=\"{HEAD}\" fill=\"url(#pskin)\"/>");
    w!(s, "<g clip-path=\"url(#phead)\">\
<ellipse cx=\"304\" cy=\"282\" rx=\"48\" ry=\"140\" fill=\"{skin_lo2}\" opacity=\"0.55\" filter=\"url(#pb8)\"/>\
<ellipse cx=\"204\" cy=\"212\" rx=\"54\" ry=\"26\" fill=\"{skin_hi}\" opacity=\"0.6\" filter=\"url(#pb8)\"/>\
<ellipse cx=\"176\" cy=\"300\" rx=\"20\" ry=\"12\" fill=\"{skin_hi}\" opacity=\"0.45\" filter=\"url(#pb3)\"/>\
<ellipse cx=\"190\" cy=\"268\" rx=\"25\" ry=\"12\" fill=\"{skin_lo}\" opacity=\"0.55\" filter=\"url(#pb3)\"/>\
<ellipse cx=\"250\" cy=\"268\" rx=\"25\" ry=\"12\" fill=\"{skin_lo}\" opacity=\"0.6\" filter=\"url(#pb3)\"/>\
<path d=\"M230 274 C236 294 240 308 238 318 L228 318 C228 302 226 290 224 274 Z\" fill=\"{skin_lo2}\" opacity=\"0.45\" filter=\"url(#pb3)\"/>\
<ellipse cx=\"221\" cy=\"328\" rx=\"15\" ry=\"4\" fill=\"{skin_lo2}\" opacity=\"0.45\" filter=\"url(#pb1)\"/>\
<ellipse cx=\"220\" cy=\"334\" rx=\"4\" ry=\"5\" fill=\"{skin_lo}\" opacity=\"0.35\" filter=\"url(#pb1)\"/>\
<ellipse cx=\"220\" cy=\"366\" rx=\"16\" ry=\"5\" fill=\"{skin_lo2}\" opacity=\"0.4\" filter=\"url(#pb3)\"/>\
<ellipse cx=\"214\" cy=\"376\" rx=\"16\" ry=\"7\" fill=\"{skin_hi}\" opacity=\"0.35\" filter=\"url(#pb3)\"/>\
<ellipse cx=\"174\" cy=\"318\" rx=\"20\" ry=\"10\" fill=\"#d9475f\" opacity=\"0.1\" filter=\"url(#pb8)\"/>\
<ellipse cx=\"262\" cy=\"318\" rx=\"18\" ry=\"10\" fill=\"#d9475f\" opacity=\"0.08\" filter=\"url(#pb8)\"/>\
</g>");
    hair_front(s, p);
    face(s, p, &skin_lo, &skin_lo2, &skin_hi, &lip, &lip_dk, &lip_hi);
    if [Extra::Beard, Extra::Scholar].contains(&p.extra) {
        beard(s, p);
    }
    if p.hair_style == Hair::Hooded {
        // The hood's rim and its shadow keep the upper face partly hidden: anonymity, with respect.
        w!(s, "<ellipse cx=\"220\" cy=\"226\" rx=\"104\" ry=\"62\" fill=\"#000\" opacity=\"0.42\" clip-path=\"url(#phead)\" filter=\"url(#pb8)\"/>");
        w!(s, "<path d=\"M116 300 C108 196 166 150 222 150 C280 150 336 196 326 300 C318 236 286 196 222 192 C160 196 126 236 116 300 Z\" fill=\"{}\"/>", shade(p.cloth, 0.75));
        w!(s, "<path d=\"M122 290 C120 214 166 172 222 170 C278 172 322 214 320 290\" fill=\"none\" stroke=\"{}\" stroke-width=\"5\" opacity=\"0.8\" filter=\"url(#pb3)\"/>", shade(p.cloth, 0.45));
    }
    wear(s, p);
    accessory(s, p);
    if with_badge {
        badge(s, p.badge);
    }
    s.push_str("</g>\n");
}

/// Long hair falls behind the shoulders; a hood frames the head.
fn behind_head(s: &mut String, p: &Persona) {
    match p.hair_style {
        Hair::Long => {
            w!(s, "<clipPath id=\"pback\"><path d=\"M126 250 C110 160 178 134 222 134 C282 134 336 164 318 250 C326 330 346 410 338 480 L102 480 C94 410 116 330 126 250 Z\"/></clipPath>");
            w!(s, "<path d=\"M126 250 C110 160 178 134 222 134 C282 134 336 164 318 250 C326 330 346 410 338 480 L102 480 C94 410 116 330 126 250 Z\" fill=\"url(#phair)\"/>");
            strands(s, p, "pback", 300.0, 120);
        }
        Hair::Bob => {
            let d = "M128 250 C114 166 176 138 222 138 C276 138 330 166 316 250 C322 300 326 336 320 362 C306 376 286 372 280 350 L160 350 C154 372 134 376 122 362 C116 336 122 300 128 250 Z";
            w!(
                s,
                "<clipPath id=\"pback\"><path d=\"{d}\"/></clipPath><path d=\"{d}\" fill=\"url(#phair)\"/>"
            );
            strands(s, p, "pback", 160.0, 90);
        }
        Hair::Hooded => {
            w!(s, "<path d=\"M92 304 C80 168 158 114 222 114 C294 114 364 168 350 304 C346 386 322 444 300 474 L140 474 C116 444 96 386 92 304 Z\" fill=\"url(#pcloth)\"/>");
            w!(s, "<path d=\"M110 230 C130 170 170 140 210 132 M330 240 C318 190 290 150 250 136\" fill=\"none\" stroke=\"{}\" stroke-width=\"8\" opacity=\"0.35\" filter=\"url(#pb3)\"/>", shade(p.cloth, 0.5));
        }
        _ => {}
    }
}

/// Shoulders and chest with soft folds.
fn torso(s: &mut String, p: &Persona, cloth_hi: &str) {
    let fold = shade(p.cloth, 0.55);
    w!(s, "<path d=\"M0 630 C6 528 64 458 164 438 L276 438 C376 458 434 528 440 630 Z\" fill=\"url(#pcloth)\"/>");
    w!(s, "<path d=\"M96 600 C120 536 146 494 170 456 M346 600 C320 536 294 494 270 456\" fill=\"none\" stroke=\"{fold}\" stroke-width=\"12\" opacity=\"0.35\" filter=\"url(#pb8)\"/>");
    w!(s, "<ellipse cx=\"116\" cy=\"500\" rx=\"64\" ry=\"20\" fill=\"{cloth_hi}\" opacity=\"0.35\" filter=\"url(#pb8)\"/>");
}

/// Hair on top of the head, with strands and a soft sheen.
fn hair_front(s: &mut String, p: &Persona) {
    let top = match p.hair_style {
        Hair::Short => "M136 264 C126 186 172 146 222 146 C280 146 320 184 306 264 C300 232 290 214 272 206 C250 198 230 204 214 212 C196 220 170 214 156 228 C146 240 140 252 136 264 Z",
        Hair::Long => "M134 278 C124 190 170 148 222 148 C278 148 318 186 308 278 C302 236 288 212 266 200 C232 194 200 204 180 222 C160 240 144 258 134 278 Z",
        Hair::Bob => "M132 290 C122 190 170 146 222 146 C278 146 322 188 310 290 C308 262 304 240 296 226 C270 240 190 242 152 224 C142 240 136 262 132 290 Z",
        Hair::Bun => "M134 258 C128 184 176 154 222 154 C270 154 316 184 308 258 C298 222 272 204 222 200 C176 202 146 222 134 258 Z",
        Hair::Hooded => "M150 236 C160 200 190 186 222 186 C256 186 284 200 292 236 C270 220 246 214 222 214 C196 214 170 220 150 236 Z",
        Hair::Curly => {
            let mut r = Rng(42);
            let blobs = [
                (150.0, 222.0, 30.0), (176.0, 184.0, 34.0), (220.0, 168.0, 38.0),
                (264.0, 184.0, 34.0), (290.0, 222.0, 30.0), (140.0, 258.0, 20.0),
                (300.0, 258.0, 20.0), (204.0, 196.0, 28.0), (238.0, 196.0, 28.0),
                (196.0, 160.0, 26.0), (248.0, 160.0, 26.0),
            ];
            let disc = |(cx, cy, rad): (f64, f64, f64)| format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{rad}\"/>");
            let all: String = blobs.iter().copied().map(disc).collect();
            w!(s, "<g transform=\"translate(3 7)\" fill=\"#000\" opacity=\"0.3\" clip-path=\"url(#phead)\" filter=\"url(#pb3)\">{all}</g>");
            w!(s, "<clipPath id=\"pcurl\">{all}</clipPath>");
            w!(s, "<g fill=\"url(#phair)\" filter=\"url(#pb1)\">{all}</g>");
            // Coils: many small arcs, light on the upper left of each lock and dark below.
            w!(s, "<g clip-path=\"url(#pcurl)\" fill=\"none\" stroke-linecap=\"round\">");
            for _ in 0..420 {
                let (cx, cy, rad) = blobs[(r.next() * blobs.len() as f64) as usize % blobs.len()];
                let a = r.next() * std::f64::consts::TAU;
                let d = r.next().sqrt() * rad;
                let (x0, y0) = (cx + a.cos() * d, cy + a.sin() * d);
                let lit = a.sin() < -0.2 && a.cos() < 0.3;
                let col = if lit { shade(p.hair, 2.6) } else { shade(p.hair, 0.4) };
                let op = if lit { 0.22 } else { 0.35 };
                w!(s, "<path d=\"M{x0:.1} {y0:.1} a3 3 0 1 1 4 2\" stroke=\"{col}\" stroke-width=\"1.1\" opacity=\"{op}\"/>");
            }
            s.push_str("</g>\n");
            w!(s, "<ellipse cx=\"196\" cy=\"176\" rx=\"40\" ry=\"18\" fill=\"#fff\" opacity=\"0.08\" filter=\"url(#pb8)\"/>");
            return;
        }
    };
    w!(s, "<path d=\"{top}\" transform=\"translate(3 7)\" fill=\"#000\" opacity=\"0.28\" clip-path=\"url(#phead)\" filter=\"url(#pb3)\"/>");
    w!(s, "<clipPath id=\"ptop\"><path d=\"{top}\"/></clipPath>");
    w!(
        s,
        "<path d=\"{top}\" fill=\"url(#phair)\" filter=\"url(#pb1)\"/>"
    );
    if p.hair_style == Hair::Bun {
        w!(s, "<circle cx=\"222\" cy=\"140\" r=\"34\" fill=\"url(#phair)\"/><path d=\"M196 132 C210 116 236 116 248 132 M198 148 C212 158 236 158 248 146\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" opacity=\"0.4\"/>", shade(p.hair, 1.6));
    }
    if p.hair_style != Hair::Hooded {
        strands(s, p, "ptop", 70.0, 180);
    }
    w!(s, "<ellipse cx=\"196\" cy=\"176\" rx=\"46\" ry=\"14\" fill=\"#fff\" opacity=\"0.14\" clip-path=\"url(#ptop)\" filter=\"url(#pb8)\"/>");
}

/// Brows, eyes glancing toward the text, nose and mouth.
#[allow(clippy::too_many_arguments)]
fn face(
    s: &mut String,
    p: &Persona,
    lo: &str,
    lo2: &str,
    hi: &str,
    lip: &str,
    lip_dk: &str,
    lip_hi: &str,
) {
    let brow = if ["#b9b7b4", WHITE_HAIR].contains(&p.hair) {
        shade(p.hair, 0.62)
    } else {
        shade(p.hair, 0.95)
    };
    w!(s, "<g filter=\"url(#pb1)\" fill=\"{brow}\" opacity=\"0.92\"><path d=\"M166 254 C176 243 194 240 210 246 C198 247 182 249 168 258 Z\"/><path d=\"M230 246 C246 240 264 243 274 254 L272 258 C258 249 242 247 230 246 Z\"/></g>");
    for (i, cx) in [190.0_f64, 250.0].iter().enumerate() {
        let (l, r) = (cx - 15.0, cx + 15.0);
        let white = format!(
            "M{l} 271 C{a} 262 {b} 262 {r} 270 C{b} 278 {a} 279 {l} 271 Z",
            a = cx - 9.0,
            b = cx + 9.0
        );
        w!(s, "<clipPath id=\"pe{i}\"><path d=\"{white}\"/></clipPath>");
        w!(s, "<path d=\"{white}\" fill=\"#f3eee8\"/>");
        w!(s, "<g clip-path=\"url(#pe{i})\"><circle cx=\"{ix}\" cy=\"270\" r=\"7.6\" fill=\"url(#piris)\"/><circle cx=\"{ix}\" cy=\"270\" r=\"3.4\" fill=\"#120c08\"/><circle cx=\"{hx}\" cy=\"267.4\" r=\"1.9\" fill=\"#fff\" opacity=\"0.9\"/><path d=\"M{l} 268 C{a} 262 {b} 262 {r} 268\" fill=\"none\" stroke=\"#000\" stroke-width=\"5\" opacity=\"0.18\" filter=\"url(#pb1)\"/></g>",
            ix = cx - 2.5, hx = cx - 4.6, a = cx - 9.0, b = cx + 9.0);
        w!(s, "<path d=\"M{l0} 271 C{a} 260 {b} 260 {r0} 269\" fill=\"none\" stroke=\"#24160e\" stroke-width=\"2.6\" stroke-linecap=\"round\"/><path d=\"M{c0} 263 C{a2} 256 {b2} 256 {c1} 262\" fill=\"none\" stroke=\"{lo2}\" stroke-width=\"1.6\" opacity=\"0.7\"/><path d=\"M{d0} 276 C{a3} 280 {b3} 280 {d1} 274\" fill=\"none\" stroke=\"{lo}\" stroke-width=\"1.3\" opacity=\"0.7\"/>",
            l0 = cx - 16.0, r0 = cx + 16.0, a = cx - 9.0, b = cx + 9.0, c0 = cx - 13.0, c1 = cx + 14.0,
            a2 = cx - 6.0, b2 = cx + 8.0, d0 = cx - 12.0, d1 = cx + 13.0, a3 = cx - 5.0, b3 = cx + 6.0);
    }
    // Nose: bridge light, tip, wings and nostrils.
    w!(s, "<path d=\"M215 268 C213 286 213 300 215 310\" fill=\"none\" stroke=\"{hi}\" stroke-width=\"3\" opacity=\"0.5\" filter=\"url(#pb1)\"/><ellipse cx=\"219\" cy=\"313\" rx=\"9\" ry=\"7\" fill=\"{hi}\" opacity=\"0.3\" filter=\"url(#pb1)\"/>");
    w!(s, "<path d=\"M207 318 C203 312 207 305 212 305 M233 318 C237 312 233 305 228 305\" fill=\"none\" stroke=\"{lo2}\" stroke-width=\"2\" opacity=\"0.6\" filter=\"url(#pb1)\"/><ellipse cx=\"212\" cy=\"321\" rx=\"4\" ry=\"2.2\" fill=\"{lo2}\" opacity=\"0.85\"/><ellipse cx=\"228\" cy=\"321\" rx=\"4\" ry=\"2.2\" fill=\"{lo2}\" opacity=\"0.85\"/>");
    // Mouth: upper lip in shade, lower lip in light, a soft line between.
    w!(s, "<path d=\"M198 345 C206 340 214 338 220 341 C226 338 234 340 242 345 C232 346 226 347 220 347 C214 347 208 346 198 345 Z\" fill=\"{lip_dk}\"/>");
    w!(s, "<path d=\"M200 346 C208 348 232 348 240 346 C236 356 228 360 220 360 C212 360 204 356 200 346 Z\" fill=\"{lip}\"/><ellipse cx=\"222\" cy=\"352\" rx=\"7\" ry=\"2.4\" fill=\"{lip_hi}\" opacity=\"0.6\" filter=\"url(#pb1)\"/>");
    w!(s, "<path d=\"M198 345 C210 348 230 348 242 345\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\" stroke-linecap=\"round\"/>", shade(lip_dk, 0.7));
}

/// A trimmed beard and moustache, textured with short strokes.
fn beard(s: &mut String, p: &Persona) {
    let b = "M142 300 C146 352 178 386 220 388 C262 386 294 352 298 300 C288 332 266 336 250 336 C242 352 232 364 220 364 C208 364 198 352 190 336 C174 336 152 332 142 300 Z";
    w!(s, "<clipPath id=\"pbeard\"><path d=\"{b}\"/></clipPath><path d=\"{b}\" fill=\"url(#phair)\" opacity=\"0.95\" filter=\"url(#pb1)\"/>");
    let mut r = Rng(9);
    w!(s, "<g clip-path=\"url(#pbeard)\" stroke-linecap=\"round\">");
    for _ in 0..160 {
        let (x0, y0) = (140.0 + r.next() * 160.0, 300.0 + r.next() * 90.0);
        let dx = (x0 - 220.0) * 0.06;
        w!(s, "<path d=\"M{x0:.1} {y0:.1} l{dx:.1} 7\" stroke=\"{}\" stroke-width=\"1.4\" opacity=\"0.35\"/>", if r.next() > 0.5 { shade(p.hair, 1.7) } else { shade(p.hair, 0.5) });
    }
    s.push_str("</g>\n");
    w!(s, "<path d=\"M194 338 C204 330 214 331 220 334 C226 331 236 330 246 338 C236 343 226 341 220 340 C214 341 204 343 194 338 Z\" fill=\"url(#phair)\"/>");
}

/// Clothing details.
fn wear(s: &mut String, p: &Persona) {
    match p.wear {
        Wear::Cardigan => {
            w!(s, "<path d=\"M180 454 C196 482 208 512 220 560 C232 512 244 482 260 454\" fill=\"#e9dccd\"/><path d=\"M176 452 L220 562 L264 452\" fill=\"none\" stroke=\"{}\" stroke-width=\"12\" stroke-linejoin=\"round\"/><path d=\"M220 562 V630\" stroke=\"{}\" stroke-width=\"4\"/>", shade(p.cloth, 0.6), shade(p.cloth, 0.55));
            for y in [580.0, 612.0] {
                w!(s, "<circle cx=\"232\" cy=\"{y}\" r=\"5\" fill=\"#e7d8c9\"/><circle cx=\"231\" cy=\"{}\" r=\"2\" fill=\"#fff\" opacity=\"0.6\"/>", y - 1.5);
            }
        }
        Wear::Sweater => {
            w!(s, "<path d=\"M176 452 Q220 498 264 452\" fill=\"none\" stroke=\"{}\" stroke-width=\"16\" stroke-linecap=\"round\"/><path d=\"M180 462 Q220 500 260 462\" fill=\"none\" stroke=\"#000\" stroke-width=\"4\" opacity=\"0.15\" filter=\"url(#pb1)\"/>", shade(p.cloth, 0.78));
        }
        Wear::Jacket => {
            w!(s, "<path d=\"M182 454 L150 524 L200 566 Z M258 454 L290 524 L240 566 Z\" fill=\"{}\"/><path d=\"M200 566 L206 630 M240 566 L234 630\" stroke=\"{}\" stroke-width=\"6\"/>", shade(p.cloth, 0.85), shade(p.cloth, 0.55));
            w!(s, "<rect x=\"286\" y=\"542\" width=\"66\" height=\"34\" rx=\"5\" fill=\"#f8fafc\"/><text x=\"319\" y=\"565\" font-size=\"16\" font-weight=\"800\" fill=\"#1f2937\" text-anchor=\"middle\">PRESS</text>");
        }
        // A zipped mountain jacket under the straps of a backpack.
        Wear::Parka => {
            w!(s, "<path d=\"M172 450 Q220 486 268 450 L262 476 Q220 508 178 476 Z\" fill=\"{}\"/><path d=\"M220 494 V630\" stroke=\"{}\" stroke-width=\"5\"/><rect x=\"214\" y=\"500\" width=\"12\" height=\"18\" rx=\"4\" fill=\"#f8fafc\"/>", shade(p.cloth, 0.8), shade(p.cloth, 0.5));
            w!(s, "<path d=\"M128 462 C120 520 122 580 130 630 M312 462 C320 520 318 580 310 630\" fill=\"none\" stroke=\"#1d43b4\" stroke-width=\"26\"/><path d=\"M120 540 h22 M300 540 h22\" stroke=\"#dbe6ff\" stroke-width=\"6\" stroke-linecap=\"round\"/>");
        }
        // A motorcycle jacket: the collar closed to the side and a bright band across the chest.
        Wear::Leathers => {
            w!(s, "<path d=\"M170 448 Q220 486 270 448 L266 478 Q220 512 174 478 Z\" fill=\"{}\"/><path d=\"M250 486 L206 630\" stroke=\"#cbd5e1\" stroke-width=\"5\" stroke-linecap=\"round\" stroke-dasharray=\"3 5\"/><path d=\"M60 556 Q220 592 380 556 V580 Q220 616 60 580 Z\" fill=\"#f59e0b\"/><path d=\"M60 564 Q220 600 380 564\" fill=\"none\" stroke=\"#fde68a\" stroke-width=\"4\"/>", shade(p.cloth, 0.7));
        }
        Wear::Hoodie => {
            w!(s, "<path d=\"M196 472 C192 500 190 530 190 560 M244 472 C248 500 250 530 250 560\" fill=\"none\" stroke=\"#cbd5e1\" stroke-width=\"4\" stroke-linecap=\"round\"/><circle cx=\"190\" cy=\"564\" r=\"4\" fill=\"#e2e8f0\"/><circle cx=\"250\" cy=\"564\" r=\"4\" fill=\"#e2e8f0\"/>");
        }
        Wear::Scarf => {
            w!(s, "<path d=\"M156 444 Q220 490 284 444 Q298 472 276 492 Q220 518 164 492 Q142 472 156 444 Z\" fill=\"#d97706\"/><path d=\"M170 470 Q220 498 270 470\" fill=\"none\" stroke=\"#92400e\" stroke-width=\"4\" opacity=\"0.5\" filter=\"url(#pb1)\"/><path d=\"M250 488 L264 596 L238 600 L230 498 Z\" fill=\"#b45309\"/>");
        }
        Wear::Shirt => {
            w!(s, "<path d=\"M186 452 L220 500 L254 452 L238 444 L220 472 L202 444 Z\" fill=\"#f8fafc\"/><path d=\"M220 500 V630\" stroke=\"#000\" stroke-width=\"2\" opacity=\"0.15\"/>");
        }
        Wear::Coat => {
            lapels(s, p.cloth, "#d6d3cb");
            for y in [588.0, 618.0] {
                w!(
                    s,
                    "<circle cx=\"236\" cy=\"{y}\" r=\"4\" fill=\"{}\"/>",
                    shade(p.cloth, 0.45)
                );
            }
        }
        Wear::Blazer => lapels(s, p.cloth, "#f4f1ec"),
        Wear::Apron => {
            let (linen, seam) = ("#d9cbb2", "#a8977a");
            w!(s, "<path d=\"M186 452 L220 492 L254 452\" fill=\"none\" stroke=\"{}\" stroke-width=\"9\" stroke-linejoin=\"round\"/>", shade(p.cloth, 0.7));
            w!(s, "<path d=\"M150 452 L162 540 M290 452 L278 540\" stroke=\"{linen}\" stroke-width=\"15\"/><path d=\"M138 536 H302 L322 630 H118 Z\" fill=\"{linen}\"/><path d=\"M142 548 H298\" stroke=\"{seam}\" stroke-width=\"2.5\" stroke-dasharray=\"6 5\"/>");
        }
        Wear::CoatScarf => {
            lapels(s, p.cloth, "#1e2d4d");
            w!(s, "<path d=\"M158 440 Q220 482 282 440 Q296 470 274 490 Q220 514 166 490 Q144 470 158 440 Z\" fill=\"#1e2d4d\"/><path d=\"M172 466 Q220 494 268 466\" fill=\"none\" stroke=\"#0b1326\" stroke-width=\"4\" opacity=\"0.5\" filter=\"url(#pb1)\"/>");
        }
    }
}

/// Two lapels of `cloth` over a shirt front of the colour `under`.
fn lapels(s: &mut String, cloth: &str, under: &str) {
    let (lit, dark) = (shade(cloth, 0.86), shade(cloth, 0.5));
    w!(s, "<path d=\"M178 450 L220 590 L262 450 L240 440 L200 440 Z\" fill=\"{under}\"/><path d=\"M180 448 L146 512 L176 528 L164 546 L220 596 Z M260 448 L294 512 L264 528 L276 546 L220 596 Z\" fill=\"{lit}\" stroke=\"{dark}\" stroke-width=\"2\" stroke-linejoin=\"round\"/><path d=\"M220 596 V630\" stroke=\"{dark}\" stroke-width=\"4\"/>");
}

/// Glasses, a headset or the straps of a backpack.
fn accessory(s: &mut String, p: &Persona) {
    match p.extra {
        Extra::Glasses | Extra::Scholar => {
            w!(s, "<g fill=\"#cfe3ff\" fill-opacity=\"0.12\" stroke=\"#2b3440\" stroke-width=\"3\"><rect x=\"166\" y=\"256\" width=\"46\" height=\"34\" rx=\"11\"/><rect x=\"228\" y=\"256\" width=\"46\" height=\"34\" rx=\"11\"/></g><path d=\"M212 270 Q220 264 228 270 M166 268 L136 262 M274 268 L304 262\" fill=\"none\" stroke=\"#2b3440\" stroke-width=\"3\"/><path d=\"M174 262 l10 -2 M236 262 l10 -2\" stroke=\"#fff\" stroke-width=\"2\" opacity=\"0.55\" stroke-linecap=\"round\"/>");
        }
        Extra::Headset => {
            w!(s, "<path d=\"M124 282 C116 168 324 168 316 282\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"9\" stroke-linecap=\"round\"/><path d=\"M132 240 C150 190 200 176 228 176\" fill=\"none\" stroke=\"#475569\" stroke-width=\"2.5\" opacity=\"0.7\"/>");
            w!(s, "<rect x=\"110\" y=\"262\" width=\"28\" height=\"48\" rx=\"11\" fill=\"#0f172a\"/><rect x=\"302\" y=\"262\" width=\"28\" height=\"48\" rx=\"11\" fill=\"#0f172a\"/><rect x=\"116\" y=\"268\" width=\"6\" height=\"30\" rx=\"3\" fill=\"#475569\"/>");
            w!(s, "<path d=\"M126 308 Q138 356 188 354\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"5\" stroke-linecap=\"round\"/><circle cx=\"192\" cy=\"354\" r=\"7\" fill=\"#0f172a\"/>");
        }
        Extra::Straps => {
            w!(s, "<path d=\"M118 470 C112 520 116 580 124 630 M322 470 C328 520 324 580 316 630\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"20\"/><path d=\"M124 566 H316\" stroke=\"#0f172a\" stroke-width=\"8\"/><rect x=\"206\" y=\"558\" width=\"28\" height=\"16\" rx=\"4\" fill=\"#94a3b8\"/>");
        }
        Extra::None | Extra::Beard => {}
    }
}

/// A white card overlapping the shoulder that shows the audience's deciding moment.
fn badge(s: &mut String, b: Badge) {
    let _ = writeln!(s, "<g transform=\"translate(-34 470)\"><rect width=\"150\" height=\"104\" rx=\"18\" fill=\"#ffffff\"/><rect width=\"150\" height=\"104\" rx=\"18\" fill=\"none\" stroke=\"#93c5fd\" stroke-width=\"2\"/>");
    let ink = "#0b1020";
    match b {
        Badge::Letter => {
            let _ = writeln!(s, "<rect x=\"30\" y=\"28\" width=\"90\" height=\"58\" rx=\"6\" fill=\"#fff\" stroke=\"{ink}\" stroke-width=\"3.5\"/><path d=\"M30 32 l45 32 l45 -32\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"3.5\"/><circle cx=\"120\" cy=\"80\" r=\"14\" fill=\"#b91c1c\"/>");
        }
        Badge::Confirm => {
            let _ = writeln!(s, "<circle cx=\"75\" cy=\"52\" r=\"30\" fill=\"#047857\"/><path d=\"M60 53 l11 11 l21 -23\" fill=\"none\" stroke=\"#fff\" stroke-width=\"6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
        }
        Badge::Clock => {
            let _ = writeln!(s, "<circle cx=\"75\" cy=\"52\" r=\"30\" fill=\"#fff\" stroke=\"#b45309\" stroke-width=\"5\"/><path d=\"M75 34 v18 l13 9\" fill=\"none\" stroke=\"#b45309\" stroke-width=\"5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
        }
        Badge::NoSignal => {
            for (i, h) in [14.0, 26.0, 38.0, 50.0].iter().enumerate() {
                let x = 38.0 + i as f64 * 18.0;
                let col = if i == 0 { "#64748b" } else { "#cbd5e1" };
                let _ = writeln!(s, "<rect x=\"{x}\" y=\"{}\" width=\"12\" height=\"{h}\" rx=\"3\" fill=\"{col}\"/>", 80.0 - h);
            }
            let _ = writeln!(s, "<path d=\"M34 26 l80 56 M114 26 l-80 56\" stroke=\"#b91c1c\" stroke-width=\"5\" stroke-linecap=\"round\"/>");
        }
        Badge::Lock => {
            let _ = writeln!(s, "<path d=\"M58 48 v-12 a17 17 0 0 1 34 0 v12\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"6\"/><rect x=\"46\" y=\"46\" width=\"58\" height=\"42\" rx=\"8\" fill=\"{ink}\"/><circle cx=\"75\" cy=\"64\" r=\"6\" fill=\"#fff\"/><rect x=\"72\" y=\"66\" width=\"6\" height=\"12\" rx=\"2\" fill=\"#fff\"/>");
        }
        Badge::Partition => {
            for (cx, cy) in [(34.0, 40.0), (40.0, 76.0)] {
                let _ = writeln!(s, "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"11\" fill=\"#fff\" stroke=\"#6d28d9\" stroke-width=\"3.5\"/>");
            }
            let _ = writeln!(s, "<circle cx=\"114\" cy=\"58\" r=\"11\" fill=\"#fff\" stroke=\"#6d28d9\" stroke-width=\"3.5\"/><path d=\"M78 18 l-10 22 l12 18 l-12 20 l10 22\" fill=\"none\" stroke=\"#b91c1c\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
        }
        Badge::Terminal => {
            let _ = writeln!(s, "<rect x=\"18\" y=\"18\" width=\"114\" height=\"70\" rx=\"8\" fill=\"{ink}\"/><text x=\"30\" y=\"46\" font-size=\"15\" fill=\"#93c5fd\" font-family=\"monospace\">$ check</text><text x=\"30\" y=\"72\" font-size=\"15\" fill=\"#86efac\" font-family=\"monospace\">ok 15/15</text>");
        }
        Badge::Branch => {
            // A branch handed on: the line that forks to the successor's commit.
            let _ = writeln!(s, "<path d=\"M52 28 V80 M52 62 C52 40 100 52 100 34\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"5\" stroke-linecap=\"round\"/><circle cx=\"52\" cy=\"26\" r=\"9\" fill=\"#fff\" stroke=\"{ink}\" stroke-width=\"4\"/><circle cx=\"52\" cy=\"82\" r=\"9\" fill=\"#fff\" stroke=\"{ink}\" stroke-width=\"4\"/><circle cx=\"100\" cy=\"32\" r=\"9\" fill=\"#047857\"/>");
        }
        Badge::Book => {
            w!(s, "<path d=\"M75 32 C60 22 40 22 28 26 V80 C40 76 60 76 75 86 C90 76 110 76 122 80 V26 C110 22 90 22 75 32 Z\" fill=\"#fff\" stroke=\"{ink}\" stroke-width=\"4\" stroke-linejoin=\"round\"/><path d=\"M75 32 V86\" stroke=\"{ink}\" stroke-width=\"3\"/><path d=\"M94 24 V52 L102 45 L110 52 V24\" fill=\"#1d4ed8\"/>");
        }
        Badge::Station => {
            w!(s, "<path d=\"M52 88 L64 44 L76 88 M56 72 H72\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"4\" stroke-linecap=\"round\"/><circle cx=\"64\" cy=\"38\" r=\"7\" fill=\"#1d4ed8\"/><path d=\"M80 28 a18 18 0 0 1 0 22 M92 20 a32 32 0 0 1 0 38\" fill=\"none\" stroke=\"#1d4ed8\" stroke-width=\"4\" stroke-linecap=\"round\"/><path d=\"M104 74 h16\" stroke=\"#64748b\" stroke-width=\"5\" stroke-linecap=\"round\"/>");
        }
        Badge::Refused => {
            w!(s, "<path d=\"M30 78 C42 46 52 92 64 58 C70 44 78 84 90 62\" fill=\"none\" stroke=\"#64748b\" stroke-width=\"4\" stroke-linecap=\"round\"/><circle cx=\"106\" cy=\"44\" r=\"20\" fill=\"#b91c1c\"/><path d=\"M98 36 l16 16 M114 36 l-16 16\" stroke=\"#fff\" stroke-width=\"5\" stroke-linecap=\"round\"/>");
        }
        Badge::Ridge => {
            w!(s, "<path d=\"M20 84 L54 36 L74 62 L94 30 L130 84 Z\" fill=\"#dbe6ff\" stroke=\"{ink}\" stroke-width=\"4\" stroke-linejoin=\"round\"/><path d=\"M60 84 C66 72 84 74 82 62\" fill=\"none\" stroke=\"#1d4ed8\" stroke-width=\"4\" stroke-dasharray=\"5 5\"/><circle cx=\"116\" cy=\"24\" r=\"8\" fill=\"#b45309\"/>");
        }
        Badge::Lamp => {
            w!(s, "<path d=\"M60 90 V34 C60 18 92 18 92 34\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"5\" stroke-linecap=\"round\"/><path d=\"M92 46 L72 90 H118 Z\" fill=\"#fbbf24\" opacity=\"0.45\"/><path d=\"M80 46 a12 12 0 0 1 24 0 Z\" fill=\"{ink}\"/>");
        }
    }
    s.push_str("</g>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_audience_motif_has_a_distinct_persona() {
        let motifs = crate::site::motifs();
        let (mut seen, mut pictures) = (Vec::new(), Vec::new());
        for m in &motifs {
            let p = persona(m).unwrap();
            let mut s = String::new();
            group(&mut s, &[&p], 760.0);
            assert!(s.starts_with("<defs>") && s.ends_with("</g>\n"), "{m}");
            assert!(!seen.contains(&s), "{m} draws the same as another persona");
            seen.push(s);
            let drawn = crate::svg::motif(m).unwrap();
            assert!(!pictures.contains(&drawn), "{m} reuses a picture");
            pictures.push(drawn);
        }
        assert!(persona("unknown").is_err());
    }

    /// An audience without an editorial photograph gets its motif's person drawn at the
    /// photographs' size, and its illustration.
    #[test]
    fn a_motif_without_a_photograph_is_drawn() {
        let s = crate::svg::portrait("successor").unwrap();
        assert!(s.contains("viewBox=\"0 0 768 480\"") && s.ends_with("</g>\n</svg>\n"));
        assert!(crate::svg::portrait("unknown").is_err());
        assert!(crate::svg::motif("successor")
            .unwrap()
            .ends_with("</svg>\n"));
    }

    #[test]
    fn a_group_namespaces_every_portrait_and_badges_only_the_front() {
        let ps: Vec<Persona> = ["archive", "friend", "outage"]
            .iter()
            .map(|m| persona(m).unwrap())
            .collect();
        for k in 0..=3 {
            let who: Vec<&Persona> = ps.iter().take(k).collect();
            let mut s = String::new();
            group(&mut s, &who, 760.0);
            let ids: Vec<&str> = s
                .match_indices("id=\"")
                .map(|(i, _)| {
                    let r = &s[i + 4..];
                    &r[..r.find('"').unwrap()]
                })
                .collect();
            let mut uniq = ids.clone();
            uniq.sort();
            uniq.dedup();
            assert_eq!(ids.len(), uniq.len(), "{k} people: an id repeats");
            for id in &ids {
                assert!(
                    s.contains(&format!("url(#{id})"))
                        || id.ends_with("dim")
                        || s.contains(&format!("\"{id}\"")),
                    "{id}"
                );
            }
            // One badge (its white 150x104 plate) only for the person in front.
            assert_eq!(
                s.matches("width=\"150\" height=\"104\" rx=\"18\" fill=\"#ffffff\"")
                    .count(),
                usize::from(k > 0),
                "{k}"
            );
            assert_eq!(
                s.matches("Dim\"").count() + s.matches("dim\"").count(),
                k.saturating_sub(1),
                "{k}"
            );
        }
    }

    #[test]
    fn shade_darkens_and_lightens() {
        assert_eq!(shade("#808080", 0.5), "#404040");
        assert_eq!(shade("#000000", 2.0), "#ffffff");
        assert_eq!(shade("#ffffff", 1.0), "#ffffff");
    }
}
