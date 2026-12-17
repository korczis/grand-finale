//! The site's design, derived from AlgoGlyph: `site/styles/theme.gen.css` is written from the
//! AlgoGlyph revision the workspace already pins (Cargo.toml, `algoglyph-kernels`), never typed.
//!
//! - The palette and fonts are AlgoGlyph's `@theme` (`src/styles/app.css`): the primary scale,
//!   its brand mapping and the sans, body and mono fonts.
//! - The surfaces are AlgoGlyph's shell (`index.html`): the page ground is `<body>`'s background,
//!   a panel is the sidebar's background, a line is the sidebar's border, in light and dark.
//! - Every other Flowbite 4 semantic token keeps Flowbite's meaning; its brand family (blue) is
//!   replaced by AlgoGlyph's primary scale, in light and dark.
//!
//! Rule: `project.site-derives-from-algoglyph`. `cargo xtask gen --check` refuses drift.

use crate::util::Out;
use std::path::{Path, PathBuf};

pub const OUT: &str = "site/styles/theme.gen.css";
const FLOWBITE_THEME: &str = "node_modules/flowbite/src/themes/default.css";

/// The tokens a surface role sets in Flowbite 4, with the AlgoGlyph element and class that
/// supplies its value.
const ROLES: [(&str, &str, &str); 3] = [
    ("--color-neutral-primary-soft", "body", "bg"),
    ("--color-neutral-primary", "sidebar", "bg"),
    ("--color-default", "sidebar", "border"),
];

pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let (ag, rev) = algoglyph_root(root)?;
    let app = read(&ag.join("src/styles/app.css"))?;
    let index = read(&ag.join("index.html"))?;
    let flowbite = read(&root.join(FLOWBITE_THEME))?;
    let css = render(&app, &index, &flowbite, &rev)?;
    out.write(root, OUT, &css)
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("design: {}: {e}", p.display()))
}

/// The pinned AlgoGlyph checkout (from `cargo metadata`) and the revision Cargo.toml pins.
fn algoglyph_root(root: &Path) -> Result<(PathBuf, String), String> {
    let manifest = read(&root.join("Cargo.toml"))?;
    let rev = manifest
        .lines()
        .find(|l| l.trim_start().starts_with("algoglyph-kernels"))
        .and_then(|l| l.split("rev = \"").nth(1))
        .and_then(|r| r.split('"').next())
        .ok_or("design: Cargo.toml pins no algoglyph-kernels rev")?
        .to_string();
    let meta = std::process::Command::new(std::env::var("CARGO").unwrap_or("cargo".into()))
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("design: cargo metadata: {e}"))?;
    if !meta.status.success() {
        return Err(format!(
            "design: cargo metadata failed: {}",
            String::from_utf8_lossy(&meta.stderr)
        ));
    }
    let v: serde_json::Value =
        serde_json::from_slice(&meta.stdout).map_err(|e| format!("design: {e}"))?;
    let path = v["packages"]
        .as_array()
        .and_then(|ps| ps.iter().find(|p| p["name"] == "algoglyph-kernels"))
        .and_then(|p| p["manifest_path"].as_str())
        .ok_or("design: cargo metadata lists no algoglyph-kernels")?;
    let mut dir = PathBuf::from(path);
    while dir.pop() {
        if dir.join("src/styles/app.css").is_file() && dir.join("index.html").is_file() {
            return Ok((dir, rev));
        }
    }
    Err(format!("design: no AlgoGlyph tree above {path}"))
}

/// The `--name: value;` declarations of the first block that opens with `head`.
fn block<'a>(css: &'a str, head: &str) -> Result<Vec<(&'a str, &'a str)>, String> {
    let start = css.find(head).ok_or(format!("design: no `{head}` block"))?;
    let body = &css[start..];
    let open = body.find('{').ok_or("design: unterminated block")?;
    let close = body.find("\n}").ok_or("design: unterminated block")?;
    Ok(body[open + 1..close]
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let (k, v) = l.strip_prefix("--")?.split_once(':')?;
            Some((k.trim(), v.trim().trim_end_matches(';').trim()))
        })
        .collect())
}

/// The classes of the first element whose opening tag contains `needle`.
fn classes<'a>(html: &'a str, needle: &str) -> Result<Vec<&'a str>, String> {
    let at = html
        .find(needle)
        .ok_or(format!("design: no `{needle}` in index.html"))?;
    let tag_start = if html[at..].starts_with('<') {
        at
    } else {
        html[..at].rfind('<').unwrap_or(at)
    };
    let tag = &html[tag_start..tag_start + html[tag_start..].find('>').unwrap_or(0)];
    let cls = tag
        .split("class=\"")
        .nth(1)
        .and_then(|c| c.split('"').next())
        .ok_or(format!("design: `{needle}` carries no class"))?;
    Ok(cls.split_whitespace().collect())
}

/// `bg-gray-800` -> `var(--color-gray-800)`; `bg-white` -> `var(--color-white)`.
fn colour(class: &str, prefix: &str) -> Option<String> {
    let rest = class.strip_prefix(prefix)?;
    let ok = rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && (rest == "white" || rest == "black" || rest.rsplit('-').next()?.parse::<u16>().is_ok());
    ok.then(|| format!("var(--color-{rest})"))
}

