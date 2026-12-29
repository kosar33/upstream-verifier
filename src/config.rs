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

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::scenario::Transport;

fn default_max_tokens() -> u32 {
    65_536
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MathTask {
    pub id: String,
    pub problem: String,
    pub answer_sha256: String,
    #[serde(default)]
    pub heavy: bool,
    #[serde(default = "default_max_tokens")]
    pub max_output_tokens: u32,
}

#[derive(Clone)]
pub struct Config {
    pub base_url: String,
    pub api_key: String,
    pub site_url: Option<String>,
    pub provider_default: bool,
    pub model_prefixes: Vec<String>,
    pub math_shard_size: usize,
    pub heavy_cohort: Vec<String>,
    pub tasks: Vec<MathTask>,
    pub lmfp_data_dir: Option<PathBuf>,
    pub request_timeout: Duration,
    pub lmfp_timeout: Duration,
    pub lmfp_parallel: usize,
    pub lmfp_attempts: usize,
    pub transport: Transport,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let base_url = env::var("UPSTREAM_BASE_URL")
            .context("UPSTREAM_BASE_URL is required")?
            .trim_end_matches('/')
            .to_string();
        let api_key = env::var("UPSTREAM_API_KEY").context("UPSTREAM_API_KEY is required")?;
        if base_url.is_empty() || api_key.is_empty() {
            bail!("UPSTREAM_BASE_URL and UPSTREAM_API_KEY must be non-empty");
        }

        let site_url = env::var("PUBLIC_SITE_URL")
            .or_else(|_| env::var("SITE_URL"))
            .ok()
            .map(|s| s.trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());
        let provider_default = env_bool("PROVIDER_DEFAULT", true)?;
        let model_prefixes =
            normalize_model_prefixes(&env::var("MODEL_ID_PREFIX").unwrap_or_default());
        let tasks_path =
            env::var("MATH_TASKS_PATH").unwrap_or_else(|_| "tasks/reference_math.json".to_string());
        let tasks = load_tasks(Path::new(&tasks_path))?;
        let cohort_path =
            env::var("HEAVY_COHORT_PATH").unwrap_or_else(|_| "config/heavy_cohort.txt".to_string());
        let heavy_cohort = load_lines(Path::new(&cohort_path))?;
        let lmfp_data_dir = env::var("LMFPD_DATA_DIR")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let math_shard_size = env_usize("VERIFIER_MATH_SHARD", 12)?.max(1);
        let request_timeout = Duration::from_secs(env_u64("VERIFIER_REQUEST_TIMEOUT_SECS", 180)?);
        let lmfp_timeout = Duration::from_secs(env_u64("VERIFIER_LMFPD_TIMEOUT_SECS", 120)?);
        let lmfp_parallel = env_usize("VERIFIER_LMFPD_PARALLEL", 1)?.clamp(1, 3);
        let lmfp_attempts = env_usize("VERIFIER_LMFPD_ATTEMPTS", 3)?.clamp(1, 5);
        let transport = match env::var("VERIFIER_UPSTREAM_TRANSPORT")
            .unwrap_or_else(|_| "auto".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "responses" => Transport::Responses,
            "chat_completions" | "chat" => Transport::ChatCompletions,
            "auto" | "" => Transport::Responses,
            other => bail!("unsupported VERIFIER_UPSTREAM_TRANSPORT: {other}"),
        };

        Ok(Self {
            base_url,
            api_key,
            site_url,
            provider_default,
            model_prefixes,
            math_shard_size,
            heavy_cohort,
            tasks,
            lmfp_data_dir,
            request_timeout,
            lmfp_timeout,
            lmfp_parallel,
            lmfp_attempts,
            transport,
        })
    }

    pub fn task(&self, id: &str) -> Option<&MathTask> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn normal_tasks(&self) -> Vec<&MathTask> {
        self.tasks.iter().filter(|t| !t.heavy).collect()
    }

    pub fn heavy_tasks(&self) -> Vec<&MathTask> {
        self.tasks.iter().filter(|t| t.heavy).collect()
    }

    pub fn heavy_enabled_for(&self, model: &str) -> bool {
        self.heavy_cohort.iter().any(|entry| {
            entry == "*"
                || entry == model
                || entry
                    .strip_suffix('*')
                    .is_some_and(|p| model.starts_with(p))
        })
    }

    pub fn public_model_id(&self, model: &str) -> String {
        strip_model_prefixes(&self.model_prefixes, model).to_string()
    }

    pub fn upstream_model_id(&self, model: &str) -> String {
        add_model_prefixes(&self.model_prefixes, model)
    }
}

