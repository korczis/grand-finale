#!/usr/bin/env python3
"""Validate formal/threats.toml against the code and derive formal/threats.json from it.

threats.toml holds the facts: each threat, its category, the failure it causes, the engine's
answer, the rule ids it writes, the invariants, Rust tests and scenarios it rests on, an honest
status and a gap. This script refuses a row the code does not back and writes the graph the
architecture page draws (threat -> failure -> mitigation -> invariant -> test -> status), joined
with formal/invariants.toml. Every count, join and flag in the JSON is derived here.

Refused:
- an unknown key, a missing field, a duplicate or misnumbered id (T01, T02, ...);
- a category not in [categories], or a category with no threat;
- a category without label and cs.label, a row without cs.threat, cs.failure, cs.mitigation, or
  with cs.gap where it has no gap and the reverse (project.bilingual-parity: no English sentence
  on a Czech page, so every shown text has its Czech twin);
- an invariant not in invariants.toml, a Rust test that is no `fn` in crates/, a scenario with
  no fixtures/scenarios/<name>.scenario.json, a rule id that occurs in crates/ as no string;
- a status that is not a label of project.honest-status v2, or above `simulated`;
- a row above `documented` with no Rust test and no scenario, or with a gap;
- a row below `simulated` without a gap (what is missing must be said);
- a `proposed` row that names a Rust test, a scenario or a rule id: a control that is not built
  must not look operational.

Exit 0 when every check passes and threats.json is current (--check writes nothing), 1 otherwise.
--root points at another repository root (tests).
"""

import argparse
import json
import re
import sys
import tomllib
from pathlib import Path

sys.dont_write_bytecode = True
from check import LABELS  # noqa: E402  (one list of honest-status labels for both checks)

CEILING = "simulated"
KEYS = {"id", "category", "threat", "failure", "mitigation", "rules", "invariants", "rust_tests",
        "scenarios", "status", "gap", "cs"}
CS = ("threat", "failure", "mitigation")
TEXT = ("category", "threat", "failure", "mitigation", "status")
LISTS = ("rules", "invariants", "rust_tests", "scenarios")
REJECTED = "evidence.rejected."


def rule_written(rule: str, rust: str) -> bool:
    if f'"{rule}"' in rust:
        return True
    return rule.startswith(REJECTED) and f'"{rule.removeprefix(REJECTED)}"' in rust


def load(root: Path):
    with open(root / "formal" / "threats.toml", "rb") as f:
        doc = tomllib.load(f)
    with open(root / "formal" / "invariants.toml", "rb") as f:
        invariants = {r["id"]: r for r in tomllib.load(f).get("invariant", [])}
    rust = "\n".join(
        p.read_text(encoding="utf-8")
        for p in sorted((root / "crates").rglob("*.rs"))
        if "target" not in p.parts
    )
    return doc, invariants, rust


