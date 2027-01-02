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
    required = ["question", "written", "kind", "commits"]
    if details.get("kind") == "engine":
        required += ["group", "place", "why_here"]
    missing = [key for key in required if not details.get(key)]
    if missing:
        raise ValueError(f"no {' or '.join(missing)}")
    if details["kind"] not in ("engine", "slice"):
        raise ValueError(f'kind is "{details["kind"]}", not "engine" or "slice"')
    if details["kind"] == "engine" and not isinstance(details["place"], int):
        raise ValueError(f'place is "{details["place"]}", not a whole number')
    for commit, files in details["commits"].items():
        if not re.fullmatch("[0-9a-f]{40}", commit):
            raise ValueError(f'"{commit}" isn\'t a full commit ID')
        if not files or not isinstance(files, list):
            raise ValueError(f"no list of files for commit {commit}")
    return {**details, "file": path.name, "written": date.fromisoformat(details["written"])}


def item_html(page):
    why_here = f'{page["why_here"]}. ' if page["kind"] == "engine" else ""
    return (
        f'<li><a href="{html.escape(page["file"])}">{html.escape(page["question"])}</a>'
        f'<p>{html.escape(why_here)}Written {page["written"]:%-d %B %Y}</p></li>'
    )


def list_html(pages):
    items = "\n".join(map(item_html, pages))
    return f"<ul>\n{items}\n</ul>"


def engine_pages_html(pages):
    groups = {}
    for page in sorted(pages, key=lambda page: page["place"]):
        groups.setdefault(page["group"], []).append(page)
    return "\n".join(
        f"<h3>{html.escape(group)}</h3>\n{list_html(in_group)}"
        for group, in_group in groups.items()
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
    slices = [page for page in pages if page["kind"] == "slice"]
    contents = template.substitute(
        engine_pages=engine_pages_html(page for page in pages if page["kind"] == "engine"),
        slice_pages=list_html(sorted(slices, key=lambda page: page["written"], reverse=True)),
    )
    (library / "index.html").write_text(contents, encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
