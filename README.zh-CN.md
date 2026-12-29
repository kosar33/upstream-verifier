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

[English](README.md) | [Русский](README.ru.md) | 中文

一个用于多个外部模型 API 的小型 Rust + x86-64 汇编验证器。它通过 GitHub Actions 定时器（带缓存二进制的长时间循环作业）运行 `fast` 通道，并通过 GitHub Actions 计划运行更深入的检查，然后通过 GitHub Pages 发布紧凑、机器可读的证据。

验证器回答五个独立问题：

1. API 是否可达，当前列出了哪些模型？
2. 模型是否会回答一个极其简单的数学提示？
3. 模型是否接受图像输入？
4. 3 个样本下，LMFPD 指纹对模型给出了什么结论？
5. 模型能否解决参考数学题（来自 MathArena 的 AIME 2026 题目）？

可用性和质量是两个不同的维度。一个模型即使答错了存活探针，仍然可以是可用的。上游维护窗口不是模型的属性。公开文档明确保留这些区别。

上游基础地址、API 密钥和原始错误响应体永远不会出现在公开数据中。

## 之前 / 之后

之前，验证由零散脚本和临时请求组成：

```mermaid
flowchart LR
    A[手工脚本] -->|使用当前密钥| B[一个端点]
    B --> C[一个模型或一道题]
    C --> D[聊天或本地文件中的报告]
    D --> E[没有历史、计划或消费者契约]
```

之后，仓库是一个持续运行的验证器，并具有稳定的公开契约；deep 覆盖所有可工作的模型，math 质量检查仍保持分片：

```mermaid
flowchart LR
    S[计划或手动触发] --> F[fast 通道]
    S --> Dp[deep 通道]
    S --> M[math 通道]
    F -->|API 健康 + 清单 + 完整可用性扫描| P[Partial JSON]
    Dp -->|LMFPD + 图像 + 新模型数学| P
    M -->|每个模型分片一道参考题| P
    P --> Merge[与当前 Pages 状态合并]
    Merge --> Pages[GitHub Pages v1 JSON + NDJSON]
    Pages --> Consumer[任意消费者：curl、jq、仪表盘]
```

多个消费者，一次上游检查：

```mermaid
flowchart TB
    subgraph Before["之前：每个用户直接检查 API"]
        U1[用户 1] --> API0[外部 API]
        U2[用户 2] --> API0
        U3[用户 N] --> API0
    end
    subgraph After["之后：一个验证器，多个读者"]
        S[计划或手动触发] --> V[单个验证器]
        V -->|为当前清单中的每个模型执行一次有界可用性探针| API1[外部 API]
        V --> M[合并到已发布状态]
        M --> P[GitHub Pages v1 JSON + NDJSON]
        R1[用户 1] --> P
        R2[用户 2] --> P
        R3[用户 N] --> P
    end
```

在旧模式下，流量按“用户数 × 检查次数”增长：每个用户发出自己的请求、触发速率限制并重复同样的工作。在新模式下，上游只会看到验证器固定的节奏（每 15 分钟完整扫描可用性，加上频率较低的质量检查；deep 覆盖所有可工作的模型，math 分片），任意数量的用户都读取 GitHub Pages 上的相同静态文件。已发布文件带有自己的时间戳，因此读者无需再次请求 API 就能看到证据的新鲜程度。

失败语义也发生了变化：

```mermaid
flowchart TB
    subgraph Before
        B1[HTTP 错误] --> B2[模型被屏蔽/不可用]
    end
    subgraph After
        A1[HTTP 错误] --> A2{发生在哪里？}
        A2 -->|健康、认证/禁止、维护、所有通道受限| A3[API 状态改变；扫描提前停止并保留先前模型结果]
        A2 -->|fast 探针：404、无通道、不支持| A4[模型不可用；跳过更深的测试]
        A2 -->|fast 探针：429、5xx、超时| A5[模型降级；连续 2 次失败后不可用]
        A2 -->|图像请求被拒绝| A6[图像检查失败，模型可用性不变]
        A2 -->|数学答案错误| A7[模型可用，记录质量结果]
    end
```