/// The value a role takes in light (`dark == false`) or dark mode from the element's classes.
fn role(html: &str, element: &str, what: &str, dark: bool) -> Result<String, String> {
    let needle = if element == "body" {
        "<body"
    } else {
        "id=\"sidebar\""
    };
    let cls = classes(html, needle)?;
    let prefix = if dark {
        format!("dark:{what}-")
    } else {
        format!("{what}-")
    };
    cls.iter()
        .find_map(|c| colour(c, &prefix))
        .ok_or(format!("design: {element} has no {prefix}<colour> class"))
}

pub fn render(app: &str, index: &str, flowbite: &str, rev: &str) -> Result<String, String> {
    let theme = block(app, "@theme")?;
    let keep = |k: &str| {
        k.starts_with("color-primary-")
            || k.starts_with("color-brand")
            || matches!(k, "font-sans" | "font-body" | "font-mono")
    };
    let mut s = format!(
        "/* Generated by `cargo xtask gen` (xtask/src/design.rs) from AlgoGlyph {rev}: the palette\n   and fonts of src/styles/app.css, the surfaces of index.html's shell, and Flowbite 4's\n   semantic tokens with AlgoGlyph's primary in place of blue. Do not edit: change AlgoGlyph\n   or the pin. Rule: project.site-derives-from-algoglyph. */\n\n@theme {{\n"
    );
    let mut n = 0;
    for (k, v) in &theme {
        if keep(k) {
            s.push_str(&format!("  --{k}: {v};\n"));
            n += 1;
        }
    }
    let scale = theme
        .iter()
        .filter(|(k, _)| k.starts_with("color-primary-"))
        .count();
    if scale != 11 || n == 0 {
        return Err(format!(
            "design: AlgoGlyph's @theme gave {scale} primary step(s), expected 50 to 950"
        ));
    }
    s.push_str("}\n");
    // Flowbite's light (@theme) and dark (.dark) brand tokens, blue -> primary.
    for (sel, head, dark) in [(":root", "@theme", false), (".dark", ".dark {", true)] {
        s.push_str(&format!("\n{sel} {{\n"));
        for (k, v) in block(flowbite, head)? {
            let own = !dark && theme.iter().any(|(t, _)| t == &k);
            if (k.starts_with("color-brand") || k.starts_with("color-fg-brand"))
                && v.contains("--color-blue-")
                && !own
            {
                s.push_str(&format!(
                    "  --{k}: {};\n",
                    v.replace("--color-blue-", "--color-primary-")
                ));
            }
        }
        for (token, element, what) in ROLES {
            s.push_str(&format!(
                "  {token}: {};\n",
                role(index, element, what, dark)?
            ));
        }
        s.push_str("}\n");
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "@theme {\n  --color-primary-50: #fff7ed;\n  --color-primary-100: #f1;\n  --color-primary-200: #f2;\n  --color-primary-300: #f3;\n  --color-primary-400: #f4;\n  --color-primary-500: #f5;\n  --color-primary-600: #f6;\n  --color-primary-700: #f7;\n  --color-primary-800: #f8;\n  --color-primary-900: #f9;\n  --color-primary-950: #fa;\n  --color-brand: var(--color-primary-600);\n  --color-studio-ground: #0b1120;\n  --font-sans: 'Inter';\n}\n";
    const INDEX: &str = "<body class=\"bg-gray-50 dark:bg-gray-900\">\n<aside id=\"sidebar\" class=\"bg-white border-r border-gray-200 dark:bg-gray-800 dark:border-gray-700\">";
    const FB: &str = "@theme {\n  --color-brand: var(--color-blue-700);\n  --color-heading: var(--color-gray-900);\n}\n.dark {\n  --color-fg-brand: var(--color-blue-500);\n}\n";

    #[test]
    fn palette_surfaces_and_brand_are_derived() {
        let css = render(APP, INDEX, FB, "abc").unwrap();
        assert!(css.contains("--color-primary-600: #f6;"));
        assert!(css.contains("--font-sans: 'Inter';"));
        assert!(
            !css.contains("studio"),
            "only the palette and fonts are taken"
        );
        assert!(
            !css.contains("--color-brand: var(--color-primary-700)"),
            "AlgoGlyph's own brand wins in light"
        );
        assert!(css.contains(".dark {\n  --color-fg-brand: var(--color-primary-500);"));
        assert!(css.contains("--color-neutral-primary: var(--color-white);"));
        assert!(css.contains("--color-neutral-primary: var(--color-gray-800);"));
        assert!(css.contains("--color-neutral-primary-soft: var(--color-gray-900);"));
        assert!(css.contains("--color-default: var(--color-gray-700);"));
        assert!(
            !css.contains("heading"),
            "a non-brand token keeps Flowbite's value"
        );
    }

    #[test]
    fn a_missing_source_is_refused() {
        assert!(render("", INDEX, FB, "x").is_err());
        assert!(render(APP, "<body class=\"x\">", FB, "x").is_err());
        assert!(render(APP, "<body class=\"bg-gray-50 dark:bg-gray-900\">", FB, "x").is_err());
        assert!(render(&APP.replace("primary-9", "p9"), INDEX, FB, "x").is_err());
    }
}