def validate(root: Path, doc: dict, invariants: dict, rust: str, errors: list[str]) -> None:
    categories = doc.get("categories", {})
    rows = doc.get("threat", [])
    want = [f"T{n:02d}" for n in range(1, len(rows) + 1)]
    ids = [r.get("id") for r in rows]
    if ids != want:
        errors.append(f"threat ids {ids} != {want}")
    for c, cat in categories.items():
        cs = cat.get("cs") if isinstance(cat, dict) else None
        if not isinstance(cat, dict) or not cat.get("label") or not isinstance(cs, dict) or not cs.get("label"):
            errors.append(f"category {c}: needs label and cs.label")
    for r in rows:
        rid = r.get("id", "?")
        cs = r.get("cs") if isinstance(r.get("cs"), dict) else {}
        for key in CS:
            if not isinstance(cs.get(key), str) or not cs[key]:
                errors.append(f"{rid}: missing cs.{key}, the Czech twin of {key}")
        if bool(cs.get("gap")) != bool(r.get("gap")):
            errors.append(f"{rid}: cs.gap must exist exactly when gap does")
        for key in sorted(set(cs) - set(CS) - {"gap"}):
            errors.append(f"{rid}: unknown key cs.{key}")
        for key in sorted(set(r) - KEYS):
            errors.append(f"{rid}: unknown key {key}")
        for key in TEXT:
            if not isinstance(r.get(key), str) or not r[key]:
                errors.append(f"{rid}: missing {key}")
        for key in LISTS:
            if not isinstance(r.get(key), list):
                errors.append(f"{rid}: {key} must be a list")
                r[key] = []
        if r.get("category") not in categories:
            errors.append(f"{rid}: category {r.get('category')!r} is not in [categories]")
        for inv in r["invariants"]:
            if inv not in invariants:
                errors.append(f"{rid}: invariant {inv} is not in invariants.toml")
        for t in r["rust_tests"]:
            if not re.search(rf"\bfn\s+{re.escape(t)}\b", rust):
                errors.append(f"{rid}: Rust test {t} is not a fn in crates/")
        for s in r["scenarios"]:
            if not (root / "fixtures" / "scenarios" / f"{s}.scenario.json").is_file():
                errors.append(f"{rid}: scenario fixtures/scenarios/{s}.scenario.json not found")
        for rule in r["rules"]:
            if not rule_written(rule, rust):
                errors.append(f"{rid}: rule {rule} occurs in crates/ as no string")
        status, gap = r.get("status"), r.get("gap")
        if status not in LABELS:
            errors.append(f"{rid}: status {status!r} is not an honest-status label")
            continue
        rank = LABELS.index(status)
        if rank > LABELS.index(CEILING):
            errors.append(f"{rid}: {status!r} is above {CEILING!r}; this release runs only simulated carriers")
        if rank > LABELS.index("documented"):
            if not r["rust_tests"] and not r["scenarios"]:
                errors.append(f"{rid}: {status!r} with no Rust test and no scenario")
            if gap:
                errors.append(f"{rid}: a row with a gap claims {status!r}, above `documented`")
        elif not gap:
            errors.append(f"{rid}: {status!r} without a gap saying what is missing")
        if status == "proposed" and (r["rust_tests"] or r["scenarios"] or r["rules"]):
            errors.append(f"{rid}: a proposed control names tests, scenarios or rules")
    used = {r.get("category") for r in rows}
    for c in categories:
        if c not in used:
            errors.append(f"category {c} has no threat")


def derive(doc: dict, invariants: dict) -> dict:
    rows = doc["threat"]
    threats = []
    for r in rows:
        threats.append({
            "id": r["id"],
            "category": r["category"],
            "threat": r["threat"],
            "failure": r["failure"],
            "mitigation": r["mitigation"],
            "cs": {k: r["cs"][k] for k in (*CS, "gap") if r["cs"].get(k)},
            "rules": r["rules"],
            "invariants": [
                {
                    "id": i,
                    "title": invariants[i]["title"],
                    "cs": {"title": invariants[i]["cs"]["title"], **({"gap": invariants[i]["cs"]["gap"]} if invariants[i]["cs"].get("gap") else {})},
                    "theorem": invariants[i]["theorem"],
                    "status": invariants[i]["status"],
                    "gap": invariants[i].get("gap"),
                }
                for i in r["invariants"]
            ],
            "rust_tests": r["rust_tests"],
            "scenarios": r["scenarios"],
            "status": r["status"],
            "operational": LABELS.index(r["status"]) > LABELS.index("documented"),
            "gap": r.get("gap"),
        })
    statuses = [s for s in LABELS if any(t["status"] == s for t in threats)]
    return {
        "schema": "grand-finale.threats/v1",
        "generated_by": "formal/threats.py from formal/threats.toml and formal/invariants.toml",
        "categories": [
            {
                "id": c,
                "label": cat["label"],
                "cs": {"label": cat["cs"]["label"]},
                "threats": [t["id"] for t in threats if t["category"] == c],
            }
            for c, cat in doc["categories"].items()
        ],
        "statuses": {s: sum(t["status"] == s for t in threats) for s in statuses},
        "threats": threats,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    ap.add_argument("--check", action="store_true", help="write nothing, fail on drift")
    args = ap.parse_args()
    doc, invariants, rust = load(args.root)
    errors: list[str] = []
    validate(args.root, doc, invariants, rust, errors)
    if not errors:
        out = args.root / "formal" / "threats.json"
        text = json.dumps(derive(doc, invariants), indent=2, ensure_ascii=False) + "\n"
        current = out.read_text(encoding="utf-8") if out.is_file() else None
        if current != text:
            if args.check:
                errors.append("formal/threats.json is stale: run python3 formal/threats.py")
            else:
                out.write_text(text, encoding="utf-8")
    for e in errors:
        print(f"error: {e}", file=sys.stderr)
    if errors:
        return 1
    n = len(doc["threat"])
    print(f"threats ok: {n} threats in {len(doc['categories'])} categories, threats.json current")
    return 0


if __name__ == "__main__":
    sys.exit(main())