## 运行内容

| 通道 | 频率 | 工作 | 分片 |
| --- | --- | --- | --- |
| `fast` | 每 15 分钟（GitHub Actions 循环） | API 健康 + 清单 + 为当前清单中的每个模型执行一次低成本可用性探针 | 不分片：每次运行都尝试覆盖完整清单 |
| `deep` | 每 6 小时 | 对所有当前可工作的模型执行 LMFPD（3 个样本）+ 图像接受；新模型获得全部普通数学题 | 不分片：每次运行覆盖所有当前可工作的模型 |
| `math` | 每天 03:17 UTC | 一个模型分片（最多 12 个）的一道轮换普通参考题 | 完整周期覆盖每一对题目/模型 |
| `heavy` | 每周日 04:43 UTC | 配置队列和新模型的一道 heavy 参考题 | 不分片 |
| `ci` | push / pull request | fmt、clippy、Rust 测试（debug 和 release）、Python/JS 测试、schema 校验 | — |

`math` 的时间槽由墙上时钟推导，而不是本地计数器，因此延迟或重跑的作业仍会选择确定性分片。`fast` 通道不分片：每次运行都会遍历当前完整清单。`deep` 也不分片：每次运行覆盖最近一次 `fast` 可用性探针为 `ok` 的所有模型，以及仍需首次 deep 检查的新模型。新发现的模型会进入下一次 `fast` 扫描和下一次 `deep` 运行。

`deep` 会记录单个模型的临时失败并继续检查下一个模型；只有全局 auth/forbidden、maintenance 或 global rate limit 失败才会停止运行。

发布步骤需要 `PUBLIC_SITE_URL`。合并前会读取当前已发布状态，因此单个作业不会丢弃历史和累计模型数据。

## 提供商

验证器可以检查多个提供商。每个提供商都有自己的页面和位于 `providers/<id>/` 下的 `v1/` 数据；根目录 `v1/` 继续作为默认提供商，以保持向后兼容。

公开的提供商标识符是提供商基础 URL（去掉末尾斜杠）的 SHA-256 前 16 个十六进制字符。原始端点 URL 永远不会发布。根页面通过 `v1/providers.json` 链接到每个提供商页面；提供商页面显示相同的仪表板，读取自己的相对 `v1/` 数据，并链接回根目录的 `providers.json`/`schema.json` 和提供商列表。

`fast` 循环并行运行提供商 1–3；`deep` 和 `math` 使用提供商矩阵。槽位 1 使用现有的 `UPSTREAM_BASE_URL` 和 `UPSTREAM_API_KEY` 密钥，并作为默认提供商。槽位 2 使用 `PROVIDER_2_BASE_URL` 和 `PROVIDER_2_API_KEY`；槽位 3 使用 `PROVIDER_3_BASE_URL` 和 `PROVIDER_3_API_KEY`。要添加另一个提供商，请扩展 fast 循环、deep/math 矩阵和 env 映射及相应密钥；提供商名称和端点不应出现在仓库中。

每个通道只有一个发布作业。它下载本次运行所有提供商的 partial 产物，合并到一个站点目录，然后只部署一次 Pages，因此一个提供商的作业不会替换另一个提供商的文件。

仪表板使用 Artificial Analysis Intelligence Index 为可工作的模型（`status = ok`）绘制水平柱状排名图。模型按 LMFPD 识别出的名称分组，而不是按提供商模型 id 分组。没有识别名称或没有 Artificial Analysis 匹配的模型不会显示。发布时由 `scripts/fetch_aa_ratings.py` 从公开的 Artificial Analysis 排行榜刷新 `v1/aa_ratings.json`；仓库中的快照作为回退。

