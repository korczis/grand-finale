//! The site's pictures, drawn from data: the plan graph (layered by longest path), a simulation's
//! timeline (one marker per trace event), the hero and audience illustrations (one shared visual
//! language: a connection that breaks and a pre-agreed path that continues it) and the social
//! cards. Deterministic text output, so `gen --check` can refuse a stale picture.

use crate::site::Sim;
use gf_model::time::parse_instant;
use gf_model::Plan;
use std::collections::BTreeMap;
use std::fmt::Write;

const FONT: &str = "DejaVu Sans, Inter, Helvetica, Arial, sans-serif";
const INK: &str = "#0b1020";
/// A terminal panel, dark in both themes: it is outside the palette `dark` swaps.
const TERMINAL: &str = "#0b1021";
const MUTED: &str = "#64748b";
const BRAND: &str = "#1d4ed8";
const BRAND_SOFT: &str = "#dbe6ff";
const PAPER: &str = "#f6f8fc";
const CARD: &str = "#ffffff";
const LINE: &str = "#cbd5e1";
const GREEN: &str = "#047857";
const RED: &str = "#b91c1c";
const AMBER: &str = "#b45309";
const VIOLET: &str = "#6d28d9";

/// The two pictures a page inlines (timeline, plan graph) name each colour as a CSS variable with
/// its light value as the fallback: the page maps the variables to its theme tokens
/// (site/styles/app.css, `.gf-svg`), so the picture follows light and dark, while as an <img>
/// (README, wiki) it keeps the light palette. The illustrations and social cards stay plain hex,
/// for librsvg.
fn themed(svg: String) -> String {
    [
        (INK, "ink"),
        (MUTED, "muted"),
        (BRAND, "brand"),
        (BRAND_SOFT, "brand-soft"),
        (PAPER, "paper"),
        (CARD, "card"),
        (LINE, "line"),
        (GREEN, "green"),
        (RED, "red"),
        (AMBER, "amber"),
        (VIOLET, "violet"),
    ]
    .iter()
    .fold(svg, |s, (hex, name)| {
        s.replace(
            &format!("\"{hex}\""),
            &format!("\"var(--gf-{name}, {hex})\""),
        )
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn open(w: u32, h: u32, label: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" aria-label=\"{}\" font-family=\"{FONT}\">\n",
        esc(label)
    )
}

/// Word wrap by character count.
/// Text broken into lines of at most `width` characters, at most `max_lines` of them. A
/// one-letter word (the Czech prepositions and conjunctions k, s, v, z, o, u, a, i) is bound to
/// the next word by a no-break space, so it never ends a line; a cut text ends with an ellipsis
/// after the last whole word that fits.
fn wrap(text: &str, width: usize, max_lines: usize) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut glue = false;
    for w in text.split_whitespace() {
        match words.last_mut() {
            Some(last) if glue => {
                last.push('\u{a0}');
                last.push_str(w);
            }
            _ => words.push(w.to_string()),
        }
        glue = w.chars().count() == 1 && w.chars().all(char::is_alphabetic);
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in &words {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > width {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        let last = lines.last_mut().unwrap();
        while last.chars().count() + 1 > width {
            match last.rfind([' ', '\u{a0}']) {
                Some(i) => last.truncate(i),
                None => {
                    last.pop();
                }
            }
        }
        while last.ends_with([',', ';', ':', '.', ' ']) {
            last.pop();
        }
        last.push('…');
    }
    lines
}

fn kind_color(kind: &str) -> &'static str {
    match kind {
        "accepted" => GREEN,
        "rejected" => RED,
        "ignored" | "status" => MUTED,
        "policy" => VIOLET,
        "intent" | "late" => AMBER,
        "request" => BRAND,
        _ => INK,
    }
}

/// A simulation's events on a time axis from the first cycle's opening. Markers carry the step
/// number the page lists; colours follow the event kind and the shape repeats it (a square for a
/// rejection, a diamond for an effect) so the meaning never rests on colour alone.
pub fn timeline(sim: &Sim) -> String {
    let events = &sim.trace.events;
    let t0 = sim.opened;
    let last = events
        .iter()
        .filter_map(|e| parse_instant(&e.at).ok())
        .max()
        .unwrap_or(t0);
    // A run shorter than a day (a walk home) is read in hours, every other one in days.
    let (unit, mark) = if last - t0 < 86_400 {
        (3_600, "h")
    } else {
        (86_400, "d")
    };
    let units = ((last - t0).max(unit) as f64 / unit as f64).ceil() as i64;
    let (w, left, right) = (960.0_f64, 40.0_f64, 30.0_f64);
    let x = |t: i64| left + (t - t0) as f64 / (units * unit) as f64 * (w - left - right);
    // Each marker takes the lowest row whose previous marker is at least one marker width away, so
    // events hours apart never print over each other (they did at d7 and d10 of the reference).
    const GAP: f64 = 30.0;
    let mut row_x: Vec<f64> = Vec::new();
    let mut row_of: Vec<usize> = Vec::with_capacity(events.len());
    for e in events {
        let cx = x(parse_instant(&e.at).unwrap_or(t0));
        let r = match row_x.iter().position(|last| cx - last >= GAP) {
            Some(r) => r,
            None => {
                row_x.push(f64::NEG_INFINITY);
                row_x.len() - 1
            }
        };
        row_x[r] = cx;
        row_of.push(r);
    }
    let rows = row_x.len().max(1);
    let h = 70.0 + rows as f64 * 30.0 + 34.0;
    let axis = h - 34.0;
    let mut s = open(w as u32, h as u32, &format!("timeline {}", sim.scenario));
    let _ = writeln!(
        s,
        "<rect width=\"100%\" height=\"100%\" rx=\"12\" fill=\"{PAPER}\"/>"
    );
    let _ = writeln!(s, "<line x1=\"{left}\" y1=\"{axis}\" x2=\"{}\" y2=\"{axis}\" stroke=\"{MUTED}\" stroke-width=\"2\"/>", w - right);
    let step = if units <= 16 {
        1
    } else if units <= 40 {
        2
    } else {
        7
    };
    let mut d = 0;
    while d <= units {
        let xx = x(t0 + d * unit);
        let _ = writeln!(
            s,
            "<line x1=\"{xx:.1}\" y1=\"{axis}\" x2=\"{xx:.1}\" y2=\"{}\" stroke=\"{MUTED}\"/>",
            axis + 6.0
        );
        let _ = writeln!(s, "<text x=\"{xx:.1}\" y=\"{}\" font-size=\"14\" fill=\"{MUTED}\" text-anchor=\"middle\">{mark}{d}</text>", axis + 24.0);
        d += step;
    }
    // Cycle openings as bands.
    for c in &sim.trace.cycles {
        if let Ok(t) = parse_instant(&c.opened_at) {
            let xx = x(t);
            let _ = writeln!(s, "<line x1=\"{xx:.1}\" y1=\"20\" x2=\"{xx:.1}\" y2=\"{axis}\" stroke=\"{BRAND}\" stroke-dasharray=\"4 4\" opacity=\"0.5\"/>");
            let _ = writeln!(
                s,
                "<text x=\"{:.1}\" y=\"16\" font-size=\"14\" fill=\"{BRAND}\">#{}</text>",
                xx + 4.0,
                c.cycle
            );
        }
    }
    for (i, e) in events.iter().enumerate() {
        let t = parse_instant(&e.at).unwrap_or(t0);
        let cy = axis - 24.0 - row_of[i] as f64 * 30.0;
        let cx = x(t);
        let col = kind_color(&e.kind);
        let _ = writeln!(s, "<line x1=\"{cx:.1}\" y1=\"{:.1}\" x2=\"{cx:.1}\" y2=\"{axis}\" stroke=\"{col}\" opacity=\"0.25\"/>", cy + 11.0);
        match e.kind.as_str() {
            "rejected" | "ignored" => {
                let _ = writeln!(s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"22\" height=\"22\" rx=\"4\" fill=\"{CARD}\" stroke=\"{col}\" stroke-width=\"2\"/>", cx - 11.0, cy - 11.0);
            }
            "intent" | "late" => {
                let _ = writeln!(s, "<path d=\"M{cx:.1} {:.1} l13 13 l-13 13 l-13 -13 z\" fill=\"{CARD}\" stroke=\"{col}\" stroke-width=\"2\"/>", cy - 13.0);
            }
            _ => {
                let _ = writeln!(s, "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"12\" fill=\"{CARD}\" stroke=\"{col}\" stroke-width=\"2\"/>");
            }
        }
        let _ = writeln!(s, "<text x=\"{cx:.1}\" y=\"{:.1}\" font-size=\"13\" font-weight=\"700\" fill=\"{col}\" text-anchor=\"middle\">{}</text>", cy + 4.5, i + 1);
    }
    s.push_str("</svg>\n");
    themed(s)
}

/// The plan graph: layers by longest path from the entry, edges labelled with their outcome.
pub fn plan_graph(plan: &Plan, highlight: Option<&str>) -> String {
    let ids: Vec<&str> = plan.nodes.iter().map(|n| n.id.as_str()).collect();
    let mut layer: BTreeMap<&str, usize> = ids.iter().map(|i| (*i, 0)).collect();
    for _ in 0..ids.len() {
        for e in &plan.edges {
            let l = layer[e.from.as_str()] + 1;
            if layer[e.to.as_str()] < l {
                layer.insert(e.to.as_str(), l);
            }
        }
    }
    let mut columns: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for id in &ids {
        columns.entry(layer[id]).or_default().push(id);
    }
    let (bw, bh, gx, gy, pad) = (168.0_f64, 62.0_f64, 76.0_f64, 30.0_f64, 24.0_f64);
    let rows = columns.values().map(Vec::len).max().unwrap_or(1) as f64;
    let w = pad * 2.0 + columns.len() as f64 * (bw + gx) - gx;
    let h = pad * 2.0 + rows * (bh + gy) - gy + 10.0;
    let mut pos: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (c, col) in &columns {
        let n = col.len() as f64;
        let top = pad + (rows - n) * (bh + gy) / 2.0;
        for (r, id) in col.iter().enumerate() {
            pos.insert(
                id,
                (pad + *c as f64 * (bw + gx), top + r as f64 * (bh + gy)),
            );
        }
    }
    let mut s = open(w as u32, h as u32, &format!("plan graph {}", plan.id));
    let _ = writeln!(s, "<defs><marker id=\"a\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M0 0L10 5L0 10z\" fill=\"{MUTED}\"/></marker></defs>");
    let _ = writeln!(
        s,
        "<rect width=\"100%\" height=\"100%\" rx=\"12\" fill=\"{PAPER}\"/>"
    );
    for e in &plan.edges {
        let (fx, fy) = pos[e.from.as_str()];
        let (tx, ty) = pos[e.to.as_str()];
        let (x1, y1, x2, y2) = (fx + bw, fy + bh / 2.0, tx, ty + bh / 2.0);
        let mx = (x1 + x2) / 2.0;
        let col = match e.on.as_str() {
            "unknown" | "unmet" => MUTED,
            "elapsed" | "met" | "escalate" | "collected" | "due" | "issued" => BRAND,
            _ => GREEN,
        };
        let on = highlight.is_some_and(|h| h == e.from || h == e.to);
        let op = if highlight.is_none() || on {
            "1"
        } else {
            "0.35"
        };
        let _ = writeln!(s, "<path d=\"M{x1:.1} {y1:.1} C{mx:.1} {y1:.1} {mx:.1} {y2:.1} {x2:.1} {y2:.1}\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{}\" opacity=\"{op}\" marker-end=\"url(#a)\"{}/>", if on { 2.5 } else { 1.5 }, if e.on == "unknown" { " stroke-dasharray=\"5 4\"" } else { "" });
        let ly = (y1 + y2) / 2.0 - 4.0;
        let _ = writeln!(s, "<text x=\"{mx:.1}\" y=\"{ly:.1}\" font-size=\"13\" fill=\"{col}\" text-anchor=\"middle\" opacity=\"{op}\" paint-order=\"stroke\" stroke=\"{PAPER}\" stroke-width=\"4\">{}</text>", esc(&e.on));
    }
    for n in &plan.nodes {
        let (x, y) = pos[n.id.as_str()];
        let hot = highlight == Some(n.id.as_str());
        let op = if highlight.is_none() || hot {
            "1"
        } else {
            "0.55"
        };
        let (fill, stroke, sw) = if hot {
            (BRAND_SOFT, BRAND, 3)
        } else {
            (CARD, LINE, 1)
        };
        let _ = writeln!(s, "<g opacity=\"{op}\"><rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw}\" height=\"{bh}\" rx=\"10\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>");
        let _ = writeln!(s, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"15\" font-weight=\"700\" fill=\"{INK}\">{}</text>", x + 12.0, y + 26.0, esc(&n.id));
        let _ = writeln!(
            s,
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\" fill=\"{MUTED}\">{}</text></g>",
            x + 12.0,
            y + 47.0,
            esc(n.spec.kind())
        );
    }
    s.push_str("</svg>\n");
    themed(s)
}

// --- Illustrations: one visual language. A pulse line (the principal's check-ins) breaks into a
// gap; a pre-agreed path (dashed, brand blue) carries on through friends and nodes to a sealed
// item. No faces, no drama: shapes, a few symbols, generous space.

fn pulse(s: &mut String, x: f64, y: f64, len: f64, broken_at: f64) {
    let mut d = format!("M{x:.0} {y:.0}");
    let mut cx = x;
    while cx < x + broken_at {
        let _ = write!(d, " l14 0 l6 -18 l8 34 l6 -16 l10 0");
        cx += 44.0;
    }
    let _ = writeln!(s, "<path d=\"{d}\" fill=\"none\" stroke=\"{GREEN}\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
    let _ = writeln!(s, "<path d=\"M{:.0} {y:.0} h{:.0}\" stroke=\"{MUTED}\" stroke-width=\"4\" stroke-dasharray=\"2 12\" stroke-linecap=\"round\"/>", cx + 8.0, (len - broken_at - 8.0).max(0.0));
}

fn phone(s: &mut String, x: f64, y: f64) {
    let _ = writeln!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"64\" height=\"112\" rx=\"12\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\"/><rect x=\"{}\" y=\"{}\" width=\"48\" height=\"72\" rx=\"4\" fill=\"{BRAND_SOFT}\"/><circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"{INK}\"/>", x + 8.0, y + 14.0, x + 32.0, y + 98.0);
}

fn person(s: &mut String, x: f64, y: f64, col: &str) {
    let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"14\" fill=\"{col}\"/><path d=\"M{} {} q{} -34 48 0\" fill=\"{col}\"/>", x - 24.0, y + 44.0, 24.0);
}

fn check(s: &mut String, x: f64, y: f64, col: &str) {
    let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"16\" fill=\"#fff\" stroke=\"{col}\" stroke-width=\"3\"/><path d=\"M{} {} l6 6 l11 -12\" fill=\"none\" stroke=\"{col}\" stroke-width=\"3.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", x - 8.0, y);
}

