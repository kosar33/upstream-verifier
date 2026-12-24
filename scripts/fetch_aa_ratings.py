#!/usr/bin/env python3
# Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
# SPDX-License-Identifier: AGPL-3.0-only
"""Fetch the public Artificial Analysis leaderboard as compact JSON.

The dashboard maps LMFPD-recognized model names to these rows. This script
uses only the Python standard library and the public leaderboard page; it does
not need an API key and never publishes an endpoint or credential.
"""
from __future__ import annotations

import json
import re
import sys
import urllib.request
from datetime import datetime, timezone
from html.parser import HTMLParser

URL = "https://artificialanalysis.ai/leaderboards/models"
VARIANT_RE = re.compile(
    r"(?:,\s*Default Fallback)?"
    r"(?:\s+(?:Max|Xhigh|High|Medium|Low|Minimal))?$",
    re.IGNORECASE,
)
DEFAULT_FALLBACK_RE = re.compile(r",\s*Default Fallback$", re.IGNORECASE)


class LeaderboardParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.rows: list[dict[str, object]] = []
        self._row: list[str] | None = None
        self._cell: list[str] | None = None
        self._row_slug: str | None = None

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "tr":
            self._row = []
            self._row_slug = None
        elif tag == "td" and self._row is not None:
            self._cell = []
        elif tag == "a" and self._row is not None:
            href = dict(attrs).get("href") or ""
            if (
                self._row_slug is None
                and href.startswith("/models/")
                and not href.endswith("/providers")
            ):
                self._row_slug = href.removeprefix("/models/").strip("/")

    def handle_data(self, data: str) -> None:
        if self._cell is not None:
            self._cell.append(data)

    def handle_endtag(self, tag: str) -> None:
        if tag == "td" and self._row is not None and self._cell is not None:
            text = " ".join("".join(self._cell).split())
            self._row.append(text)
            self._cell = None
        elif tag == "tr" and self._row is not None:
            if len(self._row) >= 2 and self._row[1].isdigit():
                name = self._row[0]
                score = int(self._row[1])
                base = DEFAULT_FALLBACK_RE.sub("", name)
                base = VARIANT_RE.sub("", base).strip()
                self.rows.append(
                    {
                        "name": name,
                        "base_name": base,
                        "score": score,
                        "slug": self._row_slug,
                    }
                )
            self._row = None
            self._row_slug = None


def main() -> int:
    request = urllib.request.Request(URL, headers={"User-Agent": "upstream-verifier/0.1"})
    with urllib.request.urlopen(request, timeout=30) as response:
        html = response.read().decode("utf-8", "replace")
    parser = LeaderboardParser()
    parser.feed(html)
    seen: set[tuple[str, str, int]] = set()
    models: list[dict[str, object]] = []
    for row in parser.rows:
        key = (str(row["name"]), str(row["slug"]), int(row["score"]))
        if key in seen:
            continue
        seen.add(key)
        models.append(row)
    if not models:
        print("no Artificial Analysis leaderboard rows found", file=sys.stderr)
        return 1
    models.sort(key=lambda row: (-int(row["score"]), str(row["base_name"]).lower()))
    document = {
        "schema_version": 1,
        "source": URL,
        "index": "Artificial Analysis Intelligence Index",
        "fetched_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "models": models,
    }
    json.dump(document, sys.stdout, ensure_ascii=False, separators=(",", ":"))
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
