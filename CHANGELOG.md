<!--
Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
SPDX-License-Identifier: AGPL-3.0-only

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU Affero General Public License as published by
the Free Software Foundation, version 3.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU Affero General Public License for more details.

You should have received a copy of the GNU Affero General Public License
along with this program.  If not, see <https://www.gnu.org/licenses/>.
-->

# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project follows [Semantic Versioning](https://semver.org/). The public `v1/`
JSON contract is versioned separately by `schema_version`.

## [Unreleased]

### Changed

- Dashboard shows partial LMFPD predictions with a `partial` marker and error
  kinds instead of hiding them behind `inconclusive`; models outside the deep
  test list are marked `not in list`.
- `MODEL_ID_PREFIX` accepts a comma-separated list of prefixes and restores the
  matching upstream prefix per model, so providers with multiple model groups
  keep working.
- Dashboard lists active models from `/models` first and historical `removed`
  models after them.
- LMFPD retries partial rounds up to `VERIFIER_LMFPD_ATTEMPTS` (default 3)
  instead of stopping at the first incomplete round.

## [0.1.0] - 2026-12-26

### Added

- Centralized `fast`, `deep`, `math`, and `heavy` verification lanes with
  deterministic math sharding and a long-lived fast loop.
- Multi-provider pages under `providers/<id>/` with a root provider index.
- Public `v1/` JSON documents, JSON Schema, and append-only monthly history.
- Artificial Analysis rating refresh and dashboard.
- CI checks for formatting, clippy, debug/release tests, Python/JS tests, and
  schema validation.

### Changed

- Global API failures (auth, forbidden, maintenance, global rate limit) stop a
  sweep without blaming individual models.
- Stale partials are skipped without losing the current published snapshot.
- History is pruned to the configured retention window (24 months by default).
- Dashboard assets are external (`app.css`, `app.js`) and the CSP no longer
  allows inline scripts or styles.

### Fixed

- Provider pages use root-relative links for shared assets and navigation.
- The dashboard serves a favicon, avoiding a browser 404.
- Merge and publish paths preserve the current site when a partial is stale.
- Atomic writes remove their temporary file when a rename fails.
- Reference math requires an explicit `ANSWER:` line.
- LMFPD transport preference and HTTP failure classification.
