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

# Contributing

1. Open an issue or discussion before a large change so the scope is clear.
2. Keep the public contract in `v1/` backward compatible; add fields instead
   of renaming them.
3. Run the checks listed in [RELEASE.md](RELEASE.md) before opening a pull
   request; at minimum `cargo fmt --check`, `cargo clippy --all-targets --locked
   -- -D warnings`, `cargo test --locked`, and `cargo test --release --locked`.
4. [CLA.md](CLA.md) is currently only a legal template, not an active
   agreement. Until it is reviewed and an explicit signature process is
   announced, do not submit external code or data for inclusion. Do not submit
   anything you do not have the right to contribute.
5. New reference tasks must have a clear license. Do not add non-commercial or
   third-party problem text to code that is offered under the commercial
   license; put such data under `tasks/` with its own notice and license.
6. Never commit API keys, endpoint URLs, `.env` files, or raw upstream error
   bodies.

Author and maintainer: Ilya <kosar.corp@gmail.com>.
