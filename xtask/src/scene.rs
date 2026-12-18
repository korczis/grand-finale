//! Klára on a mountain pass: the drawing of the first person's story. A face is not needed to say
//! "a month away", so she stands with her back to the reader; the message in the valley is the one
//! signed contact that closes her cycle. The subject keeps to the middle of the frame, because the
//! home page crops the sides.
use std::fmt::Write;

/// The foot every near peak stands on, hidden behind the foreground.
const BASE: f64 = 424.0;
/// Where the sun stands; the side of a peak that faces it is lit.
const SUN: f64 = 520.0;
/// Near peaks: left foot, top, right foot, height of the top.
const PEAKS: [[f64; 4]; 4] = [
    [-76.0, 40.0, 206.0, 262.0],
    [72.0, 214.0, 350.0, 236.0],
    [402.0, 556.0, 672.0, 250.0],
    [562.0, 704.0, 874.0, 214.0],
];
/// The far ridge, from left to right.
const FAR: &str = "M-20 300 L24 248 L72 290 L128 266 L166 282 L209 259 L266 290 L330 256 L372 278 L448 232 L505 284 L562 266 L622 288 L668 267 L724 284 L790 240 L800 500 L-20 500 Z";

const DEFS: &str = r##"<defs>
<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b1020"/><stop offset="0.34" stop-color="#1e3a8a"/><stop offset="0.56" stop-color="#6b86d6"/><stop offset="0.68" stop-color="#f6c9a4"/><stop offset="1" stop-color="#f6c9a4"/></linearGradient>
<radialGradient id="sun" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#fff3df" stop-opacity="0.95"/><stop offset="0.18" stop-color="#ffdcae" stop-opacity="0.7"/><stop offset="1" stop-color="#ffb27a" stop-opacity="0"/></radialGradient>
<linearGradient id="far" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7f95d4"/><stop offset="1" stop-color="#c3b9d3"/></linearGradient>
<linearGradient id="mid" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#36509c"/><stop offset="1" stop-color="#7485bd"/></linearGradient>
<linearGradient id="near" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1c2f6b"/><stop offset="1" stop-color="#0b1020"/></linearGradient>
<linearGradient id="coat" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#8a3d06"/><stop offset="0.6" stop-color="#c2590c"/><stop offset="1" stop-color="#f59e4b"/></linearGradient>
<linearGradient id="pack" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#16307a"/><stop offset="0.65" stop-color="#2450c8"/><stop offset="1" stop-color="#6f95f5"/></linearGradient>
<linearGradient id="hair" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#4b2611"/><stop offset="0.7" stop-color="#7a421d"/><stop offset="1" stop-color="#c98245"/></linearGradient>
<filter id="haze" x="-20%" y="-200%" width="140%" height="500%"><feGaussianBlur stdDeviation="9"/></filter><filter id="soft"><feGaussianBlur stdDeviation="3"/></filter>
</defs>"##;

