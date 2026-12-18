#!/usr/bin/env python3
"""Tests of formal/threats.py: it passes on the repository and refuses each defect it exists for.

Each case copies formal/ (without .lake) into a temporary root next to links to crates/ and
fixtures/, applies one defect to threats.toml (or threats.json) and runs threats.py --check on
it. Run: python3 threats_test.py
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


class ThreatsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        shutil.copytree(HERE, self.tmp / "formal", ignore=shutil.ignore_patterns(".lake", "__pycache__"))
        for name in ("crates", "fixtures"):
            os.symlink(ROOT / name, self.tmp / name)
        self.toml = self.tmp / "formal" / "threats.toml"
        self.json = self.tmp / "formal" / "threats.json"

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_threats(self, *extra):
        return subprocess.run(
            [sys.executable, str(self.tmp / "formal" / "threats.py"), "--root", str(self.tmp), *extra],
            capture_output=True, text=True,
        )

    def edit(self, old, new):
        text = self.toml.read_text(encoding="utf-8")
        self.assertIn(old, text)
        self.toml.write_text(text.replace(old, new, 1), encoding="utf-8")

    def refused(self, fragment):
        proc = self.run_threats("--check")
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn(fragment, proc.stderr)

    def test_repository_passes_and_json_is_current(self):
        proc = self.run_threats("--check")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("in 10 categories", proc.stdout)

    def test_json_is_derived_from_both_tables(self):
        data = json.loads(self.json.read_text(encoding="utf-8"))
        self.assertEqual(data["schema"], "grand-finale.threats/v1")
        ids = [t["id"] for t in data["threats"]]
        self.assertEqual(sum(len(c["threats"]) for c in data["categories"]), len(ids))
        self.assertEqual(sum(data["statuses"].values()), len(ids))
        t07 = next(t for t in data["threats"] if t["id"] == "T07")
        self.assertEqual(t07["invariants"][0]["id"], "INV-008")
        self.assertTrue(t07["invariants"][0]["gap"], "the invariant's gap is joined in")
        self.assertFalse(t07["operational"])
        self.assertTrue(next(t for t in data["threats"] if t["id"] == "T01")["operational"])

    def test_stale_json(self):
        self.edit('failure = "A forger confirms', 'failure = "Someone confirms')
        self.refused("threats.json is stale")
        proc = self.run_threats()
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("Someone confirms", self.json.read_text(encoding="utf-8"))
        self.assertEqual(self.run_threats("--check").returncode, 0)

    def test_misnumbered_id(self):
        self.edit('id = "T02"', 'id = "T22"')
        self.refused("threat ids")

    def test_unknown_key(self):
        self.edit('id = "T01"', 'id = "T01"\nseverity = "high"')
        self.refused("T01: unknown key severity")

    def test_unknown_category(self):
        self.edit('category = "forgery"', 'category = "spoofing"')
        self.refused("category 'spoofing' is not in [categories]")

    def test_category_without_threat(self):
        self.edit('category = "metadata-leakage"\nthreat', 'category = "malicious-coordinator"\nthreat')
        self.refused("category metadata-leakage has no threat")

    def test_unknown_invariant(self):
        self.edit('invariants = ["INV-005"]', 'invariants = ["INV-099"]')
        self.refused("invariant INV-099 is not in invariants.toml")

    def test_missing_rust_test(self):
        self.edit('"sign_and_verify_with_test_keys", "code_is', '"no_such_test", "code_is')
        self.refused("Rust test no_such_test is not a fn")

    def test_missing_scenario(self):
        self.edit('scenarios = ["forged-attestations"]', 'scenarios = ["no-such-scenario"]')
        self.refused("no-such-scenario.scenario.json not found")

    def test_rule_not_in_code(self):
        self.edit('rules = ["plan.unauthorized"]', 'rules = ["plan.invented"]')
        self.refused("rule plan.invented occurs in crates/ as no string")

    def test_rejection_code_is_matched_by_its_code(self):
        self.edit('"evidence.rejected.wrong_nonce"]', '"evidence.rejected.no_such_code"]')
        self.refused("rule evidence.rejected.no_such_code")

    def test_unknown_status(self):
        self.edit('status = "simulated"', 'status = "deployed"')
        self.refused("status 'deployed' is not an honest-status label")

    def test_status_above_the_ceiling(self):
        self.edit('status = "simulated"', 'status = "implemented"')
        self.refused("'implemented' is above 'simulated'")

    def test_operational_status_without_evidence(self):
        self.edit('rust_tests = ["unauthorized_or_stale_revisions_pause", "layout_does_not_change_the_digest_but_content_does"]',
                  'rust_tests = []')
        self.refused("T03: 'simulated' with no Rust test and no scenario")

    def test_gap_row_above_documented(self):
        self.edit('status = "documented"\ngap = "Nothing proves', 'status = "simulated"\ngap = "Nothing proves')
        self.refused("a row with a gap claims 'simulated'")

    def test_low_status_without_gap(self):
        self.edit('gap = "Nothing proves or runs that an authorized revision cannot re-effect a past cycle: evaluate_with replays the whole log under the new plan and effect ids hash the digest, so the ledger\'s dedupe does not span revisions."\n', '')
        self.refused("T07: 'documented' without a gap")

    def test_row_without_czech_twin(self):
        self.edit('cs.threat = "Padělaná odpověď: cizí klíč, uhodnutý kód nebo špatná nonce"\n', '')
        self.refused("T01: missing cs.threat, the Czech twin of threat")

    def test_czech_gap_without_gap(self):
        self.edit('cs.mitigation = "Přísné ověření', 'cs.gap = "nic"\ncs.mitigation = "Přísné ověření')
        self.refused("T01: cs.gap must exist exactly when gap does")

    def test_unknown_czech_key(self):
        self.edit('cs.mitigation = "Přísné ověření', 'cs.note = "x"\ncs.mitigation = "Přísné ověření')
        self.refused("T01: unknown key cs.note")

    def test_category_without_czech_label(self):
        self.edit('cs.label = "Padělání"\n', '')
        self.refused("category forgery: needs label and cs.label")

    def test_json_carries_the_czech_twins(self):
        data = json.loads(self.json.read_text(encoding="utf-8"))
        self.assertTrue(all(c["cs"]["label"] for c in data["categories"]))
        for t in data["threats"]:
            self.assertEqual(set(t["cs"]) >= {"threat", "failure", "mitigation"}, True, t["id"])
            self.assertEqual("gap" in t["cs"], bool(t["gap"]), t["id"])
            for inv in t["invariants"]:
                self.assertTrue(inv["cs"]["title"], inv["id"])
                self.assertEqual("gap" in inv["cs"], bool(inv["gap"]), inv["id"])

    def test_proposed_control_must_not_look_operational(self):
        self.edit('invariants = ["INV-006"]\nrust_tests = []', 'invariants = ["INV-006"]\nrust_tests = ["sign_and_verify_with_test_keys"]')
        self.refused("T09: a proposed control names tests, scenarios or rules")


if __name__ == "__main__":
    unittest.main()
