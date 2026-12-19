#!/usr/bin/env python3
"""Tests of formal/check.py: it passes on the repository and refuses each defect it exists for.

Each case copies formal/ (without .lake) into a temporary root next to links to crates/ and
fixtures/, applies one defect and runs `check.py --no-audit` on it. Run: python3 check_test.py
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        shutil.copytree(HERE, self.tmp / "formal", ignore=shutil.ignore_patterns(".lake"))
        for name in ("crates", "fixtures"):
            os.symlink(ROOT / name, self.tmp / name)
        self.toml = self.tmp / "formal" / "invariants.toml"

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_check(self):
        return subprocess.run(
            [sys.executable, str(self.tmp / "formal" / "check.py"), "--root", str(self.tmp),
             "--no-audit"],
            capture_output=True, text=True,
        )

    def edit(self, old, new):
        text = self.toml.read_text(encoding="utf-8")
        self.assertIn(old, text)
        self.toml.write_text(text.replace(old, new, 1), encoding="utf-8")

    def refused(self, fragment):
        proc = self.run_check()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn(fragment, proc.stderr)

    def test_repository_passes(self):
        proc = self.run_check()
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("15 invariants", proc.stdout)

    def test_proved_row_claiming_operationally_verified(self):
        self.edit('status = "simulated"', 'status = "operationally verified"')
        self.refused("never shows `operationally verified`")

    def test_gap_row_above_documented(self):
        self.edit('status = "documented"', 'status = "simulated"')
        self.refused("a row with a gap claims 'simulated'")

    def test_unknown_status_label(self):
        self.edit('status = "simulated"', 'status = "verified"')
        self.refused("is not one of")

    def test_missing_czech_title(self):
        self.edit('cs.title = "Žádný účinek bez povolení (běhový invariant R1)"\n', '')
        self.refused("INV-001: missing cs.title")

    def test_czech_gap_without_gap(self):
        self.edit('cs.title = "Žádný účinek bez povolení (běhový invariant R1)"\n',
                  'cs.title = "Žádný účinek bez povolení (běhový invariant R1)"\ncs.gap = "x"\n')
        self.refused("INV-001: cs.gap must exist exactly when gap does")

    def test_unknown_czech_key(self):
        self.edit('cs.title = "Žádný účinek bez povolení (běhový invariant R1)"\n',
                  'cs.title = "Žádný účinek bez povolení (běhový invariant R1)"\ncs.note = "x"\n')
        self.refused("INV-001: unknown key cs.note")

    def test_missing_theorem(self):
        self.edit("inv014_wellformed_state_preserved", "inv014_absent")
        self.refused("is not declared")

    def test_missing_rust_test(self):
        self.edit('"store_is_append_only"', '"store_is_append_onl"')
        self.refused("store_is_append_onl not found")

    def test_missing_scenario(self):
        self.edit('"cancel-during-hold"', '"cancel-during-hol"')
        self.refused("cancel-during-hol.scenario.json not found")

    def test_empty_tests_without_gap(self):
        text = self.toml.read_text(encoding="utf-8")
        start = text.index('id = "INV-009"')
        gap = text.index("gap = ", start)
        end = text.index("\n", gap)
        self.toml.write_text(text[:gap] + text[end + 1:], encoding="utf-8")
        self.refused("INV-009: no Rust test and no gap")

    def test_missing_invariant(self):
        self.edit('id = "INV-015"', 'id = "INV-016"')
        self.refused("ids")

    def test_sorry_and_axiom_in_sources(self):
        lean = self.tmp / "formal" / "GrandFinale" / "GrandFinale" / "Model.lean"
        with open(lean, "a", encoding="utf-8") as f:
            f.write("\ntheorem bad1 : False := by sorry\naxiom bad2 : False\n")
        proc = self.run_check()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("forbidden `sorry`", proc.stderr)
        self.assertIn("forbidden `axiom`", proc.stderr)

    def test_sorry_in_a_comment_is_ignored(self):
        lean = self.tmp / "formal" / "GrandFinale" / "GrandFinale" / "Model.lean"
        with open(lean, "a", encoding="utf-8") as f:
            f.write("\n-- no sorry here\n/- nor admit -/\n")
        self.assertEqual(self.run_check().returncode, 0)

    def test_json_result(self):
        out = self.tmp / "result.json"
        proc = subprocess.run(
            [sys.executable, str(self.tmp / "formal" / "check.py"), "--root", str(self.tmp),
             "--no-audit", "--json", str(out)],
            capture_output=True, text=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        result = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(result["schema"], "grand-finale.formal-check/v1")
        self.assertEqual((result["audit"], result["ok"], result["errors"]), ("skipped", True, []))
        self.assertEqual([r["id"] for r in result["invariants"]],
                         [f"INV-{n:03d}" for n in range(1, 16)])
        self.assertTrue(all(r["declared"] for r in result["invariants"]))
        self.edit('theorem = "GrandFinale.inv001', 'theorem = "GrandFinale.nothing_inv001')
        proc = subprocess.run(
            [sys.executable, str(self.tmp / "formal" / "check.py"), "--root", str(self.tmp),
             "--no-audit", "--json", str(out)],
            capture_output=True, text=True,
        )
        result = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual((proc.returncode, result["ok"]), (1, False))
        self.assertFalse(result["invariants"][0]["declared"])


if __name__ == "__main__":
    unittest.main()
