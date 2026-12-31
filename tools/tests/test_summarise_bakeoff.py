"""Pin the interpretation of the archived scores without running any models."""
import subprocess
import sys
import unittest
from pathlib import Path


class SummaryTest(unittest.TestCase):
    def test_archived_scores(self):
        script = Path(__file__).resolve().parents[1] / "agents/summarise_bakeoff.py"
        lines = subprocess.check_output(
            [sys.executable, "-I", str(script)], cwd=script.parent, text=True
        ).splitlines()
        self.assertEqual(lines[0], "Passed all three: 19/26")
        self.assertEqual(lines[1], "Positive implementation prices: 12/19")
        self.assertTrue(lines[2].endswith(" = 81.7x"), lines[2])
