#!/usr/bin/env python3
# Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
# SPDX-License-Identifier: AGPL-3.0-only
"""Validate the checked-in public schema and Artificial Analysis snapshot."""
from __future__ import annotations

import json
import pathlib
import sys

try:
    import jsonschema
except ImportError:
    print("jsonschema is required to validate the public schema", file=sys.stderr)
    raise SystemExit(2)

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMA_PATH = ROOT / "site-static/v1/schema.json"
RATINGS_PATH = ROOT / "site-static/v1/aa_ratings.json"
INDEX_PATH = ROOT / "site-static/index.html"
APP_JS_PATH = ROOT / "site-static/app.js"
APP_CSS_PATH = ROOT / "site-static/app.css"
FAVICON_PATH = ROOT / "site-static/favicon.svg"


def validate_static_site() -> list[str]:
    errors: list[str] = []
    html = INDEX_PATH.read_text(encoding="utf-8")
    if "'unsafe-inline'" in html:
        errors.append("index.html CSP still allows unsafe-inline")
    if "<style" in html or "<script>" in html:
        errors.append("index.html contains inline style or script blocks")
    if 'href="app.css"' not in html or 'src="app.js"' not in html:
        errors.append("index.html does not load external app.css and app.js")
    if 'href="favicon.svg"' not in html:
        errors.append("index.html does not link favicon.svg")
    if "style=" in html:
        errors.append("index.html contains inline style attributes")
    for path in (APP_JS_PATH, APP_CSS_PATH, FAVICON_PATH):
        if not path.is_file():
            errors.append(f"missing static asset: {path.relative_to(ROOT)}")
    if APP_JS_PATH.is_file() and "style=" in APP_JS_PATH.read_text(encoding="utf-8"):
        errors.append("app.js contains inline style attributes")
    return errors


def main() -> int:
    static_errors = validate_static_site()
    if static_errors:
        for error in static_errors:
            print(f"static site: {error}", file=sys.stderr)
        return 1
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    jsonschema.Draft202012Validator.check_schema(schema)
    ratings = json.loads(RATINGS_PATH.read_text(encoding="utf-8"))
    validator = jsonschema.Draft202012Validator(
        {"$ref": "#/$defs/aa_ratings", "$defs": schema["$defs"]}
    )
    errors = sorted(validator.iter_errors(ratings), key=lambda error: list(error.path))
    if errors:
        for error in errors:
            print(f"{RATINGS_PATH}: {error.message}", file=sys.stderr)
        return 1
    print("site schema ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
