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

# upstream-verifier

English | [Русский](README.ru.md) | [中文](README.zh-CN.md)

A small Rust + x86-64 assembly verifier for external model APIs. It runs the `fast` lane on a GitHub Actions loop timer with a cached binary and deeper checks on GitHub Actions schedules, and publishes compact, machine-readable evidence through GitHub Pages.

The verifier answers five separate questions:

1. Is the API reachable, and which models does it currently list?
2. Does a model answer a trivially simple math prompt at all?
3. Does a model accept an image input?
4. What does the LMFPD fingerprint say about a model, with 3 samples?
5. Can a model solve reference math tasks (AIME 2026 problems from MathArena)?

Availability and quality are different axes. A model that answers the liveness prompt incorrectly is still available. An upstream maintenance window is not a property of a model. The public documents keep those distinctions explicit.

The upstream base URLs, API keys, and raw error bodies are never part of the published data.

## Before / after

Before, verification was a collection of one-off scripts and ad-hoc requests:

```mermaid
flowchart LR
    A[Manual script] -->|imports current key| B[One endpoint]
    B --> C[One model or one task]
    C --> D[Report in a chat or a local file]
    D --> E[No history, no schedule, no consumer contract]
```

After, the repository is a continuously running verifier with a stable public contract; deep covers all working models and math quality checks remain sharded:

```mermaid
flowchart LR
    S[Schedule or manual dispatch] --> F[fast lane]
    S --> Dp[deep lane]
    S --> M[math lane]
    F -->|API health + inventory + full availability sweep| P[Partial JSON]
    Dp -->|LMFPD + image + new-model math| P
    M -->|one reference task for a model shard| P
    P --> Merge[merge with current Pages state]
    Merge --> Pages[GitHub Pages v1 JSON + NDJSON]
    Pages --> Consumer[Any consumer: curl, jq, dashboard]
```

Many consumers, one upstream check:

```mermaid
flowchart TB
    subgraph Before["Before: each user checks the API directly"]
        U1[User 1] --> API0[External API]
        U2[User 2] --> API0
        U3[User N] --> API0
    end
    subgraph After["After: one verifier, many readers"]
        S[Schedule or manual dispatch] --> V[Single verifier]
        V -->|one bounded availability probe per listed model| API1[External API]
        V --> M[Merge into published state]
        M --> P[GitHub Pages v1 JSON + NDJSON]
        R1[User 1] --> P
        R2[User 2] --> P
        R3[User N] --> P
    end
```

In the old model, traffic grew as users × checks: every user opened their own
requests, hit rate limits and repeated the same work. In the new model the
upstream sees only the verifier's fixed cadence (a full availability sweep
every 15 minutes plus slower quality checks; deep covers all working models and math is sharded), while any number of
users read the same static files from GitHub Pages. The published files carry
their own timestamps, so a reader can see how fresh the evidence is without
asking the API again.

The failure semantics also change:

```mermaid
flowchart TB
    subgraph Before
        B1[HTTP error] --> B2[model blocked/unavailable]
    end
    subgraph After
        A1[HTTP error] --> A2{Where did it happen?}
        A2 -->|health, auth/forbidden, maintenance, all channels limited| A3[API state changed; sweep stops early and preserves prior model results]
        A2 -->|fast probe: 404, no channel, unsupported| A4[model unavailable; deeper tests skip]
        A2 -->|fast probe: 429, 5xx, timeout| A5[model degraded; after 2 consecutive failures unavailable]
        A2 -->|image request rejected| A6[image check failed, model availability unchanged]
        A2 -->|wrong math answer| A7[available, quality result recorded]
    end
```

## What runs

| Lane | Cadence | Work | Sharding |
| --- | --- | --- | --- |
| `fast` | every 15 minutes (GitHub Actions loop) | API health + inventory + one cheap availability probe for every currently listed model | none: every run attempts a full sweep |
| `deep` | every 6 hours | LMFPD (3 samples) + image acceptance for every currently working model; new models get the full normal math suite | none: every run covers all currently working models |
| `math` | daily at 03:17 UTC | one rotating normal reference task for one model shard (up to 12 models) | full cycle covers every task/model pair |
| `heavy` | weekly, Sunday 04:43 UTC | one heavy reference task for the configured cohort and new models | no shard |
| `ci` | push / pull request | fmt, clippy, Rust tests (debug and release), Python/JS tests, schema validation | — |