## 已发布契约

所有时间戳均为 UTC RFC 3339。JSON 是紧凑格式；字段可以以兼容方式增加。Schema 发布在 `v1/schema.json`。

| 路径 | 内容 |
| --- | --- |
| `v1/status.json` | API 状态、计数器、`new_models`、最近运行时间（`runs.fast.at`、`runs.deep.at`、`runs.math.at`、`runs.heavy.at`），以及最近可用性扫描的覆盖率和完整性 |
| `v1/models.json` | 每个模型的可用性、最新的 `last_availability` 存活探针、图像结果、LMFPD 结果、参考数学结果 |
| `v1/deep.json` | 最近一次 deep 批次：LMFPD、图像、新模型数学 |
| `v1/providers.json` | 提供商索引：16 位十六进制 id、页面路径、API 状态、summary、可用性、default 标志 |
| `providers/<id>/` | 提供商仪表板页面 |
| `providers/<id>/v1/...` | 某个提供商的相同 status/models/deep/history 文档 |
| `v1/aa_ratings.json` | 仪表板排名图使用的 Artificial Analysis Intelligence Index 快照 |
| `v1/history/index.json` | 已发布月份的有序列表 |
| `v1/history/YYYY-MM.jsonl` | 事件日志，每行一个 JSON 对象 |
| `v1/schema.json` | 公开文档的 JSON Schema |

`runs.deep.tested` 统计具有非全局 deep 结果的不同模型数；`runs.fast.tested` 统计具有非全局可用性探针的不同模型数；`runs.math.tested` 和 `runs.heavy.tested` 统计模型/题目结果数。

历史记录保存事件和变化，而不是每次运行的快照。事件带有由其内容推导出的确定性 16 位十六进制 id，因此重复合并不会产生重复事件。

`status.json` 中的 `availability` 对象会明确表示不完整扫描：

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

`checked_models` 统计的是获得了实际非全局探针结果的模型，而不只是尝试次数。如果清单请求失败，或者全局速率限制、认证/禁止失败、维护响应使扫描在检查完所有清单模型之前停止，那么 `complete` 为 `false`，`coverage` 显示实际检查的比例，`stop_reason` 给出原因。单个模型的超时、429 或 5xx 等失败会按模型记录，不会中断 `fast` 扫描。未检查的模型保留之前的状态和 `last_availability.at`，不会被标记为不可用。`last_math` 继续作为同一个低成本可用性探针的向后兼容别名。

最小消费者示例：

```bash
BASE='https://kosar33.github.io/upstream-verifier'
curl -fsS "$BASE/v1/status.json" | jq '.api.status, .summary'
curl -fsS "$BASE/v1/models.json" | jq '.models | to_entries[] | select(.value.status != "ok") | {model: .key, status: .value.status}'
```

状态字段用于路由，质量字段用于证据。不要用一次错误的数学答案作为可用性结论。

## 计量学

| 检查 | 请求数 | 说明 |
| --- | --- | --- |
| API 健康 + 清单 | 1 次模型列表请求 | 一次请求，不制造请求风暴 |
| 模型可用性 | `fast` 每次运行对清单中的每个模型执行 1 次逻辑生成 | 如果第一种请求格式被拒绝，传输层可以回退一次；回退会被记录。部分扫描会按部分覆盖发布，不会伪装成完整覆盖 |
| 图像接受 | 1 次请求 | 接受任何非空响应；这不是质量评分 |
| LMFPD 指纹 | 3 个样本 | `parallel=1`，非流式；少于 3 个有效样本或排名不完整时标记为 `inconclusive` |
| 参考数学题 | 每个模型/题目 1 次请求 | 答案与保存的 SHA-256 比对，而不是与公开明文比对 |

每次 `fast` 运行会尝试为当前清单中的每个模型执行一次逻辑生成（例如 37 个模型意味着每 15 分钟至少 37 次请求）。一次 deep 运行覆盖最近一次 fast 可用性探针为 `ok` 的所有模型，以及当前清单中的新模型。图像资源是提交到仓库的小型 PNG，消费者可以复现输入。

