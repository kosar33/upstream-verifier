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


def main() -> int:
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
