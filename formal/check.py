#!/usr/bin/env python3
"""Check the Lean formal model of Grand Finale.

1. No `sorry`, `admit`, `native_decide` or `axiom` declaration in any Lean source.
2. The axiom audit (`lake env lean Audit.lean`): every theorem depends only on `propext`,
   `Classical.choice` and `Quot.sound` (skip with --no-audit when lake is not installed).
3. formal/invariants.toml: parses, has INV-001..INV-015 once each, every theorem is declared in
   the Lean sources, every Rust test is a `fn` in crates/, every scenario exists, every status is
   one of the seven labels of project.honest-status v2, a proved row never claims `operationally
   verified`, a row with a gap never claims more than `documented`, and every row has its
   Czech title (cs.title).

Exit 0 when every check passes, 1 otherwise. --root points at another repository root (tests).
--json PATH also writes the result as grand-finale.formal-check/v1 for the verification report
(crates/gf-verify reads it): whether the audit ran, every error, and per invariant its theorem,
whether the theorem is declared, its status and its gap.
"""

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

LABELS = [
    "proposed",
    "illustrated",
    "documented",
    "simulated",
    "implemented",
    "integration-tested",
    "operationally verified",
]
ALLOWED_AXIOMS = {"propext", "Classical.choice", "Quot.sound"}
FORBIDDEN = re.compile(r"\b(sorry|admit|native_decide)\b|^\s*(private\s+)?axiom\s", re.M)
COMMENT = re.compile(r"/-.*?-/|--[^\n]*", re.S)


def lean_sources(project: Path) -> list[Path]:
    return sorted(p for p in project.rglob("*.lean") if ".lake" not in p.parts)


def check_sources(project: Path, errors: list[str]) -> str:
    """Return the concatenated sources without comments."""
    code = []
    for path in lean_sources(project):
        text = COMMENT.sub("", path.read_text(encoding="utf-8"))
        for m in FORBIDDEN.finditer(text):
            line = text.count("\n", 0, m.start()) + 1
            errors.append(f"{path}: forbidden `{m.group(0).strip()}` near line {line}")
        code.append(text)
    return "\n".join(code)


def check_audit(project: Path, errors: list[str]) -> None:
    proc = subprocess.run(
        ["lake", "env", "lean", "Audit.lean"], cwd=project, capture_output=True, text=True
    )
    out = proc.stdout + proc.stderr
    if proc.returncode != 0 or "AUDIT OK" not in out:
        errors.append(f"axiom audit failed (exit {proc.returncode}):\n{out[-2000:]}")
        return
    for m in re.finditer(r"depends on axioms: \[([^\]]*)\]", out):
        used = {a.strip() for a in m.group(1).split(",") if a.strip()}
        if used - ALLOWED_AXIOMS:
            errors.append(f"disallowed axioms {sorted(used - ALLOWED_AXIOMS)}")
    if re.search(r"does not depend on any axioms|depends on axioms", out) is None:
        errors.append("axiom audit printed no #print axioms line")
    print(out.strip().splitlines()[-1])


def declared(name: str, code: str) -> bool:
    short = name.removeprefix("GrandFinale.")
    if "." in short:
        return False
    return re.search(rf"^\s*theorem\s+{re.escape(short)}\b", code, re.M) is not None


def check_table(root: Path, code: str, errors: list[str]) -> int:
    with open(root / "formal" / "invariants.toml", "rb") as f:
        rows = tomllib.load(f).get("invariant", [])
    rust = "\n".join(
        p.read_text(encoding="utf-8")
        for p in (root / "crates").rglob("*.rs")
        if "target" not in p.parts
    )
    rows_out = []
    want = [f"INV-{n:03d}" for n in range(1, 16)]
    ids = [r.get("id") for r in rows]
    if ids != want:
        errors.append(f"invariants.toml ids {ids} != {want}")
    allowed_keys = {
        "id", "title", "theorem", "rust_tests", "scenarios", "status", "gap", "scenarios_note", "cs",
    }
    for r in rows:
        rid = r.get("id", "?")
        for key in sorted(set(r) - allowed_keys):
            errors.append(f"{rid}: unknown key {key}")
        for key in ("title", "theorem", "status"):
            if not isinstance(r.get(key), str) or not r[key]:
                errors.append(f"{rid}: missing {key}")
        cs = r.get("cs")
        if not isinstance(cs, dict) or not isinstance(cs.get("title"), str) or not cs["title"]:
            errors.append(f"{rid}: missing cs.title, the Czech twin of title")
        else:
            for key in sorted(set(cs) - {"title", "gap"}):
                errors.append(f"{rid}: unknown key cs.{key}")
            if bool(cs.get("gap")) != bool(r.get("gap")):
                errors.append(f"{rid}: cs.gap must exist exactly when gap does")
        theorem = r.get("theorem", "")
        rows_out.append({
            "id": rid,
            "theorem": theorem,
            "declared": declared(theorem, code),
            "status": r.get("status"),
            "gap": r.get("gap"),
        })
        if not declared(theorem, code):
            errors.append(f"{rid}: theorem {theorem} is not declared in formal/GrandFinale")
        tests, scens = r.get("rust_tests"), r.get("scenarios")
        if not isinstance(tests, list) or not isinstance(scens, list):
            errors.append(f"{rid}: rust_tests and scenarios must be lists")
            continue
        for t in tests:
            if re.search(rf"\bfn\s+{re.escape(t)}\s*\(", rust) is None:
                errors.append(f"{rid}: Rust test fn {t} not found in crates/")
        for s in scens:
            if not (root / "fixtures" / "scenarios" / f"{s}.scenario.json").is_file():
                errors.append(f"{rid}: scenario fixtures/scenarios/{s}.scenario.json not found")
        gap = r.get("gap")
        if not tests and not gap:
            errors.append(f"{rid}: no Rust test and no gap")
        if not scens and not gap and not r.get("scenarios_note"):
            errors.append(f"{rid}: no scenario and neither gap nor scenarios_note")
        status = r.get("status")
        if status not in LABELS:
            errors.append(f"{rid}: status {status!r} is not one of {LABELS}")
            continue
        if status == "operationally verified":
            errors.append(f"{rid}: a proof never shows `operationally verified`")
        if gap and LABELS.index(status) > LABELS.index("documented"):
            errors.append(f"{rid}: a row with a gap claims {status!r}, above `documented`")
    return rows_out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    ap.add_argument("--no-audit", action="store_true", help="skip the Lean axiom audit")
    ap.add_argument("--json", type=Path, help="also write the result as JSON to this file")
    args = ap.parse_args()
    project = args.root / "formal" / "GrandFinale"
    errors: list[str] = []
    code = check_sources(project, errors)
    if not args.no_audit:
        check_audit(project, errors)
    rows = check_table(args.root, code, errors)
    n = len(rows)
    if args.json:
        result = {
            "schema": "grand-finale.formal-check/v1",
            "audit": "skipped" if args.no_audit else "ran",
            "ok": not errors,
            "errors": errors,
            "invariants": rows,
        }
        args.json.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    for e in errors:
        print(f"error: {e}", file=sys.stderr)
    if errors:
        return 1
    print(f"formal check ok: {n} invariants, no sorry/admit/axiom, axioms within the allowed three")
    return 0


if __name__ == "__main__":
    sys.exit(main())