/// Stable public identifier for a provider endpoint.
///
/// The raw endpoint URL is never published. The identifier is the first 16
/// hexadecimal characters of SHA-256 over the base URL with trailing slashes
/// removed, so the same endpoint always maps to the same page.
pub fn provider_id(base_url: &str) -> String {
    let normalized = base_url.trim_end_matches('/');
    let digest = Sha256::digest(normalized.as_bytes());
    hex::encode(&digest[..8])
}

/// Provider identifiers are public path components. Only the exact lowercase
/// 16-hex form produced by [`provider_id`] is allowed to reach the filesystem.
pub fn is_valid_provider_id(value: &str) -> bool {
    value.len() == 16
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Normalize an optional upstream model-id prefix such as `vendor/`.
pub fn normalize_model_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}/")
    }
}

/// Normalize a comma-separated list of upstream model-id prefixes.
pub fn normalize_model_prefixes(raw: &str) -> Vec<String> {
    let mut prefixes: Vec<String> = raw
        .split(',')
        .map(normalize_model_prefix)
        .filter(|prefix| !prefix.is_empty())
        .collect();
    prefixes.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    prefixes.dedup();
    prefixes
}

pub fn strip_model_prefix<'a>(prefix: &str, model: &'a str) -> &'a str {
    if prefix.is_empty() {
        model
    } else {
        model.strip_prefix(prefix).unwrap_or(model)
    }
}

pub fn strip_model_prefixes<'a>(prefixes: &[String], model: &'a str) -> &'a str {
    let mut best: Option<(&str, usize)> = None;
    for prefix in prefixes {
        if let Some(stripped) = model.strip_prefix(prefix)
            && best.is_none_or(|(_, length)| prefix.len() > length)
        {
            best = Some((stripped, prefix.len()));
        }
    }
    best.map_or(model, |(stripped, _)| stripped)
}

pub fn add_model_prefix(prefix: &str, model: &str) -> String {
    if prefix.is_empty() || model.starts_with(prefix) {
        model.to_string()
    } else {
        format!("{prefix}{model}")
    }
}

pub fn add_model_prefixes(prefixes: &[String], model: &str) -> String {
    if prefixes.is_empty() || prefixes.iter().any(|prefix| model.starts_with(prefix)) {
        model.to_string()
    } else {
        format!("{}{}", prefixes[0], model)
    }
}

pub fn history_retention_months() -> Result<usize> {
    env_usize("VERIFIER_HISTORY_RETENTION_MONTHS", 24)
}

fn env_bool(name: &str, default: bool) -> Result<bool> {
    match env::var(name) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            other => bail!("invalid {name}: {other:?} (expected a boolean)"),
        },
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("cannot read {name}")),
    }
}

fn env_usize(name: &str, default: usize) -> Result<usize> {
    match env::var(name) {
        Ok(value) => value.trim().parse::<usize>().with_context(|| {
            format!("invalid {name}: {value:?} (expected a non-negative integer)")
        }),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("cannot read {name}")),
    }
}

fn env_u64(name: &str, default: u64) -> Result<u64> {
    match env::var(name) {
        Ok(value) => value.trim().parse::<u64>().with_context(|| {
            format!("invalid {name}: {value:?} (expected a non-negative integer)")
        }),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("cannot read {name}")),
    }
}

