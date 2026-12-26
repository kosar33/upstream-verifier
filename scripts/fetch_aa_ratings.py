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
import urllib.error
import urllib.request
from datetime import datetime, timezone
from html.parser import HTMLParser

URL = "https://artificialanalysis.ai/leaderboards/models"
MAX_RESPONSE_BYTES = 5 * 1024 * 1024
MIN_ROWS = 5
SCORE_RE = re.compile(r"^[0-9]{1,3}(?:\.[0-9]+)?$")
SLUG_RE = re.compile(r"^[A-Za-z0-9._~-]+$")
VARIANT_RE = re.compile(
    r"(?:,\s*Default Fallback)?"
    r"(?:\s+(?:Max|Xhigh|High|Medium|Low|Minimal))?$",
    re.IGNORECASE,
)


class NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise urllib.error.HTTPError(
            req.full_url, code, "redirect not allowed", headers, fp
        )


def parse_score(text: str) -> int | float:
    value = float(text)
    return int(value) if value.is_integer() else value


class LeaderboardParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.rows: list[dict[str, object]] = []
        self._row: list[str] | None = None
        self._cell: list[str] | None = None
        self._row_slug: str | None = None
        self._header: list[str] | None = None
        self._in_header = False
        self._name_index = 0
        self._score_index = 1

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "tr":
            self._row = []
            self._row_slug = None
            self._cell = None
            self._header = []
            self._in_header = False
        elif tag == "th" and self._row is not None:
            self._in_header = True
            self._cell = []
        elif tag == "td" and self._row is not None:
            self._cell = []
        elif tag == "a" and self._row is not None:
            href = dict(attrs).get("href") or ""
            if (
                self._row_slug is None
                and href.startswith("/models/")
                and "/providers" not in href
            ):
                slug = href.removeprefix("/models/").strip("/")
                if slug and "/" not in slug and "?" not in slug and "#" not in slug:
                    self._row_slug = slug

    def handle_data(self, data: str) -> None:
        if self._cell is not None:
            self._cell.append(data)

    def handle_endtag(self, tag: str) -> None:
        if tag == "th" and self._row is not None and self._cell is not None:
            text = " ".join("".join(self._cell).split())
            if self._header is not None:
                self._header.append(text)
            self._cell = None
        elif tag == "td" and self._row is not None and self._cell is not None:
            text = " ".join("".join(self._cell).split())
            self._row.append(text)
            self._cell = None
        elif tag == "tr" and self._row is not None:
            if self._in_header:
                for index, label in enumerate(self._header or []):
                    lower = label.lower()
                    if "model" in lower or "name" in lower:
                        self._name_index = index
                    if "score" in lower or "intelligence" in lower or "index" in lower:
                        self._score_index = index
                self._reset_row()
                return
            if self._cell is not None:
                self._row.append(" ".join("".join(self._cell).split()))
                self._cell = None
            score_index = self._score_index
            name_index = self._name_index
            if (
                len(self._row) > max(score_index, name_index)
                and SCORE_RE.fullmatch(self._row[score_index])
            ):
                name = self._row[name_index]
                score = parse_score(self._row[score_index])
                if name and 0 <= score <= 100:
                    base = name
                    while True:
                        stripped = VARIANT_RE.sub("", base).strip()
                        if stripped == base:
                            break
                        base = stripped
                    if base:
                        slug = self._row_slug
                        if slug is not None and not SLUG_RE.fullmatch(slug):
                            slug = None
                        self.rows.append(
                            {
                                "name": name,
                                "base_name": base,
                                "score": score,
                                "slug": slug,
                            }
                        )
            self._reset_row()

    def _reset_row(self) -> None:
        self._row = None
        self._row_slug = None
        self._cell = None
        self._header = None
        self._in_header = False


def fetch_html(url: str = URL, timeout: float = 30.0) -> str | None:
    request = urllib.request.Request(url, headers={"User-Agent": "upstream-verifier/0.1"})
    opener = urllib.request.build_opener(NoRedirectHandler())
    try:
        with opener.open(request, timeout=timeout) as response:
            raw = response.read(MAX_RESPONSE_BYTES + 1)
    except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, OSError) as error:
        print(f"Artificial Analysis request failed: {error}", file=sys.stderr)
        return None
    if len(raw) > MAX_RESPONSE_BYTES:
        print("Artificial Analysis response is too large", file=sys.stderr)
        return None
    return raw.decode("utf-8", "replace")


def main() -> int:
    html = fetch_html()
    if html is None:
        return 1
    parser = LeaderboardParser()
    parser.feed(html)
    seen: set[tuple[str, str, float]] = set()
    models: list[dict[str, object]] = []
    for row in parser.rows:
        key = (str(row["name"]), str(row["slug"]), float(row["score"]))
        if key in seen:
            continue
        seen.add(key)
        models.append(row)
    if len(models) < MIN_ROWS:
        print(
            f"only {len(models)} Artificial Analysis leaderboard rows found; "
            f"expected at least {MIN_ROWS}",
            file=sys.stderr,
        )
        return 1
    models.sort(key=lambda row: (-float(row["score"]), str(row["base_name"]).lower()))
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