fn question(s: &mut String, x: f64, y: f64) {
    let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"22\" fill=\"#fff\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-dasharray=\"6 5\"/><text x=\"{x}\" y=\"{}\" font-size=\"26\" font-weight=\"700\" fill=\"{MUTED}\" text-anchor=\"middle\">?</text>", y + 9.0);
}

fn hourglass(s: &mut String, x: f64, y: f64) {
    let _ = writeln!(s, "<path d=\"M{x} {y} h36 M{x} {} h36 M{} {y} c0 22 26 22 26 30 c0 8 -26 8 -26 30 M{} {y} c0 22 -26 22 -26 30 c0 8 26 8 26 30\" fill=\"none\" stroke=\"{AMBER}\" stroke-width=\"3\" stroke-linecap=\"round\"/><path d=\"M{} {} l10 -9 l10 9 z\" fill=\"{AMBER}\"/>", y + 60.0, x + 5.0, x + 31.0, x + 8.0, y + 56.0);
}

fn sealed(s: &mut String, x: f64, y: f64) {
    let _ = writeln!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"120\" height=\"88\" rx=\"10\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\"/><path d=\"M{x} {} h120\" stroke=\"{INK}\" stroke-width=\"3\"/><circle cx=\"{}\" cy=\"{}\" r=\"16\" fill=\"{RED}\"/><path d=\"M{} {} v-6 a6 6 0 0 1 12 0 v6\" fill=\"none\" stroke=\"#fff\" stroke-width=\"3\"/><rect x=\"{}\" y=\"{}\" width=\"16\" height=\"11\" rx=\"2\" fill=\"#fff\"/>", y + 26.0, x + 60.0, y + 56.0, x + 54.0, y + 54.0, x + 52.0, y + 53.0);
}

