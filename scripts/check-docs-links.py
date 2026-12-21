#!/usr/bin/env python3
"""Offline link check for README, docs and the built site (stdlib only).

Checks relative Markdown links and, when `site/dist` exists, relative links in the
generated HTML. External URLs are listed but not fetched.

    python3 scripts/check-docs-links.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MARKDOWN = [ROOT / "README.md", ROOT / "docs" / "ARCHITECTURE.md", *sorted((ROOT / "docs" / "user").glob("*.md"))]
MD_LINK = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
HTML_LINK = re.compile(r'(?:href|src)="([^"]+)"')
SITE_BASE = "/paper-writer/"
EXTERNAL = re.compile(r"^(?:https?:|mailto:|#|data:)")


def check(link: str, base: Path, problems: list[str], external: set[str]) -> None:
    if EXTERNAL.match(link):
        if link.startswith("http"):
            external.add(link)
        return
    target = link.split("#", 1)[0].split("?", 1)[0]
    if not target:
        return
    if target.startswith(SITE_BASE):
        # Root-relative link in the built site: /paper-writer/x → site/dist/x
        resolved = (ROOT / "site" / "dist" / target[len(SITE_BASE):]).resolve()
    elif target.startswith("/"):
        # Pages serves the site under SITE_BASE; any other root-relative link is a 404 there.
        problems.append(f"{base.relative_to(ROOT)}: {link} is outside {SITE_BASE}")
        return
    else:
        resolved = (base / target).resolve()
    if resolved.is_dir():
        # A folder only works on Pages when it has an index.html.
        resolved = resolved / "index.html"
    if not resolved.exists():
        problems.append(f"{base.relative_to(ROOT)}: missing {link}")


def main() -> None:
    problems: list[str] = []
    external: set[str] = set()
    for path in MARKDOWN:
        if not path.exists():
            continue
        for link in MD_LINK.findall(path.read_text(encoding="utf-8")):
            check(link, path.parent, problems, external)

    site = ROOT / "site" / "dist"
    if site.exists():
        for path in site.rglob("*.html"):
            for link in HTML_LINK.findall(path.read_text(encoding="utf-8")):
                check(link, path.parent, problems, external)

    for line in sorted(external):
        print(f"external  {line}")
    if problems:
        print("\nBROKEN INTERNAL LINKS:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        sys.exit(1)
    print(f"\ninternal links OK ({len(external)} external URLs listed)")


if __name__ == "__main__":
    main()
