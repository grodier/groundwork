import html
import json
import re
import sys
from datetime import date
from pathlib import Path
from string import Template

DETAILS = re.compile(r'<script type="application/json" id="learn">(.*?)</script>', re.DOTALL)


def read_details(path):
    block = DETAILS.search(path.read_text(encoding="utf-8"))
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
        if not files or not isinstance(files, list):
            raise ValueError(f"no list of files for commit {commit}")
    return {**details, "file": path.name, "written": date.fromisoformat(details["written"])}


def list_items_html(pages, kind):
    newest_first = sorted(
        (page for page in pages if page["kind"] == kind),
        key=lambda page: page["written"],
        reverse=True,
    )
    return "\n".join(
        f'<li><a href="{html.escape(page["file"])}">{html.escape(page["question"])}</a>'
        f'<p>Written {page["written"]:%-d %B %Y}</p></li>'
        for page in newest_first
    )


def main(library):
    pages = []
    for path in sorted(library.glob("*.html")):
        if path.name == "index.html":
            continue
        try:
            pages.append(read_details(path))
        except (AttributeError, TypeError, ValueError) as error:
            sys.exit(f"{path.name}: {error}")

    template = Template(Path(__file__).with_name("contents.html").read_text(encoding="utf-8"))
    contents = template.substitute(
        engine_pages=list_items_html(pages, "engine"),
        slice_pages=list_items_html(pages, "slice"),
    )
    (library / "index.html").write_text(contents, encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