fn server(s: &mut String, x: f64, y: f64, state: &str) {
    let _ = writeln!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"96\" height=\"34\" rx=\"6\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"2.5\"/><rect x=\"{x}\" y=\"{}\" width=\"96\" height=\"34\" rx=\"6\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"2.5\"/><circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"{GREEN}\"/><circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"{}\"/>", y + 40.0, x + 14.0, y + 17.0, x + 14.0, y + 57.0, if state == "ok" { GREEN } else { AMBER });
    match state {
        "ok" => check(s, x + 96.0, y, GREEN),
        _ => {
            let _ = writeln!(s, "<circle cx=\"{}\" cy=\"{y}\" r=\"16\" fill=\"#fff\" stroke=\"{AMBER}\" stroke-width=\"3\"/><path d=\"M{} {} v12 M{} {} v12\" stroke=\"{AMBER}\" stroke-width=\"4\" stroke-linecap=\"round\"/>", x + 96.0, x + 91.0, y - 6.0, x + 101.0, y - 6.0);
        }
    }
}

fn path(s: &mut String, d: &str) {
    let _ = writeln!(s, "<path d=\"{d}\" fill=\"none\" stroke=\"{BRAND}\" stroke-width=\"3\" stroke-dasharray=\"10 8\" stroke-linecap=\"round\"/>");
}

