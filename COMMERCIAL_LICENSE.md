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

# Commercial license

`upstream-verifier` is free software under the **GNU Affero General Public
License v3.0 only** (`AGPL-3.0-only`). The AGPL is a strong copyleft license:
if you distribute the program, or make a modified version available to users
over a network, the corresponding source code must be offered under the AGPL.
For many users that is exactly what they want.

If your organization cannot use the AGPL — for example because you embed the
verifier in proprietary software, run a closed managed service, white-label it,
or have an internal policy that forbids AGPL in production — the copyright
holder offers a separate **commercial license** for purchase.

## What you can buy

The commercial license is a separate written agreement between you (or your
company) and the copyright holder, Ilya <kosar.corp@gmail.com>. Of the three
possible models, the project currently presents **SaaS / White-label** as the
realistic direction. The other two are documented as future options only and
are not promises of services that are currently staffed or deployed.

| Package | Intended buyer | Typical contents |
| --- | --- | --- |
| **Managed Cloud** | future option for startups and SMBs | not currently offered; would require a real hosted service, backups, monitoring and support capacity |
| **SaaS / White-label** | the currently possible direction for SaaS companies embedding or reselling the verifier | negotiated commercial exception to AGPL obligations, white-label use under [TRADEMARKS.md](TRADEMARKS.md), and only the SLA/support that can actually be provided |
| **Enterprise / CRA** | future option for enterprises and EU digital-product makers | not currently offered; SBOM, air-gapped delivery, long-term patches and CRA assistance require a separate capability and contract |

The SaaS / White-label offer is a quote, not self-service checkout: the code
and its source remain available under AGPL-3.0-only. The open-source option
remains free. No AGPL obligation is waived until a commercial agreement is
signed and paid.

## What is not included

The commercial license does **not** relicens third-party components. They stay
under their own permissive licenses; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
and [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

The four reference math tasks in [tasks/reference_math.json](tasks/reference_math.json)
come from the MathArena dataset under **CC BY-NC-SA 4.0** and are **not**
covered by the commercial license. See [tasks/NOTICE.md](tasks/NOTICE.md).
Remove or replace them, or obtain permission from the rights holders, before
any commercial use. The name `upstream-verifier` is also not licensed by the
commercial license; trademark use is governed by [TRADEMARKS.md](TRADEMARKS.md).

## How to purchase

Send an email to **kosar.corp@gmail.com** with the subject
`Commercial license: upstream-verifier` and include:

1. your organization and jurisdiction;
2. how you will deploy it (internal, SaaS, embedded, white-label, OEM);
3. whether you need support/SLA, SBOM, CRA assistance or long-term patches;
4. your expected term and number of seats/deployments.

You will receive a quote and a draft agreement. Pricing is set per deployment
in the agreement; payment is arranged only after both sides sign. There is no
payment button or card form in this repository.

This document is a summary and an offer to negotiate, not legal advice. Have
your counsel review the final agreement before using the commercial license.