`fast` 通道将单次请求超时设为 25 秒。对于 37 个模型且每个模型最多一次传输回退，理论请求预算上限约为 31 分钟，低于作业的 350 分钟超时和 5 小时 35 分钟的循环窗口。这仍会给上游带来明显负载；如果 API 限流，已发布的覆盖率和各模型时间戳会准确显示实际检查内容。

## 失败场景

| 情况 | 验证器的行为 |
| --- | --- |
| API 401/403 | 标记 API 认证失败，提前停止扫描，保留之前的模型结果，不归咎于模型 |
| API 503 维护 | 标记 API 维护，提前停止扫描，保留之前的模型结果 |
| API 429 且“所有通道受限” | 标记 API 速率受限，提前停止扫描，保留之前的模型结果 |
| 健康检查超时 / 网络错误 | 标记 API 不可用，发布不完整扫描，保留之前的模型结果 |
| 特定模型：404 / 无通道 / 不支持 | 用 `kind` 记录；`fast` 将模型标记为不可用，`deep` 在 LMFPD 失败时跳过该模型，`math` 不重写可用性 |
| fast 探针：429 / 5xx / 超时 | 将模型标记为降级；连续两次失败标记为不可用 |
| 扫描过程中遇到全局速率限制或 API 故障 | 记录 API 状态，将可用性标记为不完整，保留之前的模型结果 |
| 连续临时失败 | `fast` 和 `deep` 会按模型记录并继续，直到尝试检查完整个清单；`math` 仍会停止当前分片以限制负载 |
| 图像请求被拒绝 | 用 `kind` 记录图像拒绝；不重写可用性 |
| LMFPD 没有完整排名或少于 3 个有效样本 | 记录 `inconclusive = true`；仪表盘仍显示带 `partial` 标记的部分预测，没有预测时显示错误类型。不在 deep 测试列表中的模型显示为 `not in list` |
| 数学答案错误 | 记录 `correct = false`；模型可用性单独计算 |
| 上游返回意外响应体 | 记录经过净化的 `bad_response` 类型；不发布原始响应体 |

公开 JSON 中不写入原始上游错误消息。合并步骤对重复事件是幂等的，跳过过期的 partial，并防止较旧的单模型观察覆盖较新的观察。

## 新增和移除模型

每次清单变化时：

1. 不在之前清单中的模型会以 `new: true` 和 `new_model` 历史事件加入。
2. `fast` 会在下一次完整清单扫描中检查其可用性。
3. `deep` 会在 deep 运行最前面为它执行 LMFPD、图像接受和全部普通参考数学题。
4. 只有得到确定的 LMFPD 结果、接受图像并至少得到一个已作答且没有错误 `kind` 的参考数学结果后，`new` 标志才会清除。
5. 从当前清单中消失的模型会变成 `removed`，并产生 `removed_model` 事件。其历史保留。

对新模型执行完整普通数学套件故意比一个 math 分片更昂贵：这样验证器才能在把模型视为稳定之前获得有意义的样本。

## 配置

仓库 Secrets：

- `UPSTREAM_BASE_URL` — 以 API 版本前缀结尾的基础 URL（例如 `https://api.example.invalid/v1`）。
- `UPSTREAM_API_KEY` — API 密钥。在仓库设置中轮换，无需修改代码。
- `PROVIDER_2_BASE_URL` — 第二个提供商的基础 URL，格式相同。
- `PROVIDER_2_API_KEY` — 第二个提供商的 API 密钥。
- `PROVIDER_3_BASE_URL` — 第三个提供商的基础 URL，格式相同。
- `PROVIDER_3_API_KEY` — 第三个提供商的 API 密钥。

仓库 Variable：