The slot for `math` is derived from wall-clock time, not from a local counter, so a delayed or re-run job still picks a deterministic shard. The `fast` lane is not sharded: every run visits the complete current inventory. `deep` is also not sharded: every run covers all models whose latest fast availability probe is `ok`, plus new models that still need their first deep pass. A newly discovered model is included in the next `fast` sweep and in the next `deep` run.

`deep` records transient per-model failures and continues with the next model; only global auth/forbidden, maintenance, or global rate-limit failures stop the run.

`PUBLIC_SITE_URL` is required by the publish step. The current published state is read before merging, so history and accumulated model data are not discarded by a single job.

## Providers

The verifier can check several providers. Each provider has its own page and its own `v1/` data under `providers/<id>/`; the root `v1/` remains the default provider for backward compatibility.

The public provider identifier is the first 16 hexadecimal characters of SHA-256 over the provider base URL with trailing slashes removed. The raw endpoint URL is never published. The root page links to every provider page through `v1/providers.json`; a provider page shows the same dashboard as the root page, reads its own relative `v1/` data, and links back to the root `providers.json`/`schema.json` and the provider list.

The `fast` loop runs providers 1–3 in parallel; `deep` and `math` use a provider matrix. Slot 1 uses the existing `UPSTREAM_BASE_URL` and `UPSTREAM_API_KEY` secrets and is the default provider. Slot 2 uses `PROVIDER_2_BASE_URL` and `PROVIDER_2_API_KEY`; slot 3 uses `PROVIDER_3_BASE_URL` and `PROVIDER_3_API_KEY`. To add another provider, extend the fast loop, the deep/math matrix, and the env mapping with the corresponding secrets; no provider name or endpoint belongs in the repository.

Each lane has one publish job. It downloads every provider partial from that run, merges them into one site directory, and deploys Pages once, so a provider job cannot replace another provider's files.

The dashboard renders a horizontal ranking chart using the Artificial Analysis Intelligence Index for working models (`status = ok`). A model is grouped by the name recognised by LMFPD, not by the provider model id. Models without a recognised name or without an Artificial Analysis match are not shown. `v1/aa_ratings.json` is refreshed from the public Artificial Analysis leaderboard on publish by `scripts/fetch_aa_ratings.py`; the committed snapshot is the fallback.

## Published contract

All timestamps are UTC RFC 3339. JSON is compact; fields may be added in a compatible way. The schema is published at `v1/schema.json`.

| Path | Content |
| --- | --- |
| `v1/status.json` | API state, counters, `new_models`, last run stamps (`runs.fast.at`, `runs.deep.at`, `runs.math.at`, `runs.heavy.at`), and the latest availability sweep's coverage and completeness |
| `v1/models.json` | per-model availability, fresh `last_availability` liveness probe, image result, LMFPD result, reference math results |
| `v1/deep.json` | latest deep-lane batch: LMFPD, image, new-model math |
| `v1/providers.json` | provider index: 16-hex id, page path, API status, summary, availability, default flag |
| `providers/<id>/` | provider dashboard page |
| `providers/<id>/v1/...` | the same status/models/deep/history documents for one provider |
| `v1/aa_ratings.json` | Artificial Analysis Intelligence Index snapshot used by the dashboard ranking chart |
| `v1/history/index.json` | sorted list of published months |
| `v1/history/YYYY-MM.jsonl` | event log, one JSON object per line |
| `v1/schema.json` | JSON Schema for the public documents |

`runs.deep.tested` counts distinct models with non-global deep results; `runs.fast.tested` counts distinct models with a non-global availability probe; `runs.math.tested` and `runs.heavy.tested` count model/task results.

History stores events and changes, not a snapshot per run. Events carry a deterministic 16-hex id derived from their content, so a repeated merge cannot duplicate them.

The `availability` object in `status.json` makes a partial sweep explicit:

