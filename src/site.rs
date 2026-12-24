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
use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;

use crate::model::{DeepDoc, HistoryEvent, ModelsDoc, ProvidersDoc, StatusDoc};

#[derive(Default)]
pub struct SiteSnapshot {
    pub status: Option<StatusDoc>,
    pub models: Option<ModelsDoc>,
    pub deep: Option<DeepDoc>,
    pub history: BTreeMap<String, Vec<HistoryEvent>>,
}

impl SiteSnapshot {
    pub fn model_ids(&self) -> Vec<String> {
        self.models
            .as_ref()
            .map(|doc| doc.models.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn baseline_exists(&self) -> bool {
        self.models
            .as_ref()
            .is_some_and(|doc| !doc.models.is_empty())
    }
}

pub fn load_site(site_url: Option<&str>) -> SiteSnapshot {
    load_site_at(site_url)
}

pub fn load_site_for_provider(
    site_url: Option<&str>,
    provider_id: Option<&str>,
    default: bool,
) -> SiteSnapshot {
    if default || provider_id.is_none() {
        return load_site(site_url);
    }
    let Some(base) = site_url
        .map(|s| s.trim_end_matches('/'))
        .filter(|s| !s.is_empty())
    else {
        return SiteSnapshot::default();
    };
    let provider_base = format!("{base}/providers/{}", provider_id.unwrap_or_default());
    load_site_at(Some(&provider_base))
}

fn load_site_at(site_url: Option<&str>) -> SiteSnapshot {
    let Some(base) = site_url.map(|s| s.trim_end_matches('/')) else {
        return SiteSnapshot::default();
    };
    if base.is_empty() {
        return SiteSnapshot::default();
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let mut snapshot = SiteSnapshot {
        status: fetch_json(&agent, &format!("{base}/v1/status.json")),
        models: fetch_json(&agent, &format!("{base}/v1/models.json")),
        deep: fetch_json(&agent, &format!("{base}/v1/deep.json")),
        history: BTreeMap::new(),
    };
    let index: Vec<String> =
        fetch_json(&agent, &format!("{base}/v1/history/index.json")).unwrap_or_default();
    for month in index {
        if !is_month_key(&month) {
            continue;
        }
        if let Some(text) = fetch_text(&agent, &format!("{base}/v1/history/{month}.jsonl")) {
            let events: Vec<HistoryEvent> = text
                .lines()
                .filter_map(|line| serde_json::from_str::<HistoryEvent>(line).ok())
                .collect();
            snapshot.history.insert(month, events);
        }
    }
    snapshot
}

pub fn load_providers(site_url: Option<&str>) -> ProvidersDoc {
    let Some(base) = site_url
        .map(|s| s.trim_end_matches('/'))
        .filter(|s| !s.is_empty())
    else {
        return ProvidersDoc::default();
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    fetch_json(&agent, &format!("{base}/v1/providers.json")).unwrap_or_default()
}

pub fn load_providers_from_dir(out_dir: &Path) -> ProvidersDoc {
    let path = out_dir.join("v1/providers.json");
    fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Option<String> {
    agent
        .get(url)
        .set("Accept", "application/json")
        .set("User-Agent", "upstream-verifier/0.1")
        .call()
        .ok()?
        .into_string()
        .ok()
}

fn fetch_json<T: DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Option<T> {
    let text = fetch_text(agent, url)?;
    serde_json::from_str(&text).ok()
}

fn is_month_key(value: &str) -> bool {
    value.len() == 7
        && value.as_bytes()[4] == b'-'
        && value[..4].chars().all(|c| c.is_ascii_digit())
        && value[5..].chars().all(|c| c.is_ascii_digit())
}

pub fn write_site(
    out_dir: &Path,
    status: &StatusDoc,
    models: &ModelsDoc,
    deep: &DeepDoc,
    history: &BTreeMap<String, Vec<HistoryEvent>>,
) -> Result<()> {
    let v1 = out_dir.join("v1");
    fs::create_dir_all(v1.join("history"))
        .with_context(|| format!("cannot create {}", v1.display()))?;
    write_compact(&v1.join("status.json"), status)?;
    write_compact(&v1.join("models.json"), models)?;
    write_compact(&v1.join("deep.json"), deep)?;

    let mut months: Vec<String> = history.keys().cloned().collect();
    months.sort();
    write_compact(&v1.join("history/index.json"), &months)?;
    for (month, events) in history {
        let mut text = String::new();
        for event in events {
            text.push_str(&serde_json::to_string(event)?);
            text.push('\n');
        }
        fs::write(v1.join("history").join(format!("{month}.jsonl")), text)
            .with_context(|| format!("cannot write history month {month}"))?;
    }
    Ok(())
}

pub fn write_providers(out_dir: &Path, providers: &ProvidersDoc) -> Result<()> {
    let v1 = out_dir.join("v1");
    fs::create_dir_all(&v1).with_context(|| format!("cannot create {}", v1.display()))?;
    write_compact(&v1.join("providers.json"), providers)
}

fn write_compact<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}