- `PUBLIC_SITE_URL` — 不带末尾斜杠的 Pages URL。

可选环境变量：

| 变量 | 默认值 | 含义 |
| --- | --- | --- |
| `VERIFIER_MATH_SHARD` | `12` | 每日 math 分片中的最大模型数 |
| `VERIFIER_REQUEST_TIMEOUT_SECS` | `180` | 单次上游请求超时 |
| `VERIFIER_LMFPD_TIMEOUT_SECS` | `120` | 单次 LMFPD 请求超时 |
| `VERIFIER_LMFPD_PARALLEL` | `1` | LMFPD 样本并行数（限制为 1..3） |
| `VERIFIER_LMFPD_ATTEMPTS` | `3` | 每个模型的 LMFPD 轮次数；不完整轮次会重试到该上限（限制为 1..5） |
| `VERIFIER_UPSTREAM_TRANSPORT` | `auto` | 优先使用 `responses` 或 `chat_completions`；`auto` 先使用 responses |
| `VERIFIER_HISTORY_RETENTION_MONTHS` | `24` | 保留最近多少个月的历史；`0` 保留全部月份 |
| `PROVIDER_DEFAULT` | `true` | 是否将根 `v1/` 文档写为默认提供商；工作流为默认提供商设置 |
| `MODEL_ID_PREFIX` | 空 | 可选的上游模型 id 前缀列表（逗号分隔）：发布时去掉，请求上游时按模型恢复；工作流按提供商设置 |
| `LMFPD_DATA_DIR` | 未设置 | 用于离线开发的本地 LMFPD 参考数据目录 |
| `MATH_TASKS_PATH` | `tasks/reference_math.json` | 参考题文件 |
| `HEAVY_COHORT_PATH` | `config/heavy_cohort.txt` | heavy 模型列表，每行一个 id 或 `prefix*` |

工作流文件中不包含上游 URL 和密钥。公开 README 故意使用占位端点。

## 参考数学题