```json
{
  "listed_models": 37,
  "checked_models": 37,
  "coverage": 1.0,
  "complete": true,
  "started_at": "2026-12-24T00:00:00Z",
  "finished_at": "2026-12-24T00:01:12Z",
  "stop_reason": null
}
```

`checked_models` counts models with an actual non-global probe result, not just attempts. If the inventory request fails or a global rate limit, auth/forbidden failure, or maintenance response stops the sweep before all listed models are checked, `complete` is `false`, `coverage` shows the fraction actually checked, and `stop_reason` names the cause. Individual model failures such as timeouts, 429s, or 5xx responses are recorded per model and do not interrupt the `fast` sweep. Unchecked models keep their previous status and `last_availability.at`; they are not marked unavailable. `last_math` remains as a backward-compatible alias of the same cheap availability probe.

A minimal consumer:

```bash
BASE='https://kosar33.github.io/upstream-verifier'
curl -fsS "$BASE/v1/status.json" | jq '.api.status, .summary'
curl -fsS "$BASE/v1/models.json" | jq '.models | to_entries[] | select(.value.status != "ok") | {model: .key, status: .value.status}'
```

Use the status fields for routing and the quality fields for evidence. Do not use a single failed math answer as an availability verdict.

## Metrology

| Check | Requests | Notes |
| --- | --- | --- |
| API health + inventory | 1 model-list request | one request, no storm |
| Model availability | 1 logical generation per listed model per `fast` run | the transport may fall back once when the first shape is rejected; the fallback is recorded. A partial sweep is published as partial, not as full coverage |
| Image acceptance | 1 request | accepts any non-empty response; this is not a quality score |
| LMFPD fingerprint | 3 samples | `parallel=1`, non-streaming; fewer than 3 valid samples or a partial ranking is `inconclusive` |
| Reference math task | 1 request per model/task | the answer is verified against a stored SHA-256, not against published plaintext |

A `fast` run attempts one logical generation for every model in the current inventory (for example, 37 models means at least 37 requests every 15 minutes). A deep run covers every model whose latest fast availability probe is `ok`, plus new models in the current inventory. The image asset is a small committed PNG, so consumers can reproduce the input.

The `fast` lane uses a 25-second per-request timeout. With 37 listed models and one transport fallback per model, the request budget is about 31 minutes at the theoretical maximum, within the 350-minute job timeout and the 5h35m loop window. This is still a meaningful upstream load; when the API rate-limits the sweep, the published coverage and per-model timestamps show exactly what was checked.

## Failure scenarios

| Situation | What the verifier does |
| --- | --- |
| API 401/403 | marks API auth failure, stops the sweep early, preserves previous per-model results, does not blame models |
| API 503 maintenance | marks API maintenance, stops the sweep early, preserves previous per-model results |
| API 429 with “all channels limited” | marks API rate limited, stops the sweep early, preserves previous per-model results |
| Health timeout / network error | marks API unavailable, publishes an incomplete sweep, preserves previous per-model results |
| Model-specific 404 / no channel / unsupported | recorded with its `kind`; `fast` marks the model unavailable, `deep` skips it on an LMFPD failure, `math` does not rewrite availability |
| Fast probe 429 / 5xx / timeout | marks the model degraded; two consecutive failures mark it unavailable |
| Global rate limit or API outage in the middle of a sweep | records the API state, marks availability incomplete, preserves previous model results |
| Transient failures in a row | `fast` and `deep` record them per model and continue until every listed model is attempted; `math` still stops its current shard to limit load |
| Image request rejected | records image rejection with its `kind`; availability is not rewritten |
| LMFPD has no full ranking or fewer than 3 valid samples | records `inconclusive = true`; the dashboard still shows the partial prediction with a `partial` marker, or the error kind when no prediction exists. Models outside the deep test list are shown as `not in list` |
| Math answer is wrong | records `correct = false`; model availability is separate |
| Upstream returns an unexpected body | sanitized `bad_response` kind; raw body is not published |

No raw upstream error message is written to the public JSON. The merge step is idempotent for repeated events, skips stale partials, and guards against overwriting newer per-model observations with older ones.

## New and removed models

On each inventory change:

