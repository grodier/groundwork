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
            "group": "Drawing",
            "place": 10,
            "why_here": "start here",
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

    def assert_fails_naming(self, name):
        result = self.build()
        self.assertEqual(result.returncode, 1)
        self.assertRegex(result.stderr, f"^{name}: ")

    def test_lists_every_page_under_its_kind(self):
        self.add_page("frame.html", question="How is a <frame> drawn?")
        self.add_page("sky.html", question="How is the sky drawn?", kind="slice")
        engine, history = self.contents().split("<h2>History</h2>")
        self.assertIn('<a href="frame.html">How is a &lt;frame&gt; drawn?</a>', engine)
        self.assertIn("<h3>Drawing</h3>", engine)
        self.assertIn("start here. Written 27 December 2026", engine)
        self.assertIn('<a href="sky.html">How is the sky drawn?</a>', history)

    def assert_listed_in_order(self, *names):
        contents = self.contents()
        self.assertEqual(sorted(names, key=contents.index), list(names))

    def test_newest_slice_page_comes_first(self):
        self.add_page("a.html", kind="slice", written="2026-12-25", place=None)
        self.add_page("b.html", kind="slice", written="2027-01-02", place=None)
        self.assert_listed_in_order("b.html", "a.html")

    def test_engine_pages_are_in_reading_order(self):
        self.add_page("a.html", group="Rust", place=30, written="2027-01-02")
        self.add_page("b.html", group="Drawing", place=20)
        self.add_page("c.html", group="The whole engine", place=5)
        self.add_page("d.html", group="Drawing", place=10)
        self.assert_listed_in_order(
            "The whole engine", "c.html", "Drawing", "d.html", "b.html", "Rust", "a.html"
        )

    def test_group_stays_together_where_its_first_page_belongs(self):
        self.add_page("a.html", group="Drawing", place=10)
        self.add_page("b.html", group="Rust", place=20)
        self.add_page("c.html", group="Drawing", place=30)
        self.assert_listed_in_order("a.html", "c.html", "b.html")

    def test_missing_details_fail_with_the_page_name(self):
        self.add_page("good.html")
        for changes in (
            {"question": ""},
            {"written": None},
            {"written": "yesterday"},
            {"written": 2026},
            {"kind": "other"},
            {"group": ""},
            {"place": None},
            {"place": "first"},
            {"why_here": ""},
            {"commits": {}},
            {"commits": [COMMIT]},
            {"commits": {"0123456": ["src/lib.rs"]}},
            {"commits": {COMMIT: []}},
            {"commits": {COMMIT: "src/lib.rs"}},
        ):
            with self.subTest(changes):
                self.add_page("bad.html", **changes)
                self.assert_fails_naming("bad.html")

    def test_page_without_details_fails_with_its_name(self):
        (self.library / "bare.html").write_text("<h1>A page</h1>", encoding="utf-8")
        self.assert_fails_naming("bare.html")

    def test_saved_contents_page_is_up_to_date(self):
        shutil.copytree(LIBRARY, self.library, dirs_exist_ok=True)
        self.assertEqual(
            (LIBRARY / "index.html").read_text(encoding="utf-8"),
            self.contents(),
            "Run python3 .claude/skills/learn/contents.py learn",
        )


if __name__ == "__main__":
    unittest.main()
