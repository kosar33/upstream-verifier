#!/usr/bin/env python3
# Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
# SPDX-License-Identifier: AGPL-3.0-only
"""Tests for the Artificial Analysis leaderboard parser."""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import pathlib
import unittest
import urllib.error
from unittest import mock

MODULE_PATH = pathlib.Path(__file__).with_name("fetch_aa_ratings.py")
SPEC = importlib.util.spec_from_file_location("fetch_aa_ratings", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
fetch_aa_ratings = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fetch_aa_ratings)


class LeaderboardParserTests(unittest.TestCase):
    def test_parses_ranked_table_and_decimal_scores(self) -> None:
        html = """
        <table>
          <tr><th>Rank</th><th>Model</th><th>Score</th></tr>
          <tr><td>1</td><td><a href="/models/gpt-5">GPT-5</a></td><td>88</td></tr>
          <tr><td>2</td><td><a href="/models/claude-4">Claude 4, Default Fallback High</a></td><td>87.5</td></tr>
        </table>
        """
        parser = fetch_aa_ratings.LeaderboardParser()
        parser.feed(html)
        self.assertEqual(len(parser.rows), 2)
        self.assertEqual(parser.rows[0]["name"], "GPT-5")
        self.assertEqual(parser.rows[0]["base_name"], "GPT-5")
        self.assertEqual(parser.rows[0]["score"], 88)
        self.assertEqual(parser.rows[0]["slug"], "gpt-5")
        self.assertEqual(parser.rows[1]["base_name"], "Claude 4")
        self.assertEqual(parser.rows[1]["score"], 87.5)

    def test_provider_link_is_not_a_model_slug(self) -> None:
        html = """
        <table>
          <tr><th>Model</th><th>Score</th></tr>
          <tr><td><a href="/models/foo/providers">Foo</a></td><td>80</td></tr>
        </table>
        """
        parser = fetch_aa_ratings.LeaderboardParser()
        parser.feed(html)
        self.assertEqual(len(parser.rows), 1)
        self.assertIsNone(parser.rows[0]["slug"])

    def test_ignores_non_numeric_score_rows(self) -> None:
        html = """
        <table>
          <tr><th>Model</th><th>Score</th></tr>
          <tr><td>No score</td><td>n/a</td></tr>
          <tr><td>Too high</td><td>101</td></tr>
        </table>
        """
        parser = fetch_aa_ratings.LeaderboardParser()
        parser.feed(html)
        self.assertEqual(parser.rows, [])


class FetchTests(unittest.TestCase):
    def test_network_error_returns_none(self) -> None:
        opener = mock.Mock()
        opener.open.side_effect = urllib.error.URLError("boom")
        stderr = io.StringIO()
        with mock.patch.object(
            fetch_aa_ratings.urllib.request, "build_opener", return_value=opener
        ), contextlib.redirect_stderr(stderr):
            self.assertIsNone(fetch_aa_ratings.fetch_html())
        self.assertIn("request failed", stderr.getvalue())

    def test_main_rejects_too_few_rows(self) -> None:
        html = """
        <table>
          <tr><th>Model</th><th>Score</th></tr>
          <tr><td>Only one</td><td>80</td></tr>
        </table>
        """
        stderr = io.StringIO()
        with mock.patch.object(
            fetch_aa_ratings, "fetch_html", return_value=html
        ), contextlib.redirect_stderr(stderr):
            self.assertEqual(fetch_aa_ratings.main(), 1)
        self.assertIn("expected at least", stderr.getvalue())

    def test_main_emits_sorted_document(self) -> None:
        rows = "".join(
            f'<tr><td><a href="/models/m{i}">Model {i}</a></td><td>{i}</td></tr>'
            for i in range(1, 7)
        )
        html = f"<table><tr><th>Model</th><th>Score</th></tr>{rows}</table>"
        stdout = io.StringIO()
        with mock.patch.object(
            fetch_aa_ratings, "fetch_html", return_value=html
        ), contextlib.redirect_stdout(stdout):
            self.assertEqual(fetch_aa_ratings.main(), 0)
        document = json.loads(stdout.getvalue())
        self.assertEqual(document["schema_version"], 1)
        self.assertEqual(len(document["models"]), 6)
        self.assertEqual(document["models"][0]["score"], 6)
        self.assertEqual(document["models"][-1]["score"], 1)


if __name__ == "__main__":
    unittest.main()
