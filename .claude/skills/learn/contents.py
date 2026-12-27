#!/usr/bin/env python3
import html
import json
import re
import sys
from datetime import date
from pathlib import Path
from string import Template

HERE = Path(__file__).resolve().parent
LIBRARY = HERE.parents[2] / "learn"
DETAILS = re.compile(r'<script type="application/json" id="learn">(.*?)</script>', re.DOTALL)


def read_details(page):
    block = DETAILS.search(page.read_text(encoding="utf-8"))
    if not block:
        raise ValueError('no JSON block with the ID "learn"')
    details = json.loads(block[1])
    missing = [key for key in ("question", "written", "kind", "commits") if not details.get(key)]
    if missing:
        raise ValueError(f"no {' or '.join(missing)}")
    if details["kind"] not in ("engine", "slice"):
        raise ValueError(f'kind is "{details["kind"]}", not "engine" or "slice"')
    for commit, files in details["commits"].items():
        if not re.fullmatch("[0-9a-f]{40}", commit):
            raise ValueError(f'"{commit}" isn\'t a full commit ID')
        if not files:
            raise ValueError(f"no files for commit {commit}")
    return {**details, "file": page.name, "written": date.fromisoformat(details["written"])}


def list_pages(pages, kind):
    newest_first = sorted(
        (page for page in pages if page["kind"] == kind),
        key=lambda page: page["written"],
        reverse=True,
    )
    return "\n".join(
        f'<li><a href="{html.escape(page["file"])}">{html.escape(page["question"])}</a>'
        f'<p>Written {page["written"].day} {page["written"]:%B %Y}</p></li>'
        for page in newest_first
    ) or "<li><p>None yet.</p></li>"


def main(library):
    pages, problems = [], []
    for page in sorted(library.glob("*.html")):
        if page.name == "index.html":
            continue
        try:
            pages.append(read_details(page))
        except ValueError as error:
            problems.append(f"{page.name}: {error}")
    if problems:
        sys.exit("\n".join(problems))

    template = Template((HERE / "contents.html").read_text(encoding="utf-8"))
    contents = template.substitute(
        engine_pages=list_pages(pages, "engine"), slice_pages=list_pages(pages, "slice")
    )
    (library / "index.html").write_text(contents, encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else LIBRARY)