1. A model that was not in the previous inventory is added with `new: true` and a `new_model` history event.
2. `fast` gives it an availability probe in the next full inventory sweep.
3. `deep` gives it LMFPD, image acceptance, and all normal reference math tasks, at the front of the deep run.
4. The `new` flag clears after a conclusive LMFPD result, an accepted image, and at least one answered reference math result without an error kind.
5. A model missing from the current inventory becomes `removed` with a `removed_model` event. Its history is kept.

The full normal math suite for a new model is intentionally more expensive than one math shard: it is how the verifier obtains a meaningful quality sample before treating the model as settled.

## Configuration

Repository secrets:

- `UPSTREAM_BASE_URL` — base URL ending with the API version prefix (for example `https://api.example.invalid/v1`).
- `UPSTREAM_API_KEY` — API key. Rotate it in repository settings; no code change is needed.
- `PROVIDER_2_BASE_URL` — base URL of the second provider, same format.
- `PROVIDER_2_API_KEY` — API key of the second provider.
- `PROVIDER_3_BASE_URL` — base URL of the third provider, same format.
- `PROVIDER_3_API_KEY` — API key of the third provider.

Repository variable:

- `PUBLIC_SITE_URL` — the Pages URL, without a trailing slash.

Optional environment variables:

| Variable | Default | Meaning |
| --- | --- | --- |
| `VERIFIER_MATH_SHARD` | `12` | maximum models in one daily math shard |
| `VERIFIER_REQUEST_TIMEOUT_SECS` | `180` | per-request upstream timeout |
| `VERIFIER_LMFPD_TIMEOUT_SECS` | `120` | LMFPD per-request timeout |
| `VERIFIER_LMFPD_PARALLEL` | `1` | LMFPD parallel samples (clamped to 1..3) |
| `VERIFIER_LMFPD_ATTEMPTS` | `3` | LMFPD rounds per model; partial rounds are retried up to this limit (clamped to 1..5) |
| `VERIFIER_UPSTREAM_TRANSPORT` | `auto` | prefer `responses` or `chat_completions`; `auto` uses responses first |
| `VERIFIER_HISTORY_RETENTION_MONTHS` | `24` | keep this many recent history months; `0` keeps all months |
| `PROVIDER_DEFAULT` | `true` | whether this run writes the root `v1/` documents as the default provider; the workflow sets it per provider |
| `MODEL_ID_PREFIX` | empty | optional comma-separated upstream model-id prefixes: stripped from published ids and restored per model on upstream calls; workflows set it per provider |
| `LMFPD_DATA_DIR` | unset | local LMFPD reference directory for offline development |
| `MATH_TASKS_PATH` | `tasks/reference_math.json` | reference task file |
| `HEAVY_COHORT_PATH` | `config/heavy_cohort.txt` | heavy-suite model list, one id or `prefix*` per line |

The workflow files contain no upstream URL and no key. The public README intentionally uses a placeholder endpoint.

## Reference math tasks