`tasks/reference_math.json` 包含来自公开
[MathArena/aime_2026](https://huggingface.co/datasets/MathArena/aime_2026)
数据集的四道参考数学题：三道普通题和一道 heavy 题。题目文本采用
CC BY-NC-SA 4.0 许可，**不**受 AGPL-3.0-only 或商业许可覆盖；见
[tasks/NOTICE.md](tasks/NOTICE.md)。仓库只保存规范化整数答案的 SHA-256。
模型会被要求以下列格式结尾：

```text
ANSWER: <integer>
```

验证器对提取出的整数做哈希并与 `answer_sha256` 比较。缺少答案行会记录为
`answered = false`，而不会导致崩溃。

## Rust 与汇编

仓库是一个 Rust crate（edition 2024）。HTTP 客户端是阻塞且有界的；它不会制造无界请求风暴。LMFPD 使用 Rust crate `lmfpd`，3 个样本，`parallel=1`。

`asm/fnv1a64.S` 是 System V AMD64 的 FNV-1a 64 位实现。`build.rs` 使用 C 编译器汇编它并链接到二进制文件。Rust 通过 `extern "C"` 调用它以生成确定性的历史事件 id。测试覆盖已知向量、不同长度下的 Rust 参考实现以及链接符号检查。如果汇编缺失或错误，测试二进制会失败，而不是静默使用回退实现。

## 本地开发

```bash
cargo test --locked
cargo build --release --locked

export UPSTREAM_BASE_URL='https://api.example.invalid/v1'
export UPSTREAM_API_KEY='...'
# 非默认提供商页面：
# export PROVIDER_DEFAULT=false

./target/release/upstream-verifier validate-config
./target/release/upstream-verifier fast --out-dir /tmp/partial
./target/release/upstream-verifier merge --partial-dir /tmp/partial --out-dir /tmp/site

# 单个模型的诊断：
./target/release/upstream-verifier math --kind normal --model model-id --out-dir /tmp/partial
./target/release/upstream-verifier deep --model model-id --out-dir /tmp/partial
```

本地 deep 运行时，LMFPD 参考数据由 SDK 加载。离线工作可将 `LMFPD_DATA_DIR` 指向包含参考库的目录。

永远不要提交 `.env` 文件或真实凭据。构建输出、本地 partial 产物和生成的站点目录都被忽略。

## 限制与运维说明

- GitHub Actions `schedule` 是尽力而为：运行可能延迟或丢弃，计划工作流只能从默认分支运行。
- `fast` 通道在长时间运行的 GitHub Actions 循环作业中执行；二进制从 Actions 缓存恢复，`publish-fast.yml` 从 `fast-partials` 分支发布 partial 结果。`deep`、`math` 和 `heavy` 仍使用 GitHub Actions 计划。
- 新建仓库或工作流可能需要时间才能注册第一次计划运行；可使用 `workflow_dispatch` 立即触发。
- 公开仓库中的计划工作流在 60 天无活动后可能被禁用。
- 一个作业上限为 6 小时；这里每个工作流都有自己更短的超时。
- 产物保留一天。已发布的 Pages 数据是持久状态。
- Pages 部署最多可能需要 10 分钟。自定义 Pages 工作流不受基于分支构建的每小时 10 次软限制影响。
- 发布作业通过 `pages-publish` 并发组在所有通道间串行化部署。
- `deep` 在一次运行中覆盖最近一次 fast 可用性探针为 `ok` 的所有模型以及新模型；作业超时为 350 分钟，因此大型提供商可能需要数小时。
- 提供商页面由同一个静态仪表板和各自的 `providers/<id>/v1/` 数据生成；根 `v1/` 继续作为默认提供商。
- 历史会裁剪到最近 `VERIFIER_HISTORY_RETENTION_MONTHS` 个月（默认 24；`0` 保留全部）。当前月份始终保留。
- 公开数据是从外部收集的证据，不是对模型内部实现的保证。
- 每 15 分钟执行一次完整可用性扫描仍可能遇到上游速率限制。在把模型结果视为最新之前，请检查 `status.availability.complete`、`coverage`、`stop_reason` 以及每个模型的 `last_availability.at`。

## 许可证、商业使用与权利

项目代码采用 **GNU Affero General Public License v3.0 only**
（`AGPL-3.0-only`）许可。见 [LICENSE](LICENSE)。

如果 AGPL 义务不适合你的场景，目前现实的方向是购买单独的 **SaaS /
White-label commercial license**，用于专有嵌入或转售。Managed Cloud 和
Enterprise/CRA 只是未来选项，目前没有承诺已具备相应服务能力。见
[COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md)，并联系
**kosar.corp@gmail.com**。

项目名称不随代码一起许可；见 [TRADEMARKS.md](TRADEMARKS.md)。目前不接受
需要重新许可的外部贡献：[CLA.md](CLA.md) 只是等待法律审查和明确签署流程的
模板；见 [CONTRIBUTING.md](CONTRIBUTING.md)。第三方 crate
仍按其自身的宽松许可证分发；清单和文本见
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt)。

四道参考数学题是采用 CC BY-NC-SA 4.0 的第三方数据，不在 AGPL 或商业许可
覆盖范围内。它们仅用于非商业基准测试/研究，并保留署名；见
[tasks/NOTICE.md](tasks/NOTICE.md)。商业使用前请删除或替换，或取得权利人许可。

作者与版权持有人：**Ilya <kosar.corp@gmail.com>**，2026。原创源文件带有
AGPL-3.0-only 头；第三方许可证文本和 CC BY-NC-SA 题目文本不重新许可。

有意不带头部的生成文件/第三方文件列表见 [AUTHORS.md](AUTHORS.md)。

发布说明见 [CHANGELOG.md](CHANGELOG.md)，发布检查清单见 [RELEASE.md](RELEASE.md)。