/// The foreground, the hiker seen from behind, and the message that someone close got in touch.
const FRONT: &str = r##"<path d="M-20 420 C90 372 170 398 250 404 C310 372 452 366 520 398 C610 420 700 372 800 392 L800 500 L-20 500 Z" fill="url(#near)"/>
<path d="M250 404 C310 372 452 366 520 398" fill="none" stroke="#f0a36a" stroke-width="2.5" opacity="0.55"/>
<g transform="translate(384 0)">
<ellipse cx="-6" cy="404" rx="74" ry="9" fill="#050914" opacity="0.6" filter="url(#soft)"/>
<path d="M-27 300 L-31 396 L-10 396 L-2 318 L6 396 L28 396 L26 300 Z" fill="#1b2338"/><path d="M26 300 L28 396 L21 396 L17 306 Z" fill="#59658a"/>
<path d="M-35 392 h27 v12 h-31 q-1 -9 4 -12 Z M4 392 h27 q6 4 5 12 h-32 Z" fill="#3a2415"/>
<path d="M-38 196 C-58 206 -66 246 -64 292 L-50 296 L-34 236 Z" fill="#8a3d06"/>
<path d="M38 196 C60 206 72 240 74 276 L60 284 L34 238 Z" fill="url(#coat)"/>
<path d="M-40 190 C-20 178 20 178 40 190 C46 232 44 280 40 316 L-40 316 C-44 280 -46 232 -40 190 Z" fill="url(#coat)"/>
<circle cx="-57" cy="298" r="8" fill="#d9a27c"/><circle cx="68" cy="284" r="8" fill="#f0c7a6"/>
<path d="M69 270 L86 402" stroke="#dbe6ff" stroke-width="3" stroke-linecap="round"/><path d="M66 268 h9" stroke="#0b1020" stroke-width="6" stroke-linecap="round"/><path d="M79 392 h13" stroke="#dbe6ff" stroke-width="2.5"/>
<rect x="-33" y="196" width="66" height="98" rx="16" fill="url(#pack)"/><path d="M-33 226 C-14 236 14 236 33 226 V210 C33 198 22 190 8 190 H-8 C-22 190 -33 198 -33 210 Z" fill="#1d43b4"/><path d="M33 226 V210 C33 198 24 191 14 190 C24 198 26 212 25 229 Z" fill="#9db7fb" opacity="0.8"/>
<rect x="-21" y="244" width="42" height="34" rx="8" fill="#16307a"/><path d="M-21 254 h42" stroke="#6f95f5" stroke-width="2" opacity="0.8"/><path d="M-10 228 v14 M10 228 v14" stroke="#dbe6ff" stroke-width="3" stroke-linecap="round"/>
<rect x="-40" y="292" width="80" height="20" rx="10" fill="#047857"/><path d="M28 292 h2 a10 10 0 0 1 0 20 h-2 Z" fill="#5eead4" opacity="0.7"/><path d="M-20 292 v20 M20 292 v20" stroke="#0b1020" stroke-width="3" opacity="0.5"/>
<path d="M-26 140 C-32 172 -40 190 -36 212 C-30 220 -24 212 -19 219 C-12 224 -7 214 0 220 C7 214 12 224 19 219 C24 212 30 220 36 212 C40 190 32 172 26 140 Z" fill="url(#hair)"/>
<path d="M-17 152 C-21 176 -26 192 -24 211 M-7 154 C-9 178 -10 196 -8 214 M6 154 C8 178 8 196 7 213 M17 152 C21 174 25 192 23 210" fill="none" stroke="#3a1c0c" stroke-width="1.6" opacity="0.5" stroke-linecap="round"/><path d="M25 146 C30 172 37 190 34 208" fill="none" stroke="#e0a064" stroke-width="2.5" opacity="0.8" stroke-linecap="round"/>
<path d="M-27 144 C-30 104 30 104 27 144 C12 136 -12 136 -27 144 Z" fill="#1d4ed8"/><path d="M27 144 C28 122 20 112 10 109 C18 118 20 130 19 140 Z" fill="#9db7fb" opacity="0.85"/><path d="M-27 144 C-12 135 12 135 27 144 L26 151 C12 142 -12 142 -26 151 Z" fill="#dbe6ff"/><circle cx="0" cy="106" r="7" fill="#dbe6ff"/>
</g>
<g transform="translate(186 92)"><path d="M16 0 h96 a16 16 0 0 1 16 16 v44 a16 16 0 0 1 -16 16 h-14 l8 20 l-30 -20 h-60 a16 16 0 0 1 -16 -16 v-44 a16 16 0 0 1 16 -16 Z" fill="#fff"/><circle cx="34" cy="38" r="17" fill="#047857"/><path d="M26 38 l6 7 l11 -14" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/><path d="M62 30 h48 M62 46 h32" stroke="#64748b" stroke-width="6" stroke-linecap="round"/></g>"##;