fn backdrop(s: &mut String, w: f64, h: f64) {
    let _ = writeln!(s, "<defs><linearGradient id=\"bg\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#f8fafc\"/><stop offset=\"1\" stop-color=\"#e8eefc\"/></linearGradient></defs><rect width=\"{w}\" height=\"{h}\" rx=\"16\" fill=\"url(#bg)\"/>");
    for (i, r) in [220.0, 160.0, 100.0].iter().enumerate() {
        let _ = writeln!(s, "<circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"{r}\" fill=\"none\" stroke=\"{BRAND}\" opacity=\"{:.2}\"/>", w * 0.72, h * 0.5, 0.08 + i as f64 * 0.04);
    }
}

/// The landing illustration: check-ins that fall silent, three friends, three nodes and a hold
/// before a sealed archive.
pub fn hero() -> String {
    let (w, h) = (1200.0, 600.0);
    let mut s = open(w as u32, h as u32, "Grand Finale");
    backdrop(&mut s, w, h);
    phone(&mut s, 70.0, 230.0);
    pulse(&mut s, 150.0, 290.0, 300.0, 170.0);
    question(&mut s, 470.0, 290.0);
    path(
        &mut s,
        "M492 290 C540 290 540 170 600 170 M492 290 H600 M492 290 C540 290 540 410 600 410",
    );
    for (i, y) in [150.0, 270.0, 390.0].iter().enumerate() {
        person(&mut s, 630.0, *y, if i == 1 { MUTED } else { INK });
    }
    path(
        &mut s,
        "M672 190 C720 190 720 290 760 290 M672 310 H760 M672 430 C720 430 720 290 760 290",
    );
    for (i, y) in [200.0, 290.0, 380.0].iter().enumerate() {
        let _ = writeln!(s, "<rect x=\"770\" y=\"{}\" width=\"64\" height=\"44\" rx=\"8\" fill=\"#fff\" stroke=\"{VIOLET}\" stroke-width=\"3\"/>", y - 22.0);
        if i < 2 {
            check(&mut s, 834.0, y - 22.0, GREEN);
        }
    }
    path(&mut s, "M846 290 H900");
    hourglass(&mut s, 910.0, 260.0);
    path(&mut s, "M960 290 H1000");
    sealed(&mut s, 1010.0, 246.0);
    s.push_str("</svg>\n");
    s
}