`tasks/reference_math.json` contains four reference math tasks from the public
[MathArena/aime_2026](https://huggingface.co/datasets/MathArena/aime_2026)
dataset: three normal tasks and one heavy task. Those problem statements are
under CC BY-NC-SA 4.0 and are **not** covered by AGPL-3.0-only or by the
commercial license; see [tasks/NOTICE.md](tasks/NOTICE.md). Only the SHA-256 of
the normalized integer answer is stored. The model is instructed to finish
with:

```text
ANSWER: <integer>
```

The verifier hashes the extracted integer and compares it to `answer_sha256`. A missing answer line is recorded as `answered = false`, not as a crash.

## Rust and assembly

The repository is a Rust crate (edition 2024). The HTTP client is blocking and bounded; it does not spawn an unbounded request storm. LMFPD uses the Rust crate `lmfpd` with 3 samples and `parallel=1`.

`asm/fnv1a64.S` is a System V AMD64 implementation of FNV-1a 64-bit. `build.rs` assembles it with the C compiler and links it into the binary. Rust calls it through `extern "C"` to derive deterministic history event ids. Tests cover known vectors, a Rust reference implementation over many lengths, and the linked-symbol check. If the assembly is absent or wrong, the test binary fails rather than silently using a fallback.

## Local development

```bash
cargo test --locked
cargo build --release --locked

export UPSTREAM_BASE_URL='https://api.example.invalid/v1'
export UPSTREAM_API_KEY='...'
# For a non-default provider page:
# export PROVIDER_DEFAULT=false

./target/release/upstream-verifier validate-config
./target/release/upstream-verifier fast --out-dir /tmp/partial
./target/release/upstream-verifier merge --partial-dir /tmp/partial --out-dir /tmp/site

# Diagnostics for one model:
./target/release/upstream-verifier math --kind normal --model model-id --out-dir /tmp/partial
./target/release/upstream-verifier deep --model model-id --out-dir /tmp/partial
```

For a local deep run, the LMFPD reference data is loaded by the SDK. For offline work, point `LMFPD_DATA_DIR` at a directory containing its reference bank.

Never commit `.env` files or real credentials. The build output, local partial artifacts, and generated site directories are ignored.

## Limits and operational notes

- GitHub Actions `schedule` is best effort: runs can be delayed or dropped, and scheduled workflows run only from the default branch.
- The `fast` lane runs in a long-lived GitHub Actions loop job; the binary is restored from the Actions cache, and `publish-fast.yml` publishes partials from the `fast-partials` branch. `deep`, `math`, and `heavy` still use GitHub Actions schedules.
- A newly created repository or workflow can take time to register its first scheduled run; use `workflow_dispatch` to trigger one immediately.
- A scheduled workflow in a public repository can be disabled after 60 days without repository activity.
- A job is capped at 6 hours; each workflow job here has its own shorter timeout.
- Artifacts are retained for one day. The published Pages data is the durable state.
- Pages deployment can take up to 10 minutes. The custom Pages workflow is not subject to the 10-builds-per-hour soft limit that applies to branch-based builds.
- The publish job serializes deploys with a `pages-publish` concurrency group across all lanes.
- `deep` covers every model whose latest fast availability probe is `ok`, plus new models, in one run; its job timeout is 350 minutes, so a large provider can take hours.
- Provider pages are generated from the same static dashboard and their own `providers/<id>/v1/` data; the root `v1/` remains the default provider.
- History is pruned to the most recent `VERIFIER_HISTORY_RETENTION_MONTHS` months (default 24; `0` keeps all). The current month is always kept.
- The public data is evidence collected from the outside; it is not a guarantee about a model's internal implementation.
- A full availability sweep every 15 minutes can still hit an upstream rate limit. Check `status.availability.complete`, `coverage`, `stop_reason`, and each model's `last_availability.at` before treating a model result as fresh.

## License, commercial use and rights

The project code is licensed under **GNU Affero General Public License v3.0 only**
(`AGPL-3.0-only`). See [LICENSE](LICENSE).

If AGPL obligations do not fit your use case, the currently realistic direction
is a separate **SaaS / White-label commercial license** for proprietary
embedding or reselling. Managed Cloud and Enterprise/CRA are future options,
not currently staffed services. See [COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md)
and contact **kosar.corp@gmail.com**.

The project name is not licensed with the code; see [TRADEMARKS.md](TRADEMARKS.md).
External contributions are currently not accepted for relicensing: [CLA.md](CLA.md)
is only a template pending legal review and an explicit signature process; see
[CONTRIBUTING.md](CONTRIBUTING.md). Third-party crates remain under their own
permissive licenses; the inventory and texts are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

The four reference math tasks are third-party data under CC BY-NC-SA 4.0, not
under the AGPL or the commercial license. They are included for non-commercial
benchmark/research use with attribution; see [tasks/NOTICE.md](tasks/NOTICE.md).
Remove or replace them, or obtain permission, before commercial use.

Author and copyright holder: **Ilya <kosar.corp@gmail.com>**, 2026. Original
source files carry an AGPL-3.0-only header; third-party license texts and the
CC BY-NC-SA task text are not relicensed.

See [AUTHORS.md](AUTHORS.md) for the list of generated/third-party files that
intentionally do not carry the header.

Release notes are in [CHANGELOG.md](CHANGELOG.md); the release checklist is in
[RELEASE.md](RELEASE.md).