/// One near peak with its lit side, its ridge and its snow.
fn peak([left, top, right, y]: [f64; 4]) -> String {
    let lit = if top < SUN { 1.0 } else { -1.0 };
    let h = BASE - y;
    let foot = if lit > 0.0 { right } else { left };
    let (from, to) = (top - (top - left) * 0.28, top + (right - top) * 0.28);
    let line = y + h * 0.28;
    let snow: Vec<String> = [0.0, 12.0, -5.0, 12.0, -5.0, 0.0]
        .iter()
        .enumerate()
        .map(|(i, dy)| {
            format!(
                "{:.0} {:.0}",
                from + (to - from) * i as f64 / 5.0,
                line + dy
            )
        })
        .collect();
    let shade = if lit > 0.0 { from } else { to };
    format!(
        "<path d=\"M{left} {BASE} L{top} {y} L{right} {BASE} Z\" fill=\"url(#mid)\"/>\
<path d=\"M{top} {y} L{} {:.0} L{} {:.0} L{} {BASE} L{foot} {BASE} Z\" fill=\"#a9b6e6\" opacity=\"0.5\"/>\
<path d=\"M{top} {y} L{} Z\" fill=\"#eef3ff\" opacity=\"0.92\"/>\
<path d=\"M{top} {y} L{shade:.0} {line:.0} L{} {:.0} Z\" fill=\"#7f95d4\" opacity=\"0.55\"/>",
        top + lit * 10.0,
        y + h * 0.34,
        top - lit * 6.0,
        y + h * 0.62,
        top + lit * 16.0,
        snow.join(" L"),
        top - lit * 4.0,
        line - 2.0,
    )
}

/// Draws the scene into an open 768 by 480 picture.
pub fn away(s: &mut String) {
    let _ = writeln!(
        s,
        "{DEFS}<rect width=\"768\" height=\"480\" fill=\"url(#sky)\"/>"
    );
    for i in 0..34_u32 {
        // Scattered, never random: the same build draws the same sky.
        let (x, y) = (10 + i * 293 % 748, 8 + i * i * 47 % 112);
        let _ = write!(
            s,
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"{}\" fill=\"#fff\" opacity=\"{}\"/>",
            ["0.8", "1", "1.3"][(i % 3) as usize],
            ["0.35", "0.5", "0.7"][(i / 3 % 3) as usize]
        );
    }
    let _ = writeln!(s, "\n<circle cx=\"{SUN}\" cy=\"262\" r=\"190\" fill=\"url(#sun)\"/><path d=\"{FAR}\" fill=\"url(#far)\"/><ellipse cx=\"384\" cy=\"322\" rx=\"640\" ry=\"22\" fill=\"#f3d9cc\" opacity=\"0.5\" filter=\"url(#haze)\"/>");
    for p in PEAKS {
        let _ = writeln!(s, "{}", peak(p));
    }
    let _ = writeln!(s, "<ellipse cx=\"384\" cy=\"380\" rx=\"640\" ry=\"20\" fill=\"#dfe6fb\" opacity=\"0.38\" filter=\"url(#haze)\"/>\n{FRONT}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn she_is_drawn_from_behind_and_the_sides_hold_nothing_needed() {
        let s = crate::svg::portrait("away").unwrap();
        assert!(s.contains("viewBox=\"0 0 768 480\"") && s.ends_with("</svg>\n"));
        assert_eq!(
            s,
            crate::svg::portrait("away").unwrap(),
            "the same build draws the same sky"
        );
        for id in s
            .split("id=\"")
            .skip(1)
            .map(|r| r.split('"').next().unwrap())
        {
            assert!(
                s.contains(&format!("url(#{id})")),
                "{id} is defined and never used"
            );
        }
        assert!(!s.contains("NaN") && !s.contains("PRESS"));
    }
}