/// The dark-theme twin of a light illustration: every colour of the light palette, read as a
/// quoted attribute value, is swapped once for its dark counterpart (no chained swaps), so the
/// drawing keeps its shapes and meaning and stops being a white card on a dark page. A colour
/// outside the palette is kept as it is.
pub fn dark(svg: &str) -> String {
    const SWAP: [(&str, &str); 14] = [
        ("#fff", "#1e293b"),
        ("#ffffff", "#1e293b"),
        ("#f8fafc", "#0b1220"),
        ("#e8eefc", "#111c33"),
        ("#f6f8fc", "#0b1220"),
        ("#0b1020", "#e2e8f0"),
        ("#1d4ed8", "#60a5fa"),
        ("#dbe6ff", "#1e3a8a"),
        ("#64748b", "#94a3b8"),
        ("#cbd5e1", "#475569"),
        ("#047857", "#34d399"),
        ("#b91c1c", "#f87171"),
        ("#b45309", "#fbbf24"),
        ("#6d28d9", "#a78bfa"),
    ];
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find("\"#") {
        out.push_str(&rest[..=at]);
        let value = &rest[at + 1..];
        let end = value.find('"').unwrap_or(value.len());
        let colour = &value[..end];
        match SWAP
            .iter()
            .find(|(light, _)| light.eq_ignore_ascii_case(colour))
        {
            Some((_, dark)) => out.push_str(dark),
            None => out.push_str(colour),
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    out
}

/// The illustration of an audience's deciding moment.
pub fn motif(name: &str) -> Result<String, String> {
    let (w, h) = (640.0, 400.0);
    let mut s = open(w as u32, h as u32, name);
    backdrop(&mut s, w, h);
    match name {
        // The hold leads to one handover. The letter waits aside: it would be a plan of its own.
        "archive" => {
            phone(&mut s, 40.0, 140.0);
            pulse(&mut s, 112.0, 196.0, 140.0, 80.0);
            hourglass(&mut s, 270.0, 166.0);
            path(&mut s, "M316 196 C360 196 360 110 400 110");
            sealed(&mut s, 410.0, 70.0);
            person(&mut s, 560.0, 96.0, INK);
            let _ = writeln!(s, "<g fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-dasharray=\"7 6\"><rect x=\"410\" y=\"260\" width=\"70\" height=\"60\" rx=\"6\"/><path d=\"M410 264 l35 26 l35 -26\"/></g>");
            person(&mut s, 560.0, 270.0, MUTED);
        }
        "friend" => {
            phone(&mut s, 50.0, 140.0);
            question(&mut s, 180.0, 196.0);
            path(&mut s, "M204 196 H330");
            person(&mut s, 370.0, 170.0, INK);
            check(&mut s, 410.0, 150.0, GREEN);
            let _ = writeln!(s, "<rect x=\"450\" y=\"130\" width=\"150\" height=\"110\" rx=\"12\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"2.5\"/><path d=\"M470 160 h110 M470 185 h80 M470 210 h95\" stroke=\"{MUTED}\" stroke-width=\"6\" stroke-linecap=\"round\"/>");
            check(&mut s, 600.0, 130.0, GREEN);
        }
        // A phone beyond the mountains, the agreed time, then someone close who gets in touch.
        "away" => {
            let _ = writeln!(s, "<path d=\"M30 300 L130 130 L190 226 L240 150 L330 300 Z\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\" stroke-linejoin=\"round\"/><path d=\"M104 174 L130 130 L154 168 L130 186 Z\" fill=\"#dbe6ff\" stroke=\"{INK}\" stroke-width=\"2\" stroke-linejoin=\"round\"/>");
            phone(&mut s, 200.0, 230.0);
            hourglass(&mut s, 360.0, 166.0);
            path(&mut s, "M404 196 H500");
            person(&mut s, 540.0, 172.0, INK);
            check(&mut s, 566.0, 142.0, GREEN);
        }
        // A motorcycle on the road, the agreed time, then the two people who learn of the silence.
        "ride" => {
            let _ = writeln!(s, "<path d=\"M20 262 H300\" stroke=\"{INK}\" stroke-width=\"4\" stroke-linecap=\"round\"/><path d=\"M34 282 h36 M98 282 h36 M162 282 h36 M226 282 h36\" stroke=\"{MUTED}\" stroke-width=\"4\" stroke-linecap=\"round\"/><g fill=\"none\" stroke=\"{INK}\" stroke-width=\"5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><circle cx=\"92\" cy=\"228\" r=\"32\" fill=\"#fff\"/><circle cx=\"226\" cy=\"228\" r=\"32\" fill=\"#fff\"/><path d=\"M92 228 L126 190 H190 L226 228 M190 190 L176 150 h-16 M126 190 L150 232 H184 L190 190\"/></g><path d=\"M92 184 h52 q10 0 14 -10 h30 q14 8 8 24 h-60 q-30 2 -44 -14 Z\" fill=\"{BRAND}\"/>");
            hourglass(&mut s, 340.0, 166.0);
            path(
                &mut s,
                "M384 196 C430 196 430 120 480 120 M384 196 C430 196 430 270 480 270",
            );
            person(&mut s, 530.0, 98.0, INK);
            person(&mut s, 530.0, 248.0, INK);
        }
        "outage" => {
            phone(&mut s, 60.0, 140.0);
            for (i, hgt) in [14.0, 26.0, 38.0, 50.0].iter().enumerate() {
                let x = 150.0 + i as f64 * 14.0;
                let _ = writeln!(
                    s,
                    "<rect x=\"{x}\" y=\"{}\" width=\"9\" height=\"{hgt}\" rx=\"2\" fill=\"{}\"/>",
                    240.0 - hgt,
                    if i < 1 { MUTED } else { "#cbd5e1" }
                );
            }
            let _ = writeln!(s, "<path d=\"M146 186 l60 60 M206 186 l-60 60\" stroke=\"{RED}\" stroke-width=\"4\" stroke-linecap=\"round\"/>");
            question(&mut s, 320.0, 200.0);
            let _ = writeln!(s, "<rect x=\"420\" y=\"150\" width=\"100\" height=\"100\" rx=\"50\" fill=\"#fff\" stroke=\"{AMBER}\" stroke-width=\"4\"/><path d=\"M455 175 v50 M485 175 v50\" stroke=\"{AMBER}\" stroke-width=\"10\" stroke-linecap=\"round\"/>");
            path(&mut s, "M344 200 H418");
        }
        "bundle" => {
            let _ = writeln!(s, "<rect x=\"60\" y=\"130\" width=\"170\" height=\"120\" rx=\"10\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\"/><path d=\"M60 136 l85 62 l85 -62\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"3\"/>");
            let _ = writeln!(s, "<circle cx=\"230\" cy=\"250\" r=\"24\" fill=\"{RED}\"/><path d=\"M222 248 v-8 a8 8 0 0 1 16 0 v8\" fill=\"none\" stroke=\"#fff\" stroke-width=\"3\"/><rect x=\"219\" y=\"247\" width=\"22\" height=\"15\" rx=\"3\" fill=\"#fff\"/>");
            hourglass(&mut s, 300.0, 160.0);
            path(&mut s, "M350 190 H470");
            person(&mut s, 520.0, 168.0, INK);
            let _ = writeln!(s, "<path d=\"M470 300 h120\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-dasharray=\"2 10\" stroke-linecap=\"round\"/><text x=\"530\" y=\"330\" font-size=\"14\" fill=\"{MUTED}\" text-anchor=\"middle\">1 : 1</text>");
        }
        "partition" => {
            for (x, y) in [(90.0, 120.0), (60.0, 230.0), (170.0, 190.0)] {
                let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"24\" fill=\"#fff\" stroke=\"{VIOLET}\" stroke-width=\"3\"/>");
            }
            let _ = writeln!(s, "<path d=\"M90 120 L60 230 L170 190 Z\" fill=\"none\" stroke=\"{VIOLET}\" stroke-width=\"2\" opacity=\"0.6\"/>");
            let _ = writeln!(s, "<path d=\"M300 60 l-20 50 l24 40 l-26 50 l24 44 l-22 60 l20 40\" fill=\"none\" stroke=\"{RED}\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
            for (x, y) in [(430.0, 140.0), (520.0, 230.0)] {
                let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"24\" fill=\"#fff\" stroke=\"{VIOLET}\" stroke-width=\"3\"/>");
            }
            question(&mut s, 520.0, 110.0);
            let _ = writeln!(s, "<circle cx=\"420\" cy=\"300\" r=\"30\" fill=\"#fff\" stroke=\"{AMBER}\" stroke-width=\"3\"/><path d=\"M420 300 v-18 M420 300 l14 8\" stroke=\"{AMBER}\" stroke-width=\"3\" stroke-linecap=\"round\"/>");
            path(&mut s, "M190 260 C260 340 340 330 390 305");
        }
        "nodes" => {
            server(&mut s, 70.0, 100.0, "ok");
            server(&mut s, 70.0, 230.0, "ok");
            server(&mut s, 250.0, 165.0, "hold");
            path(
                &mut s,
                "M182 134 C220 134 220 199 248 199 M182 264 C220 264 220 230 248 230",
            );
            let _ = writeln!(s, "<rect x=\"400\" y=\"120\" width=\"200\" height=\"150\" rx=\"10\" fill=\"{TERMINAL}\" stroke=\"{MUTED}\"/><text x=\"416\" y=\"152\" font-size=\"14\" fill=\"#93c5fd\" font-family=\"monospace\">$ grand-finale</text><text x=\"416\" y=\"176\" font-size=\"14\" fill=\"#e2e8f0\" font-family=\"monospace\">  check</text><text x=\"416\" y=\"206\" font-size=\"14\" fill=\"#86efac\" font-family=\"monospace\">ok  15/15</text>");
        }
        // A maintainer's check-ins fall silent, the hold runs, then the repository's branch is
        // handed along the pre-agreed path to one named successor.
        "successor" => {
            phone(&mut s, 40.0, 140.0);
            pulse(&mut s, 112.0, 196.0, 140.0, 80.0);
            hourglass(&mut s, 270.0, 166.0);
            path(&mut s, "M316 196 H396");
            let _ = writeln!(s, "<rect x=\"400\" y=\"140\" width=\"112\" height=\"112\" rx=\"10\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\"/><path d=\"M432 172 V222 M432 206 C432 186 482 200 482 180\" fill=\"none\" stroke=\"{BRAND}\" stroke-width=\"3\"/>");
            for (x, y) in [(432.0, 164.0), (432.0, 230.0), (482.0, 172.0)] {
                let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"8\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"3\"/>");
            }
            path(&mut s, "M516 196 H556");
            person(&mut s, 590.0, 172.0, INK);
            check(&mut s, 612.0, 142.0, GREEN);
        }
        // A calm month of one person's check-ins: every ring of the calendar line closes green.
        "steady" => {
            phone(&mut s, 50.0, 140.0);
            check(&mut s, 122.0, 150.0, GREEN);
            let _ = writeln!(s, "<path d=\"M176 210 H590\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-linecap=\"round\"/>");
            for (i, x) in [230.0, 340.0, 450.0, 560.0].iter().enumerate() {
                let col = if i < 2 { GREEN } else { "#cbd5e1" };
                let _ = writeln!(s, "<circle cx=\"{x}\" cy=\"210\" r=\"24\" fill=\"#fff\" stroke=\"{col}\" stroke-width=\"4\"/>");
                if i < 2 {
                    let _ = writeln!(s, "<path d=\"M{} 211 l7 7 l13 -15\" fill=\"none\" stroke=\"{GREEN}\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>", x - 10.0);
                }
            }
            let _ = writeln!(s, "<path d=\"M300 320 h60 v18 a22 22 0 0 1 -22 22 h-16 a22 22 0 0 1 -22 -22 Z M360 326 h10 a10 10 0 0 1 0 20 h-11\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\"/><path d=\"M318 306 q6 -8 0 -16 M340 306 q6 -8 0 -16\" fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-linecap=\"round\"/>");
        }
        // A workshop's ledger, the deadline that passed and the late reply that still counts.
        "workshop" => {
            let _ = writeln!(s, "<path d=\"M60 150 C90 134 130 134 150 150 C170 134 210 134 240 150 V270 C210 256 170 256 150 272 C130 256 90 256 60 270 Z\" fill=\"#fff\" stroke=\"{INK}\" stroke-width=\"3\" stroke-linejoin=\"round\"/><path d=\"M150 150 V272\" stroke=\"{INK}\" stroke-width=\"2.5\"/><path d=\"M78 176 h52 M78 196 h44 M170 176 h52 M170 196 h44\" stroke=\"{MUTED}\" stroke-width=\"5\" stroke-linecap=\"round\"/><path d=\"M196 140 V178 L206 169 L216 178 V142\" fill=\"{BRAND}\"/>");
            path(&mut s, "M252 210 H320");
            hourglass(&mut s, 330.0, 180.0);
            let _ = writeln!(s, "<path d=\"M410 120 V300\" stroke=\"{AMBER}\" stroke-width=\"3\" stroke-dasharray=\"8 7\"/>");
            path(&mut s, "M376 210 H452");
            let _ = writeln!(s, "<rect x=\"460\" y=\"160\" width=\"130\" height=\"96\" rx=\"12\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"3\"/><path d=\"M480 222 C492 190 502 236 514 206 C522 190 530 226 546 210\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"3\" stroke-linecap=\"round\"/>");
            check(&mut s, 590.0, 160.0, GREEN);
        }
        // A station keeps sending by itself; its traces reach the plan and stop short of a reply.
        "station" => {
            let _ = writeln!(s, "<path d=\"M84 300 L120 150 L156 300 M94 258 H146 M104 216 H136\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"4\" stroke-linecap=\"round\"/><circle cx=\"120\" cy=\"138\" r=\"12\" fill=\"{BRAND}\"/><path d=\"M146 116 a34 34 0 0 1 0 44 M164 100 a58 58 0 0 1 0 76\" fill=\"none\" stroke=\"{BRAND}\" stroke-width=\"4\" stroke-linecap=\"round\"/><path d=\"M40 326 q20 -12 40 0 t40 0 t40 0 t40 0\" fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"3\"/>");
            for (i, y) in [130.0, 200.0, 270.0].iter().enumerate() {
                path(&mut s, &format!("M210 {y} H300"));
                let _ = writeln!(s, "<rect x=\"310\" y=\"{}\" width=\"96\" height=\"44\" rx=\"8\" fill=\"#fff\" stroke=\"{MUTED}\" stroke-width=\"3\"/><path d=\"M326 {y} h{}\" stroke=\"{MUTED}\" stroke-width=\"6\" stroke-linecap=\"round\"/>", y - 22.0, 62 - i * 14);
            }
            let _ = writeln!(s, "<path d=\"M440 104 V300\" stroke=\"{AMBER}\" stroke-width=\"4\" stroke-linecap=\"round\"/>");
            question(&mut s, 520.0, 200.0);
        }
        // Forged replies meet the check: each one is refused, and the sealed file stays shut.
        "forgery" => {
            for (i, y) in [110.0, 200.0, 290.0].iter().enumerate() {
                let _ = writeln!(s, "<rect x=\"60\" y=\"{}\" width=\"120\" height=\"64\" rx=\"10\" fill=\"#fff\" stroke=\"{MUTED}\" stroke-width=\"3\"/><path d=\"M78 {y} c10 -24 18 18 30 -8 s16 18 {} 0\" fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-linecap=\"round\"/>", y - 32.0, 34 + i * 8);
                path(&mut s, &format!("M186 {y} H262"));
                let _ = writeln!(s, "<circle cx=\"284\" cy=\"{y}\" r=\"18\" fill=\"{RED}\"/><path d=\"M277 {} l14 14 m0 -14 l-14 14\" stroke=\"#fff\" stroke-width=\"4\" stroke-linecap=\"round\"/>", y - 7.0);
            }
            let _ = writeln!(s, "<path d=\"M400 92 L468 116 V198 C468 254 436 286 400 304 C364 286 332 254 332 198 V116 Z\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"4\" stroke-linejoin=\"round\"/><circle cx=\"390\" cy=\"186\" r=\"15\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"5\"/><path d=\"M405 186 h34 v14 m-14 -14 v10\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"5\" stroke-linecap=\"round\"/>");
            sealed(&mut s, 494.0, 170.0);
        }
        // A stand-down sent before its cycle opens stops nothing; the one sent in time does.
        "ridge" => {
            let _ = writeln!(s, "<path d=\"M30 330 L150 170 L220 250 L320 120 L430 260 L500 190 L610 330 Z\" fill=\"#dbe6ff\" stroke=\"{INK}\" stroke-width=\"3\" stroke-linejoin=\"round\"/>");
            path(&mut s, "M70 330 C160 300 210 320 300 290 S470 310 560 280");
            let _ = writeln!(s, "<path d=\"M330 70 V340\" stroke=\"{AMBER}\" stroke-width=\"3\" stroke-dasharray=\"8 7\"/>");
            let _ = writeln!(s, "<rect x=\"110\" y=\"80\" width=\"90\" height=\"56\" rx=\"8\" fill=\"#fff\" stroke=\"{MUTED}\" stroke-width=\"3\"/><path d=\"M112 84 l43 30 l43 -30\" fill=\"none\" stroke=\"{MUTED}\" stroke-width=\"3\"/><path d=\"M208 108 h70\" stroke=\"#cbd5e1\" stroke-width=\"4\" stroke-dasharray=\"4 9\" stroke-linecap=\"round\"/>");
            let _ = writeln!(s, "<rect x=\"450\" y=\"80\" width=\"90\" height=\"56\" rx=\"8\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"3\"/><path d=\"M452 84 l43 30 l43 -30\" fill=\"none\" stroke=\"{BRAND}\" stroke-width=\"3\"/>");
            check(&mut s, 540.0, 80.0, GREEN);
        }
        // An evening street: the time to answer runs out, and two chosen people get one notice.
        "lamplight" => {
            for x in [80.0, 220.0] {
                let _ = writeln!(s, "<path d=\"M{x} 320 V130 c0 -30 44 -30 44 0\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"4\" stroke-linecap=\"round\"/><path d=\"M{a} 146 L{b} 320 H{c} Z\" fill=\"{AMBER}\" opacity=\"0.14\"/><path d=\"M{d} 146 a14 14 0 0 1 28 0 Z\" fill=\"{AMBER}\"/>", a = x + 44.0, b = x + 6.0, c = x + 84.0, d = x + 30.0);
            }
            let _ = writeln!(s, "<path d=\"M40 322 H600\" stroke=\"{MUTED}\" stroke-width=\"3\" stroke-linecap=\"round\"/>");
            phone(&mut s, 330.0, 130.0);
            path(
                &mut s,
                "M400 190 C450 190 450 120 490 120 M400 190 C450 190 450 260 490 260",
            );
            person(&mut s, 520.0, 96.0, INK);
            person(&mut s, 520.0, 236.0, INK);
            for y in [96.0, 236.0] {
                let _ = writeln!(s, "<path d=\"M566 {} a10 10 0 0 1 20 0 v12 h4 h-28 h4 Z M572 {} a4 4 0 0 0 8 0\" fill=\"#fff\" stroke=\"{BRAND}\" stroke-width=\"3\" stroke-linejoin=\"round\"/>", y, y + 16.0);
            }
        }
        other => {
            return Err(format!(
                "no illustration for motif '{other}' (xtask/src/svg.rs)"
            ))
        }
    }
    s.push_str("</svg>\n");
    Ok(s)
}

