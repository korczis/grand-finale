//! Synthetic portraits for the audience social cards: one illustrated person per audience, drawn
//! as shaded vector shapes (head, hair, face, clothing, an accessory) plus a badge that names the
//! audience's deciding moment. Every person is invented; none depicts a real individual.

use std::fmt::Write as _;

/// Who stands on an audience's card.
pub struct Persona {
    pub skin: &'static str,
    pub hair: &'static str,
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
    Bun,
    Curly,
    Hooded,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wear {
    Cardigan,
    Sweater,
    Jacket,
    Hoodie,
    Scarf,
    Shirt,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    None,
    Glasses,
    Beard,
    Headset,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Badge {
    Letter,
    Confirm,
    NoSignal,
    Lock,
    Partition,
    Terminal,
}

/// The person of an audience motif (`registry/audiences.toml` `motif`).
pub fn persona(motif: &str) -> Result<Persona, String> {
    use {Badge as B, Extra as E, Hair as H, Wear as W};
    let p = |skin, hair, hair_style, cloth, wear, extra, badge| Persona {
        skin,
        hair,
        hair_style,
        cloth,
        wear,
        extra,
        badge,
    };
    Ok(match motif {
        "archive" => p(
            "#f1c7a5",
            "#b8b8bc",
            H::Short,
            "#7c4a2d",
            W::Cardigan,
            E::Glasses,
            B::Letter,
        ),
        "friend" => p(
            "#c68b62",
            "#2b1d16",
            H::Long,
            "#0f766e",
            W::Sweater,
            E::None,
            B::Confirm,
        ),
        "outage" => p(
            "#e8b48f",
            "#3b2a20",
            H::Short,
            "#4d5a2a",
            W::Jacket,
            E::Beard,
            B::NoSignal,
        ),
        "bundle" => p(
            "#a86b45",
            "#1c1917",
            H::Hooded,
            "#1f2937",
            W::Hoodie,
            E::None,
            B::Lock,
        ),
        "partition" => p(
            "#8d5a3b",
            "#16110e",
            H::Curly,
            "#92400e",
            W::Scarf,
            E::None,
            B::Partition,
        ),
        "nodes" => p(
            "#f3d2b8",
            "#6b3f22",
            H::Bun,
            "#1d4ed8",
            W::Shirt,
            E::Headset,
            B::Terminal,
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

/// The portrait drawn into a 440x630 box whose top-left corner is (`x`, 0).
pub fn draw(s: &mut String, p: &Persona, x: f64) {
    let skin = p.skin;
    let skin_lo = shade(skin, 0.8);
    let skin_hi = shade(skin, 1.12);
    let cloth_hi = shade(p.cloth, 1.25);
    let cloth_lo = shade(p.cloth, 0.7);
    let hair_hi = shade(p.hair, 1.35);
    let _ = writeln!(s, "<defs>\
<radialGradient id=\"pglow\" cx=\"0.5\" cy=\"0.45\" r=\"0.5\"><stop offset=\"0\" stop-color=\"#60a5fa\" stop-opacity=\"0.45\"/><stop offset=\"1\" stop-color=\"#60a5fa\" stop-opacity=\"0\"/></radialGradient>\
<radialGradient id=\"pskin\" cx=\"0.38\" cy=\"0.32\" r=\"0.75\"><stop offset=\"0\" stop-color=\"{skin_hi}\"/><stop offset=\"0.6\" stop-color=\"{skin}\"/><stop offset=\"1\" stop-color=\"{skin_lo}\"/></radialGradient>\
<linearGradient id=\"pcloth\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"{cloth_hi}\"/><stop offset=\"1\" stop-color=\"{cloth_lo}\"/></linearGradient>\
<linearGradient id=\"phair\" x1=\"0\" y1=\"0\" x2=\"0.6\" y2=\"1\"><stop offset=\"0\" stop-color=\"{hair_hi}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient>\
</defs>", p.hair);
    let _ = writeln!(s, "<g transform=\"translate({x} 0)\">");
    let _ = writeln!(
        s,
        "<circle cx=\"220\" cy=\"290\" r=\"250\" fill=\"url(#pglow)\"/>"
    );
    // Behind the head: long hair, a hood.
    match p.hair_style {
        Hair::Long => {
            let _ = writeln!(s, "<path d=\"M122 250 C112 150 180 140 220 140 C270 140 330 160 318 250 C326 330 340 400 330 470 L110 470 C100 400 114 330 122 250 Z\" fill=\"url(#phair)\"/>");
        }
        Hair::Hooded => {
            let _ = writeln!(s, "<path d=\"M96 300 C86 170 160 118 222 118 C292 118 358 170 346 300 C342 380 320 440 300 470 L140 470 C118 440 98 380 96 300 Z\" fill=\"url(#pcloth)\"/>");
        }
        _ => {}
    }
    // Torso, neck, ears, head.
    let _ = writeln!(s, "<path d=\"M10 630 C18 520 92 452 220 448 C348 452 422 520 430 630 Z\" fill=\"url(#pcloth)\"/>");
    let _ = writeln!(
        s,
        "<path d=\"M184 352 L184 452 Q220 482 256 452 L256 352 Z\" fill=\"{skin_lo}\"/>"
    );
    let _ = writeln!(
        s,
        "<ellipse cx=\"220\" cy=\"368\" rx=\"54\" ry=\"16\" fill=\"#000\" opacity=\"0.16\"/>"
    );
    for cx in [134.0, 306.0] {
        let _ = writeln!(
            s,
            "<ellipse cx=\"{cx}\" cy=\"284\" rx=\"14\" ry=\"24\" fill=\"{skin}\"/>"
        );
    }
    let _ = writeln!(
        s,
        "<ellipse cx=\"220\" cy=\"272\" rx=\"88\" ry=\"108\" fill=\"url(#pskin)\"/>"
    );
    // Face: brows, eyes glancing toward the text, nose, mouth, a light blush.
    let brow = shade(
        p.hair,
        if p.hair_style == Hair::Short && p.hair == "#b8b8bc" {
            0.7
        } else {
            0.9
        },
    );
    let _ = writeln!(s, "<path d=\"M172 252 Q190 242 208 250 M232 250 Q250 242 268 252\" fill=\"none\" stroke=\"{brow}\" stroke-width=\"5\" stroke-linecap=\"round\"/>");
    for cx in [190.0, 250.0] {
        let _ = writeln!(s, "<path d=\"M{} 276 Q{cx} 266 {} 276 Q{cx} 284 {} 276 Z\" fill=\"#fdfdfd\"/><circle cx=\"{}\" cy=\"276\" r=\"5.5\" fill=\"#2b1d16\"/><circle cx=\"{}\" cy=\"274\" r=\"1.6\" fill=\"#fff\"/>",
            cx - 13.0, cx + 13.0, cx - 13.0, cx - 3.0, cx - 4.5);
    }
    let _ = writeln!(s, "<path d=\"M222 284 Q214 312 220 320 Q228 324 236 318\" fill=\"none\" stroke=\"{skin_lo}\" stroke-width=\"3.5\" stroke-linecap=\"round\"/>");
    let _ = writeln!(s, "<path d=\"M198 344 Q220 356 242 344 Q220 350 198 344 Z\" fill=\"#a5524a\" stroke=\"#a5524a\" stroke-width=\"3\" stroke-linejoin=\"round\"/>");
    for cx in [172.0, 268.0] {
        let _ = writeln!(s, "<ellipse cx=\"{cx}\" cy=\"318\" rx=\"18\" ry=\"10\" fill=\"#e11d48\" opacity=\"0.08\"/>");
    }
    // Hair on top.
    match p.hair_style {
        Hair::Short => {
            let _ = writeln!(s, "<path d=\"M130 262 C122 182 172 150 222 150 C276 150 318 180 310 262 C302 226 286 206 256 200 C226 214 176 208 150 232 C140 242 134 252 130 262 Z\" fill=\"url(#phair)\"/>");
        }
        Hair::Long => {
            let _ = writeln!(s, "<path d=\"M132 270 C124 186 172 152 222 152 C276 152 316 186 308 270 C298 220 270 196 226 192 C200 214 160 226 132 270 Z\" fill=\"url(#phair)\"/>");
        }
        Hair::Bun => {
            let _ = writeln!(s, "<circle cx=\"220\" cy=\"142\" r=\"34\" fill=\"url(#phair)\"/><path d=\"M132 258 C128 186 176 158 222 158 C270 158 314 186 308 258 C296 220 270 204 222 202 C176 204 146 222 132 258 Z\" fill=\"url(#phair)\"/>");
        }
        Hair::Curly => {
            for (cx, cy, r) in [
                (150.0, 220.0, 30.0),
                (178.0, 182.0, 34.0),
                (220.0, 168.0, 38.0),
                (262.0, 182.0, 34.0),
                (290.0, 220.0, 30.0),
                (140.0, 256.0, 20.0),
                (300.0, 256.0, 20.0),
                (204.0, 196.0, 26.0),
                (238.0, 196.0, 26.0),
            ] {
                let _ = writeln!(
                    s,
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#phair)\"/>"
                );
            }
        }
        Hair::Hooded => {
            // The hood's inner shadow keeps the upper face partly hidden: anonymity, with respect.
            let _ = writeln!(s, "<path d=\"M120 290 C112 190 170 150 222 150 C278 150 330 190 322 290 C306 222 274 196 222 194 C168 196 136 222 120 290 Z\" fill=\"{}\"/>", shade(p.cloth, 0.55));
            let _ = writeln!(s, "<ellipse cx=\"220\" cy=\"236\" rx=\"92\" ry=\"46\" fill=\"#000\" opacity=\"0.22\"/>");
        }
    }
    // Clothing details.
    match p.wear {
        Wear::Cardigan => {
            let _ = writeln!(s, "<path d=\"M176 452 L220 560 L264 452\" fill=\"none\" stroke=\"{}\" stroke-width=\"10\" stroke-linejoin=\"round\"/><path d=\"M220 560 V630\" stroke=\"{}\" stroke-width=\"4\"/>", shade(p.cloth, 0.6), shade(p.cloth, 0.6));
            for y in [578.0, 610.0] {
                let _ = writeln!(
                    s,
                    "<circle cx=\"232\" cy=\"{y}\" r=\"5\" fill=\"#e7d8c9\"/>"
                );
            }
        }
        Wear::Sweater => {
            let _ = writeln!(s, "<path d=\"M178 452 Q220 492 262 452\" fill=\"none\" stroke=\"{}\" stroke-width=\"14\" stroke-linecap=\"round\"/>", shade(p.cloth, 0.75));
        }
        Wear::Jacket => {
            let _ = writeln!(s, "<path d=\"M182 454 L206 630 M258 454 L234 630\" stroke=\"{}\" stroke-width=\"8\"/><path d=\"M182 454 L150 520 L198 560 Z M258 454 L290 520 L242 560 Z\" fill=\"{}\"/>", shade(p.cloth, 0.6), shade(p.cloth, 0.85));
            let _ = writeln!(s, "<rect x=\"288\" y=\"540\" width=\"64\" height=\"34\" rx=\"5\" fill=\"#f8fafc\"/><text x=\"320\" y=\"563\" font-size=\"16\" font-weight=\"800\" fill=\"#1f2937\" text-anchor=\"middle\">PRESS</text>");
        }
        Wear::Hoodie => {
            let _ = writeln!(s, "<path d=\"M196 470 L190 560 M244 470 L250 560\" stroke=\"#cbd5e1\" stroke-width=\"4\" stroke-linecap=\"round\"/>");
        }
        Wear::Scarf => {
            let _ = writeln!(s, "<path d=\"M160 446 Q220 486 280 446 Q292 470 272 488 Q220 512 168 488 Q148 470 160 446 Z\" fill=\"#d97706\"/><path d=\"M250 486 L262 590 L238 594 L232 496 Z\" fill=\"#b45309\"/>");
        }
        Wear::Shirt => {
            let _ = writeln!(s, "<path d=\"M186 452 L220 498 L254 452 L236 446 L220 470 L204 446 Z\" fill=\"#f8fafc\"/>");
        }
    }
    // Accessories.
    match p.extra {
        Extra::Glasses => {
            let _ = writeln!(s, "<g fill=\"none\" stroke=\"#334155\" stroke-width=\"3.5\"><rect x=\"168\" y=\"260\" width=\"44\" height=\"32\" rx=\"10\"/><rect x=\"228\" y=\"260\" width=\"44\" height=\"32\" rx=\"10\"/><path d=\"M212 274 Q220 268 228 274 M168 272 L136 266 M272 272 L304 266\"/></g>");
        }
        Extra::Beard => {
            let _ = writeln!(s, "<path d=\"M140 300 C146 360 182 384 220 384 C258 384 294 360 300 300 C288 336 262 334 244 334 Q220 326 196 334 C178 334 152 336 140 300 Z\" fill=\"url(#phair)\" opacity=\"0.92\"/>");
        }
        Extra::Headset => {
            let _ = writeln!(s, "<path d=\"M124 280 C118 170 322 170 316 280\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"9\"/><rect x=\"112\" y=\"262\" width=\"26\" height=\"46\" rx=\"10\" fill=\"#0f172a\"/><rect x=\"302\" y=\"262\" width=\"26\" height=\"46\" rx=\"10\" fill=\"#0f172a\"/><path d=\"M126 306 Q140 356 190 352\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"5\" stroke-linecap=\"round\"/><circle cx=\"194\" cy=\"352\" r=\"7\" fill=\"#0f172a\"/>");
        }
        Extra::None => {}
    }
    badge(s, p.badge);
    s.push_str("</g>\n");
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
    }
    s.push_str("</g>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_audience_motif_has_a_distinct_persona() {
        let motifs = [
            "archive",
            "friend",
            "outage",
            "bundle",
            "partition",
            "nodes",
        ];
        let mut seen = Vec::new();
        for m in motifs {
            let p = persona(m).unwrap();
            let mut s = String::new();
            draw(&mut s, &p, 760.0);
            assert!(s.starts_with("<defs>") && s.ends_with("</g>\n"), "{m}");
            assert!(!seen.contains(&s), "{m} draws the same as another persona");
            seen.push(s);
        }
        assert!(persona("unknown").is_err());
    }

    #[test]
    fn shade_darkens_and_lightens() {
        assert_eq!(shade("#808080", 0.5), "#404040");
        assert_eq!(shade("#000000", 2.0), "#ffffff");
        assert_eq!(shade("#ffffff", 1.0), "#ffffff");
    }
}
