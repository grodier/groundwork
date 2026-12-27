#!/usr/bin/env python3
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("contents.py")
LIBRARY = SCRIPT.resolve().parents[3] / "learn"
COMMIT = "0123456789abcdef0123456789abcdef01234567"


class ContentsPage(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.library = Path(folder.name)

    def add_page(self, name, **changes):
        details = {
            "question": "How does it work?",
            "written": "2026-12-27",
            "kind": "engine",
            "commits": {COMMIT: ["src/lib.rs"]},
            **changes,
        }
        block = f'<script type="application/json" id="learn">{json.dumps(details)}</script>'
        (self.library / name).write_text(f"<h1>A page</h1>{block}", encoding="utf-8")

    def build(self):
        return subprocess.run(
            [sys.executable, SCRIPT, self.library], capture_output=True, text=True
        )

    def contents(self):
        result = self.build()
        self.assertEqual(result.returncode, 0, result.stderr)
        return (self.library / "index.html").read_text(encoding="utf-8")

    def test_lists_every_page(self):
        self.add_page("frame.html", question="How is a <frame> drawn?")
        self.add_page("sky.html", question="How is the sky drawn?", kind="slice")
        contents = self.contents()
        self.assertIn('<a href="frame.html">How is a &lt;frame&gt; drawn?</a>', contents)
        self.assertIn('<a href="sky.html">How is the sky drawn?</a>', contents)
        self.assertIn("Written 27 December 2026", contents)

    def test_newest_page_comes_first(self):
        self.add_page("a.html", written="2026-12-25")
        self.add_page("b.html", written="2027-01-02")
        contents = self.contents()
        self.assertLess(contents.index("b.html"), contents.index("a.html"))

    def test_building_twice_changes_nothing(self):
        self.add_page("frame.html")
        self.assertEqual(self.contents(), self.contents())

    def test_missing_details_fail_with_the_page_name(self):
        self.add_page("good.html")
        self.add_page("no-question.html", question="")
        self.add_page("no-date.html", written=None)
        self.add_page("bad-date.html", written="yesterday")
        self.add_page("bad-kind.html", kind="other")
        self.add_page("no-commit.html", commits={})
        self.add_page("short-commit.html", commits={"0123456": ["src/lib.rs"]})
        self.add_page("no-files.html", commits={COMMIT: []})
        (self.library / "no-details.html").write_text("<h1>A page</h1>", encoding="utf-8")
        result = self.build()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(
            [line.split(":")[0] for line in result.stderr.splitlines()],
            [
                "bad-date.html",
                "bad-kind.html",
                "no-commit.html",
                "no-date.html",
                "no-details.html",
                "no-files.html",
                "no-question.html",
                "short-commit.html",
            ],
        )
        self.assertFalse((self.library / "index.html").exists())

    def test_saved_contents_page_is_up_to_date(self):
        shutil.copytree(LIBRARY, self.library, dirs_exist_ok=True)
        self.assertEqual(
            (LIBRARY / "index.html").read_text(encoding="utf-8"),
            self.contents(),
            "Run python3 .claude/skills/learn/contents.py",
        )


if __name__ == "__main__":
    unittest.main()