/// Draws a whole scene into an open picture.
type Draw = fn(&mut String);

/// An audience's portrait (768x480, the editorial photographs' size) for an audience that has no
/// photograph yet: the invented person of its motif (`crate::portrait`) on the cards' backdrop.
pub fn portrait(motif: &str) -> Result<String, String> {
    let scene: Option<(&str, Draw)> = match motif {
        "away" => Some((
            "A hiker with a backpack, seen from behind, above the valleys",
            crate::scene::away,
        )),
        "ride" => Some((
            "A motorcycle rider, seen from behind, on an open road",
            crate::scene::ride,
        )),
        _ => None,
    };
    if let Some((label, draw)) = scene {
        let mut s = open(768, 480, label);
        draw(&mut s);
        s.push_str("</svg>\n");
        return Ok(s);
    }
    let person = crate::portrait::persona(motif)?;
    let mut s = open(768, 480, "A drawn, invented person");
    let _ = writeln!(s, "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#0b1020\"/><stop offset=\"1\" stop-color=\"#1e3a8a\"/></linearGradient></defs><rect width=\"768\" height=\"480\" fill=\"url(#g)\"/>");
    s.push_str("<g transform=\"translate(217 0) scale(0.76)\">\n");
    crate::portrait::group(&mut s, &[&person], 0.0);
    s.push_str("</g>\n</svg>\n");
    Ok(s)
}

