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

# Release checklist

1. Update `version` in `Cargo.toml` and refresh `Cargo.lock` with a normal
   `cargo check` (do not hand-edit the lockfile).
2. Move the relevant `CHANGELOG.md` entries from `Unreleased` into a dated
   version section.
3. Run the full local checks:

   ```bash
   cargo fmt --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   cargo test --release --locked
   python3 -m unittest discover -s scripts -p 'test_*.py' -v
   python3 scripts/validate_site.py
   node scripts/test_dashboard.mjs
   ```

4. Commit the release, create an annotated tag `vX.Y.Z`, and push the commit
   and tag.
5. Verify the CI run for the tagged commit and the published Pages site.
6. Never include API keys, endpoint URLs, `.env` files, or raw upstream error
   bodies in a release or its artifacts.
