// =====================================================================================================================
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
// =====================================================================================================================

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::scenario::ErrorKind;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiStatus {
    Ok,
    Degraded,
    Unavailable,
    AuthFailed,
    RateLimited,
    Maintenance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    Ok,
    Degraded,
    Unavailable,
    #[default]
    Unknown,
    Removed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiState {
    pub status: ApiStatus,
    pub checked_at: String,
    pub http: Option<u16>,
    pub latency_ms: Option<u64>,
    pub models_count: Option<usize>,
    pub error_kind: Option<ErrorKind>,
    #[serde(default)]
    pub consecutive_failures: u32,
}

impl Default for ApiState {
    fn default() -> Self {
        Self {
            status: ApiStatus::Unavailable,
            checked_at: String::new(),
            http: None,
            latency_ms: None,
            models_count: None,
            error_kind: None,
            consecutive_failures: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ProbeRef {
    pub at: String,
    pub ok: bool,
    #[serde(default)]
    pub correct: Option<bool>,
    pub http: Option<u16>,
    pub ms: Option<u64>,
    pub kind: Option<ErrorKind>,
    pub transport: Option<String>,
    #[serde(default)]
    pub problem: Option<String>,
    #[serde(default)]
    pub expected: Option<String>,
    #[serde(default)]
    pub answer: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ImageRef {
    pub at: String,
    pub accepted: bool,
    pub http: Option<u16>,
    pub ms: Option<u64>,
    pub kind: Option<ErrorKind>,
    pub transport: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LmfpdRef {
    pub at: String,
    pub decision: Option<String>,
    pub prediction: Option<String>,
    pub probability: Option<f64>,
    pub samples: usize,
    pub scored_samples: usize,
    pub ms: u64,
    pub inconclusive: bool,
    pub kind: Option<ErrorKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MathTaskRef {
    pub at: String,
    pub task: String,
    pub correct: bool,
    pub answered: bool,
    pub ms: u64,
    pub kind: Option<ErrorKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ModelState {
    pub status: ModelStatus,
    #[serde(default)]
    pub first_seen: Option<String>,
    #[serde(default)]
    pub last_seen: Option<String>,
    #[serde(default)]
    pub removed_at: Option<String>,
    #[serde(default)]
    pub new: bool,
    #[serde(default)]
    pub consecutive_failures: u32,
    #[serde(default)]
    pub last_availability: Option<ProbeRef>,
    #[serde(default)]
    pub last_math: Option<ProbeRef>,
    #[serde(default)]
    pub last_image: Option<ImageRef>,
    #[serde(default)]
    pub last_lmfpd: Option<LmfpdRef>,
    #[serde(default)]
    pub reference_math: BTreeMap<String, MathTaskRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Summary {
    pub total: usize,
    pub active: usize,
    pub ok: usize,
    pub degraded: usize,
    pub unavailable: usize,
    pub unknown: usize,
    pub removed: usize,
    pub new: usize,
}

/// Coverage and freshness of the latest fast availability sweep.
///
/// `listed_models` and `coverage` are null when the inventory request did not
/// produce a usable catalogue. In that case the verifier deliberately keeps
/// the previous per-model availability observations instead of guessing that
/// the models are unavailable.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AvailabilityState {
    pub listed_models: Option<usize>,
    pub checked_models: usize,
    pub coverage: Option<f64>,
    pub complete: bool,
    #[serde(default)]
    pub started_at: String,
    #[serde(default)]
    pub finished_at: String,
    #[serde(default)]
    pub stop_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RunStamp {
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub tested: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RunsState {
    pub fast: RunStamp,
    pub deep: RunStamp,
    pub math: RunStamp,
    pub heavy: RunStamp,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct StatusDoc {
    pub schema_version: u32,
    pub updated_at: String,
    pub api: ApiState,
    pub summary: Summary,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub availability: AvailabilityState,
    #[serde(default)]
    pub new_models: Vec<String>,
    #[serde(default)]
    pub runs: RunsState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelsDoc {
    pub schema_version: u32,
    pub updated_at: String,
    pub models: BTreeMap<String, ModelState>,
}

impl Default for ModelsDoc {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            updated_at: String::new(),
            models: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeepRun {
    pub lane: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    pub tested_models: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeepDoc {
    pub schema_version: u32,
    pub updated_at: String,
    pub run: Option<DeepRun>,
    #[serde(default)]
    pub lmfpd: Vec<LmfpdResult>,
    #[serde(default)]
    pub images: Vec<ImageResult>,
    #[serde(default)]
    pub math: Vec<MathResult>,
}

impl Default for DeepDoc {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            updated_at: String::new(),
            run: None,
            lmfpd: Vec::new(),
            images: Vec::new(),
            math: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiProbe {
    pub at: String,
    pub ok: bool,
    pub http: Option<u16>,
    pub ms: u64,
    pub kind: Option<ErrorKind>,
    pub models_count: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelProbe {
    pub model: String,
    pub at: String,
    pub ok: bool,
    pub correct: Option<bool>,
    pub http: Option<u16>,
    pub ms: u64,
    pub kind: Option<ErrorKind>,
    pub transport: Option<String>,
    pub problem: Option<String>,
    pub expected: Option<String>,
    pub answer: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LmfpdResult {
    pub model: String,
    pub at: String,
    pub decision: Option<String>,
    pub prediction: Option<String>,
    pub probability: Option<f64>,
    pub samples: usize,
    pub scored_samples: usize,
    pub ms: u64,
    pub inconclusive: bool,
    pub error_kind: Option<ErrorKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImageResult {
    pub model: String,
    pub at: String,
    pub accepted: bool,
    pub http: Option<u16>,
    pub ms: u64,
    pub kind: Option<ErrorKind>,
    pub transport: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MathResult {
    pub model: String,
    pub at: String,
    pub task: String,
    pub correct: bool,
    pub answered: bool,
    pub ms: u64,
    pub kind: Option<ErrorKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEvent {
    pub ts: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Partial {
    pub lane: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub provider_default: bool,
    #[serde(default)]
    pub api: Option<ApiProbe>,
    #[serde(default)]
    pub inventory: Option<Vec<String>>,
    #[serde(default)]
    pub availability: AvailabilityState,
    #[serde(default)]
    pub new_models: Vec<String>,
    #[serde(default)]
    pub probes: Vec<ModelProbe>,
    #[serde(default)]
    pub lmfpd: Vec<LmfpdResult>,
    #[serde(default)]
    pub images: Vec<ImageResult>,
    #[serde(default)]
    pub math: Vec<MathResult>,
    #[serde(default)]
    pub events: Vec<HistoryEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProviderEntry {
    pub id: String,
    pub path: String,
    pub updated_at: String,
    pub api_status: ApiStatus,
    pub summary: Summary,
    pub availability: AvailabilityState,
    pub default: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProvidersDoc {
    pub schema_version: u32,
    pub updated_at: String,
    pub providers: Vec<ProviderEntry>,
}

impl Default for ProvidersDoc {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            updated_at: String::new(),
            providers: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_documents_use_current_schema_version() {
        assert_eq!(DeepDoc::default().schema_version, SCHEMA_VERSION);
        assert_eq!(ModelsDoc::default().schema_version, SCHEMA_VERSION);
        assert_eq!(ProvidersDoc::default().schema_version, SCHEMA_VERSION);
    }
}