pub fn load_tasks(path: &Path) -> Result<Vec<MathTask>> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("cannot read math task file {}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&raw)
        .with_context(|| format!("invalid math task JSON in {}", path.display()))?;
    // The canonical file is an object with attribution metadata and a `tasks`
    // array. The legacy bare-array form is accepted for local task files.
    let task_value = if value.is_array() {
        value
    } else {
        value
            .get("tasks")
            .cloned()
            .with_context(|| format!("missing tasks array in {}", path.display()))?
    };
    let tasks: Vec<MathTask> = serde_json::from_value(task_value)
        .with_context(|| format!("invalid math task list in {}", path.display()))?;
    for task in &tasks {
        if task.id.trim().is_empty() {
            bail!("math task has an empty id");
        }
        if task.problem.trim().is_empty() {
            bail!("math task {} has an empty problem", task.id);
        }
        if task.answer_sha256.len() != 64
            || !task
                .answer_sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        {
            bail!(
                "math task {} needs a lowercase 64-hex answer_sha256",
                task.id
            );
        }
    }
    Ok(tasks)
}

fn load_lines(path: &Path) -> Result<Vec<String>> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("cannot read line file {}", path.display()))?;
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(ToOwned::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_id_is_stable_and_ignores_trailing_slash() {
        assert_eq!(
            provider_id("https://api.example.invalid/v1"),
            "6c33498c3f396a36"
        );
        assert_eq!(
            provider_id("https://api.example.invalid/v1/"),
            "6c33498c3f396a36"
        );
        assert_eq!(provider_id("https://api.example.invalid/v1").len(), 16);
    }

    #[test]
    fn provider_id_validation_rejects_path_components() {
        assert!(is_valid_provider_id("6c33498c3f396a36"));
        assert!(!is_valid_provider_id("../../pwn"));
        assert!(!is_valid_provider_id("/tmp/pwn"));
        assert!(!is_valid_provider_id("6C33498C3F396A36"));
        assert!(!is_valid_provider_id("6c33498c3f396a3"));
        assert!(!is_valid_provider_id("6c33498c3f396a3g"));
    }

    #[test]
    fn model_prefix_roundtrips_without_double_prefix() {
        assert_eq!(normalize_model_prefix("vendor"), "vendor/");
        assert_eq!(normalize_model_prefix("vendor/"), "vendor/");
        assert_eq!(normalize_model_prefix("  "), "");
        assert_eq!(strip_model_prefix("vendor/", "vendor/foo"), "foo");
        assert_eq!(strip_model_prefix("vendor/", "foo"), "foo");
        assert_eq!(add_model_prefix("vendor/", "foo"), "vendor/foo");
        assert_eq!(add_model_prefix("vendor/", "vendor/foo"), "vendor/foo");
        assert_eq!(
            normalize_model_prefixes("TrueFree/, TrueVip/"),
            vec!["TrueFree/".to_string(), "TrueVip/".to_string()]
        );
        let prefixes = normalize_model_prefixes("TrueFree/,TrueVip/");
        assert_eq!(strip_model_prefixes(&prefixes, "TrueFree/foo"), "foo");
        assert_eq!(strip_model_prefixes(&prefixes, "TrueVip/bar"), "bar");
        assert_eq!(strip_model_prefixes(&prefixes, "baz"), "baz");
        assert_eq!(add_model_prefixes(&prefixes, "foo"), "TrueFree/foo");
        assert_eq!(add_model_prefixes(&prefixes, "TrueVip/bar"), "TrueVip/bar");
    }

    #[test]
    fn missing_line_file_is_an_error() {
        assert!(load_lines(Path::new("/nonexistent/upstream-verifier-cohort.txt")).is_err());
    }

    #[test]
    fn canonical_math_tasks_load() {
        let tasks = load_tasks(Path::new("tasks/reference_math.json")).unwrap();
        assert!(!tasks.is_empty());
        assert!(tasks.iter().all(|task| task.answer_sha256.len() == 64));
    }
}