/// The photograph a card is laid over by scripts/cards.mjs: a file under site/static, and where
/// its frame begins; it reaches the card's right edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub file: String,
    pub left: u32,
}

/// A 1200x630 social card: kicker, a title of up to four lines and a summary of up to three in
/// the left column, and on the right the people the page is for: their photograph, or the drawn
/// ones (`crate::portrait::group`) when there is none.
/// The address a card prints: the site's address without its scheme or closing slash, with `/en`
/// on an English card.
pub fn site_label(base_url: &str, lang: &str) -> String {
    let bare = base_url
        .split_once("://")
        .map_or(base_url, |(_, rest)| rest);
    let bare = bare.trim_end_matches('/');
    if lang == "cs" {
        bare.to_string()
    } else {
        format!("{bare}/{lang}")
    }
}

#[allow(clippy::too_many_arguments)]
pub fn card_with(
    base_url: &str,
    kicker: &str,
    title: &str,
    sub: &str,
    lang: &str,
    people: &[&crate::portrait::Persona],
    photo: Option<&Photo>,
) -> String {
    let person = (photo.is_some() || !people.is_empty()).then_some(());
    let mut s = open(1200, 630, title);
    if let Some(p) = photo {
        s = s.replacen(
            "<svg ",
            &format!(
                "<svg data-photo=\"{}\" data-left=\"{}\" ",
                esc(&p.file),
                p.left
            ),
            1,
        );
        // The photograph lies under the card: the shade is solid under the text and clears where
        // the people are.
        let (solid, clear) = if p.left == 0 { (30, 66) } else { (51, 70) };
        let _ = writeln!(s, "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"{solid}%\" stop-color=\"#0b1533\"/><stop offset=\"{clear}%\" stop-color=\"#0b1533\" stop-opacity=\"0\"/></linearGradient></defs><rect width=\"1200\" height=\"630\" fill=\"url(#g)\"/>");
    } else {
        let _ = writeln!(s, "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#0b1020\"/><stop offset=\"1\" stop-color=\"#1e3a8a\"/></linearGradient></defs><rect width=\"1200\" height=\"630\" fill=\"url(#g)\"/>");
        crate::portrait::group(&mut s, people, 760.0);
    }
    let (title_w, title_lines, title_px, title_dy, sub_w, sub_px) = if person.is_some() {
        (21, 4, 52, 60.0, 42, 25)
    } else {
        (30, 3, 60, 72.0, 62, 28)
    };
    let _ = writeln!(
        s,
        "<rect x=\"72\" y=\"72\" width=\"64\" height=\"8\" rx=\"4\" fill=\"#60a5fa\"/>"
    );
    let _ = writeln!(
        s,
        "<text x=\"72\" y=\"128\" font-size=\"30\" fill=\"#93c5fd\" font-weight=\"700\">{}</text>",
        esc(kicker)
    );
    let mut y = 210.0;
    for l in wrap(title, title_w, title_lines) {
        let _ = writeln!(s, "<text x=\"72\" y=\"{y}\" font-size=\"{title_px}\" font-weight=\"800\" fill=\"#ffffff\">{}</text>", esc(&l));
        y += title_dy;
    }
    y += 12.0;
    for l in wrap(sub, sub_w, 3) {
        let _ = writeln!(
            s,
            "<text x=\"72\" y=\"{y}\" font-size=\"{sub_px}\" fill=\"#cbd5e1\">{}</text>",
            esc(&l)
        );
        y += 40.0;
    }
    // The motif: a pulse that breaks, then a pre-agreed dashed path.
    let _ = writeln!(s, "<path d=\"M72 570 h40 l8 -22 l10 40 l8 -18 h40\" fill=\"none\" stroke=\"#34d399\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><path d=\"M190 570 h120\" stroke=\"#60a5fa\" stroke-width=\"4\" stroke-dasharray=\"10 8\" stroke-linecap=\"round\"/>");
    let site = site_label(base_url, lang);
    let (url_x, url_anchor) = if person.is_some() {
        (340, "start")
    } else {
        (1128, "end")
    };
    let _ = writeln!(s, "<text x=\"{url_x}\" y=\"582\" font-size=\"24\" fill=\"#93c5fd\" text-anchor=\"{url_anchor}\">{site}</text>");
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_with_a_photograph_names_it_and_draws_nobody() {
        let drawn = crate::portrait::persona("friend").unwrap();
        let photo = Photo {
            file: "img/a.webp".into(),
            left: 600,
        };
        let card = card_with(
            "https://example.test/",
            "K",
            "T",
            "S",
            "cs",
            &[&drawn],
            Some(&photo),
        );
        assert!(card.contains("data-photo=\"img/a.webp\" data-left=\"600\""));
        assert!(card.contains("stop-opacity=\"0\""));
        let plain = card_with(
            "https://example.test/",
            "K",
            "T",
            "S",
            "cs",
            &[&drawn],
            None,
        );
        assert!(!plain.contains("data-photo") && plain.len() > 2 * card.len());
        assert!(card.contains(">example.test</text>"));
    }

    #[test]
    fn a_card_prints_the_site_address_it_is_given() {
        assert_eq!(site_label("https://ifever.dev/", "cs"), "ifever.dev");
        assert_eq!(site_label("https://ifever.dev/", "en"), "ifever.dev/en");
        assert_eq!(
            site_label("https://example.test/sub/", "en"),
            "example.test/sub/en"
        );
        assert_eq!(site_label("example.test", "cs"), "example.test");
    }

    #[test]
    fn a_dark_twin_swaps_each_palette_colour_once_and_keeps_the_rest() {
        let light = "<rect fill=\"#fff\"/><path stroke=\"#0B1020\"/><stop stop-color=\"#e2e8f0\"/><circle fill=\"#123456\"/><text>#fff</text><a href=\"#top\"/><x y=\"#";
        let d = dark(light);
        assert_eq!(
            d,
            "<rect fill=\"#1e293b\"/><path stroke=\"#e2e8f0\"/><stop stop-color=\"#e2e8f0\"/><circle fill=\"#123456\"/><text>#fff</text><a href=\"#top\"/><x y=\"#"
        );
        let nodes = motif("nodes").unwrap();
        assert!(
            dark(&nodes).contains(&format!("fill=\"{TERMINAL}\"")),
            "a terminal stays dark"
        );
        let motif = motif("friend").unwrap();
        let twin = dark(&motif);
        assert!(
            !twin.contains("\"#fff\"") && !twin.contains("\"#f8fafc\""),
            "no light surface stays"
        );
        assert_eq!(
            twin.matches('<').count(),
            motif.matches('<').count(),
            "same shapes"
        );
    }

    #[test]
    fn wrap_binds_one_letter_words_and_cuts_at_a_word() {
        let l = wrap("Shoda přátel: k různých přátel s různými klíči", 21, 4);
        assert!(
            l.iter().all(|x| !x.ends_with(" k") && !x.ends_with(" s")),
            "{l:?}"
        );
        assert!(l.iter().any(|x| x.contains("k\u{a0}různých")), "{l:?}");
        let cut = wrap("one two three four five six seven eight nine ten", 10, 2);
        assert_eq!(cut.len(), 2);
        assert!(
            cut[1].ends_with('…') && cut[1].chars().count() <= 10,
            "{cut:?}"
        );
        assert_eq!(wrap("abcdefghijklmnop qr", 5, 1), vec!["abcd…"]);
    }
}
