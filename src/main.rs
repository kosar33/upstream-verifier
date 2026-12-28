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

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use upstream_verifier::checks::{
    current_unix_seconds, image_data_url, load_detector, now_rfc3339, run_image, run_lmfpd,
    run_reference_math, run_simple_math,
};
use upstream_verifier::config::{
    Config, history_retention_months, is_valid_provider_id, normalize_model_prefixes, provider_id,
    strip_model_prefixes,
};
use upstream_verifier::http::ApiClient;
use upstream_verifier::model::{
    ApiProbe, AvailabilityState, LmfpdResult, ModelProbe, Partial, ProviderEntry, ProvidersDoc,
    StatusDoc,
};
use upstream_verifier::scenario::{ErrorKind, Transport};
use upstream_verifier::schedule::select_shard;
use upstream_verifier::site::{
    SiteSnapshot, load_providers, load_providers_from_dir, load_site_for_provider, write_providers,
    write_site, write_text_atomic,
};
use upstream_verifier::state::{
    availability_from_partial, global_stop_reason, merge_partial, prune_history,
};

#[derive(Parser)]
#[command(name = "upstream-verifier", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum MathKind {
    Normal,
    Heavy,
}

impl MathKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Heavy => "heavy",
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// API health, inventory, and a full model-availability sweep.
    Fast {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        site_url: Option<String>,
    },
    /// LMFPD, image acceptance, and new-model math for all working models.
    Deep {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        site_url: Option<String>,
        /// Limit the run to one model (handy for diagnostics).
        #[arg(long)]
        model: Option<String>,
    },
    /// One reference math task for the daily suite, or the heavy cohort.
    Math {
        #[arg(long, value_enum)]
        kind: MathKind,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        site_url: Option<String>,
        /// Limit the run to one model (handy for diagnostics).
        #[arg(long)]
        model: Option<String>,
    },
    /// Merge one partial result into the currently published site data.
    Merge {
        #[arg(long)]
        partial_dir: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        site_url: Option<String>,
    },
    /// Check that the environment and task file are usable without printing secrets.
    ValidateConfig,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Fast { out_dir, site_url } => run_fast(&out_dir, site_url),
        Command::Deep {
            out_dir,
            site_url,
            model,
        } => run_deep(&out_dir, site_url, model),
        Command::Math {
            kind,
            out_dir,
            site_url,
            model,
        } => run_math(kind, &out_dir, site_url, model),
        Command::Merge {
            partial_dir,
            out_dir,
            site_url,
        } => run_merge(&partial_dir, &out_dir, site_url),
        Command::ValidateConfig => run_validate(),
    }
}

fn run_validate() -> Result<()> {
    let cfg = Config::from_env()?;
    println!(
        "config ok: tasks={} normal_tasks={} heavy_tasks={} heavy_cohort={} site_url_set={} model_prefix={} transport={}",
        cfg.tasks.len(),
        cfg.normal_tasks().len(),
        cfg.heavy_tasks().len(),
        cfg.heavy_cohort.len(),
        cfg.site_url.is_some(),
        cfg.model_prefixes.join(","),
        match cfg.transport {
            Transport::Responses => "responses",
            Transport::ChatCompletions => "chat_completions",
        }
    );
    Ok(())
}

fn run_fast(out_dir: &PathBuf, site_url_override: Option<String>) -> Result<()> {
    let cfg = Config::from_env()?;
    let site_url = effective_site_url(&cfg, site_url_override);
    let provider_key = provider_id(&cfg.base_url);
    let snapshot = load_site_for_provider(
        site_url.as_deref(),
        Some(&provider_key),
        cfg.provider_default,
    )?;
    let previous_ids: BTreeSet<String> = snapshot.model_ids().into_iter().collect();
    let baseline = snapshot.baseline_exists();
    let pending_new = pending_new_models(&snapshot);

    let client = ApiClient::new(
        cfg.base_url.clone(),
        cfg.api_key.clone(),
        cfg.request_timeout,
        cfg.transport,
        cfg.model_prefixes.clone(),
    );
    let started_at = now_rfc3339();
    let start = Instant::now();
    let list_result = client.get_models();

    let mut partial = Partial {
        lane: "fast".to_string(),
        started_at,
        finished_at: String::new(),
        duration_ms: 0,
        provider_id: Some(provider_key),
        provider_default: cfg.provider_default,
        api: None,
        inventory: None,
        availability: AvailabilityState::default(),
        new_models: Vec::new(),
        probes: Vec::new(),
        lmfpd: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
    };

    let list = match list_result {
        Ok(list) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: true,
                http: Some(list.http),
                ms: list.ms,
                kind: None,
                models_count: Some(list.models.len()),
            });
            partial.inventory = Some(list.models.clone());
            list
        }
        Err(error) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: false,
                http: error.http,
                ms: error.ms,
                kind: Some(error.kind),
                models_count: None,
            });
            partial.finished_at = now_rfc3339();
            partial.duration_ms = start.elapsed().as_millis() as u64;
            write_partial(out_dir, &partial)?;
            println!("fast: api failure kind={}", error.kind.as_str());
            return Ok(());
        }
    };

    let mut new_models: Vec<String> = pending_new;
    if baseline {
        for model in &list.models {
            if !previous_ids.contains(model) && !new_models.contains(model) {
                new_models.push(model.clone());
            }
        }
    }
    new_models.sort();
    partial.new_models = new_models.clone();

    partial.availability.listed_models = Some(list.models.len());
    partial.availability.started_at = partial.started_at.clone();
    let (probes, stop_reason, api_failure) =
        sweep_fast_models(&list.models, |model| run_simple_math(&client, model));
    partial.probes = probes;
    partial.availability.stop_reason = stop_reason;
    if let Some(api_failure) = api_failure {
        partial.api = Some(api_failure);
    }
    partial.finished_at = now_rfc3339();
    partial.duration_ms = start.elapsed().as_millis() as u64;
    partial.availability.finished_at = partial.finished_at.clone();
    partial.availability = availability_from_partial(&partial);
    write_partial(out_dir, &partial)?;
    println!(
        "fast: models={} checked={} coverage={:.3} complete={} stop_reason={}",
        list.models.len(),
        partial.availability.checked_models,
        partial.availability.coverage.unwrap_or(0.0),
        partial.availability.complete,
        partial
            .availability
            .stop_reason
            .as_deref()
            .unwrap_or("none")
    );
    Ok(())
}

fn sweep_fast_models<F>(
    models: &[String],
    mut probe_model: F,
) -> (Vec<ModelProbe>, Option<String>, Option<ApiProbe>)
where
    F: FnMut(&str) -> ModelProbe,
{
    let mut probes = Vec::with_capacity(models.len());
    let mut stop_reason = None;
    let mut api_failure = None;
    for model in models {
        let probe = probe_model(model);
        let kind = probe.kind.unwrap_or(ErrorKind::Unknown);
        if !probe.ok && kind.is_global() {
            let reason = global_stop_reason(kind);
            api_failure = Some(ApiProbe {
                at: probe.at.clone(),
                ok: false,
                http: probe.http,
                ms: probe.ms,
                kind: Some(kind),
                models_count: Some(models.len()),
            });
            stop_reason = Some(reason);
            probes.push(probe);
            break;
        }
        probes.push(probe);
    }
    (probes, stop_reason, api_failure)
}

fn run_deep(
    out_dir: &PathBuf,
    site_url_override: Option<String>,
    model_filter: Option<String>,
) -> Result<()> {
    let cfg = Config::from_env()?;
    let site_url = effective_site_url(&cfg, site_url_override);
    let provider_key = provider_id(&cfg.base_url);
    let snapshot = load_site_for_provider(
        site_url.as_deref(),
        Some(&provider_key),
        cfg.provider_default,
    )?;
    let previous_ids: BTreeSet<String> = snapshot.model_ids().into_iter().collect();
    let baseline = snapshot.baseline_exists();
    let pending_new = pending_new_models(&snapshot);

    let client = ApiClient::new(
        cfg.base_url.clone(),
        cfg.api_key.clone(),
        cfg.request_timeout,
        cfg.transport,
        cfg.model_prefixes.clone(),
    );
    let started_at = now_rfc3339();
    let start = Instant::now();
    let list_result = client.get_models();
    let mut partial = Partial {
        lane: "deep".to_string(),
        started_at,
        finished_at: String::new(),
        duration_ms: 0,
        provider_id: Some(provider_key),
        provider_default: cfg.provider_default,
        api: None,
        inventory: None,
        availability: AvailabilityState::default(),
        new_models: Vec::new(),
        probes: Vec::new(),
        lmfpd: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
    };
    let list = match list_result {
        Ok(list) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: true,
                http: Some(list.http),
                ms: list.ms,
                kind: None,
                models_count: Some(list.models.len()),
            });
            partial.inventory = Some(list.models.clone());
            list
        }
        Err(error) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: false,
                http: error.http,
                ms: error.ms,
                kind: Some(error.kind),
                models_count: None,
            });
            partial.finished_at = now_rfc3339();
            partial.duration_ms = start.elapsed().as_millis() as u64;
            write_partial(out_dir, &partial)?;
            println!("deep: api failure kind={}", error.kind.as_str());
            return Ok(());
        }
    };

    let mut new_models: Vec<String> = pending_new;
    if baseline {
        for model in &list.models {
            if !previous_ids.contains(model) && !new_models.contains(model) {
                new_models.push(model.clone());
            }
        }
    }
    new_models.sort();
    let new_set: BTreeSet<String> = new_models.iter().cloned().collect();
    partial.new_models = new_models.clone();

    let candidates = if let Some(model) = model_filter {
        vec![model]
    } else {
        deep_candidates(&snapshot, &list.models, &new_set)
    };

    let image = include_bytes!("../assets/image_probe.png");
    let image_url = image_data_url(image);
    let detector = load_detector(&cfg);
    let normal_tasks = cfg.normal_tasks();

    'models: for model in &candidates {
        if model_is_unavailable(&snapshot, model) {
            continue;
        }
        let lmfpd_result = match &detector {
            Ok(detector) => {
                let upstream_model = client.upstream_model_id(model);
                run_lmfpd(detector, &cfg, model, &upstream_model)
            }
            Err(kind) => LmfpdResult {
                model: model.clone(),
                at: now_rfc3339(),
                decision: None,
                prediction: None,
                probability: None,
                samples: 0,
                scored_samples: 0,
                ms: 0,
                inconclusive: true,
                error_kind: Some(*kind),
            },
        };
        let lmfpd_kind = lmfpd_result.error_kind;
        let lmfpd_global = lmfpd_kind.is_some_and(|kind| kind.is_global());
        let lmfpd_skip_model = lmfpd_kind.is_some_and(|kind| kind.is_model_specific());
        partial.lmfpd.push(lmfpd_result);
        if lmfpd_global {
            break 'models;
        }
        if lmfpd_skip_model || matches!(lmfpd_kind, Some(ErrorKind::RateLimited)) {
            continue;
        }

        let image_result = run_image(&client, model, &image_url);
        let image_kind = image_result.kind;
        let image_global = image_kind.is_some_and(|kind| kind.is_global());
        partial.images.push(image_result);
        if image_global {
            break 'models;
        }
        if matches!(image_kind, Some(ErrorKind::RateLimited)) {
            continue;
        }

        if new_set.contains(model) {
            'tasks: for task in &normal_tasks {
                let result = run_reference_math(&client, model, task);
                let kind = result.kind;
                let global = kind.is_some_and(|kind| kind.is_global());
                partial.math.push(result);
                if global {
                    break 'models;
                }
                if matches!(kind, Some(ErrorKind::RateLimited)) {
                    break 'tasks;
                }
            }
        }
    }

    partial.finished_at = now_rfc3339();
    partial.duration_ms = start.elapsed().as_millis() as u64;
    write_partial(out_dir, &partial)?;
    println!(
        "deep: inventory={} candidates={} tested_lmfpd={} tested_image={} new={}",
        list.models.len(),
        candidates.len(),
        partial.lmfpd.len(),
        partial.images.len(),
        new_models.len()
    );
    Ok(())
}

fn run_math(
    kind: MathKind,
    out_dir: &PathBuf,
    site_url_override: Option<String>,
    model_filter: Option<String>,
) -> Result<()> {
    let cfg = Config::from_env()?;
    let site_url = effective_site_url(&cfg, site_url_override);
    let provider_key = provider_id(&cfg.base_url);
    let snapshot = load_site_for_provider(
        site_url.as_deref(),
        Some(&provider_key),
        cfg.provider_default,
    )?;
    let previous_ids: BTreeSet<String> = snapshot.model_ids().into_iter().collect();
    let baseline = snapshot.baseline_exists();
    let pending_new = pending_new_models(&snapshot);

    let client = ApiClient::new(
        cfg.base_url.clone(),
        cfg.api_key.clone(),
        cfg.request_timeout,
        cfg.transport,
        cfg.model_prefixes.clone(),
    );
    let started_at = now_rfc3339();
    let start = Instant::now();
    let list_result = client.get_models();
    let mut partial = Partial {
        lane: match kind {
            MathKind::Normal => "math".to_string(),
            MathKind::Heavy => "heavy".to_string(),
        },
        started_at,
        finished_at: String::new(),
        duration_ms: 0,
        provider_id: Some(provider_key),
        provider_default: cfg.provider_default,
        api: None,
        inventory: None,
        availability: AvailabilityState::default(),
        new_models: Vec::new(),
        probes: Vec::new(),
        lmfpd: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
    };
    let list = match list_result {
        Ok(list) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: true,
                http: Some(list.http),
                ms: list.ms,
                kind: None,
                models_count: Some(list.models.len()),
            });
            partial.inventory = Some(list.models.clone());
            list
        }
        Err(error) => {
            partial.api = Some(ApiProbe {
                at: now_rfc3339(),
                ok: false,
                http: error.http,
                ms: error.ms,
                kind: Some(error.kind),
                models_count: None,
            });
            partial.finished_at = now_rfc3339();
            partial.duration_ms = start.elapsed().as_millis() as u64;
            write_partial(out_dir, &partial)?;
            println!("math: api failure kind={}", error.kind.as_str());
            return Ok(());
        }
    };

    let mut new_models: Vec<String> = pending_new;
    if baseline {
        for model in &list.models {
            if !previous_ids.contains(model) && !new_models.contains(model) {
                new_models.push(model.clone());
            }
        }
    }
    new_models.sort();
    let new_set: BTreeSet<String> = new_models.iter().cloned().collect();
    partial.new_models = new_models.clone();

    let mut tasks = Vec::new();
    let mut candidates: Vec<String> = Vec::new();
    match kind {
        MathKind::Normal => {
            let normal = cfg.normal_tasks();
            if !normal.is_empty() {
                let now_secs = current_unix_seconds();
                let available: Vec<String> = list
                    .models
                    .iter()
                    .filter(|model| !model_is_unavailable(&snapshot, model))
                    .cloned()
                    .collect();
                let target = available.len().div_ceil(cfg.math_shard_size).max(1);
                let shard = select_shard(&available, now_secs, 86_400, target, cfg.math_shard_size);
                let day = (now_secs / 86_400) as usize;
                let task_index = day
                    .checked_div(shard.count)
                    .map(|slot| slot % normal.len())
                    .unwrap_or(day % normal.len());
                tasks.push(normal[task_index].clone());
                candidates = shard.models;
            }
        }
        MathKind::Heavy => {
            tasks = cfg.heavy_tasks().into_iter().cloned().collect();
            candidates = list
                .models
                .iter()
                .filter(|model| {
                    (cfg.heavy_enabled_for(model) || new_set.contains(*model))
                        && !model_is_unavailable(&snapshot, model)
                })
                .cloned()
                .collect();
        }
    }

    let mut stop = false;
    let mut soft_failures = 0usize;
    if let Some(model) = model_filter {
        candidates = vec![model];
    }
    candidates.retain(|model| !model_is_unavailable(&snapshot, model));
    'tasks: for task in &tasks {
        for model in &candidates {
            let result = run_reference_math(&client, model, task);
            let kind = result.kind;
            let global = kind.is_some_and(|kind| kind.is_global());
            partial.math.push(result);
            if global {
                stop = true;
                break 'tasks;
            }
            if let Some(kind) = kind {
                if kind.is_transient() {
                    soft_failures += 1;
                    if soft_failures >= 3 {
                        stop = true;
                        break 'tasks;
                    }
                } else {
                    soft_failures = 0;
                }
            } else {
                soft_failures = 0;
            }
        }
    }

    partial.finished_at = now_rfc3339();
    partial.duration_ms = start.elapsed().as_millis() as u64;
    write_partial(out_dir, &partial)?;
    let lane = match kind {
        MathKind::Normal => "math",
        MathKind::Heavy => "heavy",
    };
    println!(
        "{}: kind={} tasks={} models={} results={} stopped={}",
        lane,
        kind.as_str(),
        tasks.len(),
        candidates.len(),
        partial.math.len(),
        stop
    );
    Ok(())
}

fn run_merge(partial_dir: &Path, out_dir: &Path, site_url_override: Option<String>) -> Result<()> {
    let model_prefixes = normalize_model_prefixes(&env::var("MODEL_ID_PREFIX").unwrap_or_default());
    run_merge_with_prefixes(partial_dir, out_dir, site_url_override, &model_prefixes)
}

#[cfg(test)]
fn run_merge_with_prefix(
    partial_dir: &Path,
    out_dir: &Path,
    site_url_override: Option<String>,
    model_prefix: &str,
) -> Result<()> {
    let model_prefixes = normalize_model_prefixes(model_prefix);
    run_merge_with_prefixes(partial_dir, out_dir, site_url_override, &model_prefixes)
}

fn run_merge_with_prefixes(
    partial_dir: &Path,
    out_dir: &Path,
    site_url_override: Option<String>,
    model_prefixes: &[String],
) -> Result<()> {
    let site_url = site_url_override
        .or_else(|| env::var("PUBLIC_SITE_URL").ok())
        .or_else(|| env::var("SITE_URL").ok())
        .map(|s| s.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty());
    let raw = fs::read(partial_dir.join("partial.json"))
        .with_context(|| format!("cannot read {}", partial_dir.join("partial.json").display()))?;
    let mut partial: Partial = serde_json::from_slice(&raw).context("invalid partial.json")?;
    let provider_key = partial
        .provider_id
        .clone()
        .ok_or_else(|| anyhow::anyhow!("partial.json is missing provider_id"))?;
    if !is_valid_provider_id(&provider_key) {
        anyhow::bail!("invalid provider_id in partial.json: {provider_key:?}");
    }
    normalize_partial_with_prefixes(&mut partial, model_prefixes);
    let provider_default = partial.provider_default;
    let mut snapshot =
        load_site_for_provider(site_url.as_deref(), Some(&provider_key), provider_default)?;
    normalize_site_snapshot_with_prefixes(&mut snapshot, model_prefixes);
    let mut providers = load_providers(site_url.as_deref())?;
    let local_providers = load_providers_from_dir(out_dir)?;
    let mut result = merge_partial(snapshot, &partial);
    let retention_reference = if result.status.updated_at.is_empty() {
        partial.finished_at.as_str()
    } else {
        result.status.updated_at.as_str()
    };
    prune_history(
        &mut result.history,
        history_retention_months()?,
        retention_reference,
    );
    if result.skipped_stale {
        println!(
            "merge: stale partial skipped lane={} provider={} finished_at={}",
            partial.lane, provider_key, partial.finished_at
        );
    }
    let provider_dir = out_dir.join("providers").join(&provider_key);
    write_site(
        &provider_dir,
        &result.status,
        &result.models,
        &result.deep,
        &result.history,
    )?;
    if provider_default {
        write_site(
            out_dir,
            &result.status,
            &result.models,
            &result.deep,
            &result.history,
        )?;
    }
    write_provider_page(out_dir, &provider_key)?;
    merge_provider_entries(&mut providers, local_providers);
    upsert_provider(
        &mut providers,
        &provider_key,
        provider_default,
        &result.status,
    );
    write_providers(out_dir, &providers)?;
    println!(
        "merge: lane={} provider={} default={} models={} events_published={}",
        partial.lane,
        provider_key,
        provider_default,
        result.models.models.len(),
        result.history.values().map(Vec::len).sum::<usize>()
    );
    Ok(())
}

#[cfg(test)]
fn normalize_site_snapshot(snapshot: &mut SiteSnapshot, prefix: &str) {
    let prefixes = normalize_model_prefixes(prefix);
    normalize_site_snapshot_with_prefixes(snapshot, &prefixes);
}

fn normalize_site_snapshot_with_prefixes(snapshot: &mut SiteSnapshot, prefixes: &[String]) {
    if prefixes.is_empty() {
        return;
    }
    if let Some(models) = snapshot.models.as_mut() {
        let mut normalized = BTreeMap::new();
        for (key, state) in std::mem::take(&mut models.models) {
            let public = strip_model_prefixes(prefixes, &key).to_string();
            if public == key || !normalized.contains_key(&public) {
                normalized.insert(public, state);
            }
        }
        models.models = normalized;
    }
    if let Some(deep) = snapshot.deep.as_mut() {
        for item in &mut deep.lmfpd {
            item.model = strip_model_prefixes(prefixes, &item.model).to_string();
        }
        for item in &mut deep.images {
            item.model = strip_model_prefixes(prefixes, &item.model).to_string();
        }
        for item in &mut deep.math {
            item.model = strip_model_prefixes(prefixes, &item.model).to_string();
        }
    }
    for events in snapshot.history.values_mut() {
        for event in events {
            if let Some(model) = event.model.as_mut() {
                *model = strip_model_prefixes(prefixes, model).to_string();
            }
        }
    }
}

fn normalize_partial_with_prefixes(partial: &mut Partial, prefixes: &[String]) {
    if prefixes.is_empty() {
        return;
    }
    if let Some(inventory) = partial.inventory.as_mut() {
        for model in inventory {
            *model = strip_model_prefixes(prefixes, model).to_string();
        }
    }
    for model in &mut partial.new_models {
        *model = strip_model_prefixes(prefixes, model).to_string();
    }
    for probe in &mut partial.probes {
        probe.model = strip_model_prefixes(prefixes, &probe.model).to_string();
    }
    for item in &mut partial.lmfpd {
        item.model = strip_model_prefixes(prefixes, &item.model).to_string();
    }
    for item in &mut partial.images {
        item.model = strip_model_prefixes(prefixes, &item.model).to_string();
    }
    for item in &mut partial.math {
        item.model = strip_model_prefixes(prefixes, &item.model).to_string();
    }
}

fn merge_provider_entries(providers: &mut ProvidersDoc, extra: ProvidersDoc) {
    let extra_updated_at = extra.updated_at;
    for entry in extra.providers {
        if let Some(existing) = providers
            .providers
            .iter_mut()
            .find(|provider| provider.id == entry.id)
        {
            *existing = entry;
        } else {
            providers.providers.push(entry);
        }
    }
    providers.providers.sort_by(|a, b| a.id.cmp(&b.id));
    if extra_updated_at > providers.updated_at {
        providers.updated_at = extra_updated_at;
    }
}

fn upsert_provider(
    providers: &mut ProvidersDoc,
    provider_key: &str,
    default: bool,
    status: &StatusDoc,
) {
    let entry = ProviderEntry {
        id: provider_key.to_string(),
        path: format!("providers/{provider_key}/"),
        updated_at: status.updated_at.clone(),
        api_status: status.api.status,
        summary: status.summary.clone(),
        availability: status.availability.clone(),
        default,
    };
    if let Some(existing) = providers
        .providers
        .iter_mut()
        .find(|provider| provider.id == provider_key)
    {
        if status.updated_at.as_str() >= existing.updated_at.as_str() {
            *existing = entry;
        }
    } else {
        providers.providers.push(entry);
    }
    providers.providers.sort_by(|a, b| a.id.cmp(&b.id));
    providers.schema_version = upstream_verifier::model::SCHEMA_VERSION;
    if status.updated_at.as_str() > providers.updated_at.as_str() {
        providers.updated_at = status.updated_at.clone();
    }
}

fn write_provider_page(out_dir: &Path, provider_key: &str) -> Result<()> {
    if !is_valid_provider_id(provider_key) {
        anyhow::bail!("invalid provider_id for provider page: {provider_key:?}");
    }
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("site-static/index.html");
    let template = fs::read_to_string(&source)
        .with_context(|| format!("cannot read provider page template {}", source.display()))?;
    let html = template
        .replace(
            "<title>upstream-verifier</title>",
            &format!("<title>upstream-verifier · provider {provider_key}</title>"),
        )
        .replace(
            "href=\"v1/providers.json\"",
            "href=\"../../v1/providers.json\"",
        )
        .replace("href=\"v1/schema.json\"", "href=\"../../v1/schema.json\"")
        .replace("href=\"app.css\"", "href=\"../../app.css\"")
        .replace("href=\"favicon.svg\"", "href=\"../../favicon.svg\"")
        .replace("src=\"app.js\"", "src=\"../../app.js\"")
        .replace(
            "<h1>upstream-verifier</h1>",
            &format!(
                "<h1>upstream-verifier · provider <code>{provider_key}</code></h1>\n  <p class=\"small\"><a href=\"../../\">← All providers</a></p>"
            ),
        );
    let target_dir = out_dir.join("providers").join(provider_key);
    fs::create_dir_all(&target_dir)
        .with_context(|| format!("cannot create {}", target_dir.display()))?;
    write_text_atomic(&target_dir.join("index.html"), &html)
        .with_context(|| format!("cannot write provider page for {provider_key}"))?;
    Ok(())
}

fn effective_site_url(cfg: &Config, override_url: Option<String>) -> Option<String> {
    override_url
        .map(|s| s.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| cfg.site_url.clone())
}

fn pending_new_models(snapshot: &upstream_verifier::site::SiteSnapshot) -> Vec<String> {
    snapshot
        .models
        .as_ref()
        .map(|doc| {
            doc.models
                .iter()
                .filter(|(_, state)| state.new)
                .map(|(id, _)| id.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn model_is_unavailable(snapshot: &upstream_verifier::site::SiteSnapshot, model: &str) -> bool {
    snapshot
        .models
        .as_ref()
        .and_then(|doc| doc.models.get(model))
        .is_some_and(|state| {
            matches!(
                state.status,
                upstream_verifier::model::ModelStatus::Unavailable
                    | upstream_verifier::model::ModelStatus::Removed
            )
        })
}

/// Deep checks every model that the latest fast sweep saw answering, plus new
/// models that still need their first deep pass. If no availability snapshot
/// exists yet, it falls back to the whole current inventory.
fn deep_candidates(
    snapshot: &upstream_verifier::site::SiteSnapshot,
    inventory: &[String],
    new_set: &BTreeSet<String>,
) -> Vec<String> {
    let has_availability = snapshot.models.as_ref().is_some_and(|doc| {
        doc.models
            .values()
            .any(|state| state.last_availability.is_some())
    });
    let mut candidates = Vec::new();
    for model in inventory {
        if new_set.contains(model) && !model_is_unavailable(snapshot, model) {
            candidates.push(model.clone());
        }
    }
    for model in inventory {
        if new_set.contains(model) || model_is_unavailable(snapshot, model) {
            continue;
        }
        let working = snapshot
            .models
            .as_ref()
            .and_then(|doc| doc.models.get(model))
            .and_then(|state| state.last_availability.as_ref())
            .is_some_and(|probe| probe.ok);
        if !has_availability || working {
            candidates.push(model.clone());
        }
    }
    candidates
}

fn write_partial(out_dir: &PathBuf, partial: &Partial) -> Result<()> {
    fs::create_dir_all(out_dir).with_context(|| format!("cannot create {}", out_dir.display()))?;
    let bytes = serde_json::to_vec(partial)?;
    fs::write(out_dir.join("partial.json"), bytes)
        .with_context(|| format!("cannot write {}/partial.json", out_dir.display()))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;

    use super::*;
    use upstream_verifier::model::ModelsDoc;

    fn serve_site(
        routes: HashMap<&'static str, (u16, String)>,
        expected_requests: usize,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let routes = Arc::new(routes);
        let server = thread::spawn(move || {
            for _ in 0..expected_requests {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    let read = stream.read(&mut chunk).unwrap();
                    if read == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&buffer);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, body) = routes
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| (404, String::new()));
                let reason = if status == 200 { "OK" } else { "Error" };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        (format!("http://{address}"), server)
    }

    fn probe(model: &str, ok: bool, kind: Option<ErrorKind>) -> ModelProbe {
        ModelProbe {
            model: model.to_string(),
            at: "2026-12-25T00:00:00Z".to_string(),
            ok,
            correct: None,
            http: kind.map(|_| 429).or(Some(200)),
            ms: 25_000,
            kind,
            transport: None,
            problem: None,
            expected: None,
            answer: None,
        }
    }

    #[test]
    fn fast_sweep_continues_after_consecutive_transient_failures() {
        let models: Vec<String> = ["a", "b", "c", "d"]
            .iter()
            .map(|model| model.to_string())
            .collect();
        let mut calls = 0usize;
        let (probes, stop_reason, api_failure) = sweep_fast_models(&models, |model| {
            calls += 1;
            match model {
                "a" => probe(model, false, Some(ErrorKind::Timeout)),
                "b" => probe(model, false, Some(ErrorKind::Network)),
                "c" => probe(model, false, Some(ErrorKind::RateLimited)),
                _ => probe(model, true, None),
            }
        });

        assert_eq!(calls, 4);
        assert_eq!(probes.len(), 4);
        assert!(probes.last().is_some_and(|probe| probe.ok));
        assert_eq!(stop_reason, None);
        assert!(api_failure.is_none());
    }

    #[test]
    fn fast_sweep_stops_on_global_failure() {
        let models: Vec<String> = ["a", "b", "c"]
            .iter()
            .map(|model| model.to_string())
            .collect();
        let mut calls = 0usize;
        let (probes, stop_reason, api_failure) = sweep_fast_models(&models, |model| {
            calls += 1;
            if model == "b" {
                probe(model, false, Some(ErrorKind::GlobalRateLimited))
            } else {
                probe(model, true, None)
            }
        });

        assert_eq!(calls, 2);
        assert_eq!(probes.len(), 2);
        assert_eq!(stop_reason.as_deref(), Some("global_rate_limited"));
        let api_failure = api_failure.expect("global failure must update API state");
        assert!(!api_failure.ok);
        assert_eq!(api_failure.kind, Some(ErrorKind::GlobalRateLimited));
        assert_eq!(api_failure.models_count, Some(3));
    }

    #[test]
    fn provider_index_upserts_and_sorts_entries() {
        let mut providers = ProvidersDoc::default();
        let mut status = StatusDoc {
            updated_at: "2026-12-25T00:00:00Z".to_string(),
            ..Default::default()
        };
        status.api.status = upstream_verifier::model::ApiStatus::Ok;

        upsert_provider(&mut providers, "bbbbbbbbbbbbbbbb", false, &status);
        upsert_provider(&mut providers, "aaaaaaaaaaaaaaaa", true, &status);
        assert_eq!(providers.providers.len(), 2);
        assert_eq!(providers.providers[0].id, "aaaaaaaaaaaaaaaa");
        assert!(providers.providers[0].default);
        assert_eq!(providers.providers[1].path, "providers/bbbbbbbbbbbbbbbb/");

        status.updated_at = "2026-12-25T00:15:00Z".to_string();
        upsert_provider(&mut providers, "bbbbbbbbbbbbbbbb", false, &status);
        assert_eq!(providers.providers.len(), 2);
        assert_eq!(providers.providers[1].updated_at, status.updated_at);
        assert_eq!(providers.updated_at, status.updated_at);

        status.updated_at = "2026-12-24T23:00:00Z".to_string();
        upsert_provider(&mut providers, "bbbbbbbbbbbbbbbb", false, &status);
        assert_eq!(providers.providers[1].updated_at, "2026-12-25T00:15:00Z");
        assert_eq!(providers.updated_at, "2026-12-25T00:15:00Z");
    }

    #[test]
    fn provider_index_merges_local_entries_with_remote_entries() {
        let mut status = StatusDoc {
            updated_at: "2026-12-25T00:00:00Z".to_string(),
            ..Default::default()
        };
        status.api.status = upstream_verifier::model::ApiStatus::Ok;

        let mut remote = ProvidersDoc::default();
        upsert_provider(&mut remote, "bbbbbbbbbbbbbbbb", false, &status);
        let mut local = ProvidersDoc::default();
        upsert_provider(&mut local, "aaaaaaaaaaaaaaaa", true, &status);

        merge_provider_entries(&mut remote, local);
        assert_eq!(
            remote
                .providers
                .iter()
                .map(|provider| provider.id.as_str())
                .collect::<Vec<_>>(),
            vec!["aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb"]
        );
    }

    #[test]
    fn provider_page_rejects_invalid_provider_id() {
        let out = std::env::temp_dir().join(format!(
            "upstream-verifier-provider-page-{}",
            std::process::id()
        ));
        let error = write_provider_page(&out, "../../pwn").unwrap_err();
        assert!(error.to_string().contains("invalid provider_id"));
        let _ = fs::remove_dir_all(&out);
    }

    #[test]
    fn provider_page_rewrites_root_links_and_adds_back_link() {
        let out = std::env::temp_dir().join(format!(
            "upstream-verifier-provider-page-links-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&out);
        write_provider_page(&out, "abcdef0123456789").unwrap();
        let html = fs::read_to_string(out.join("providers/abcdef0123456789/index.html")).unwrap();
        assert!(html.contains("href=\"../../v1/providers.json\""));
        assert!(html.contains("href=\"../../v1/schema.json\""));
        assert!(html.contains("href=\"../../app.css\""));
        assert!(html.contains("href=\"../../favicon.svg\""));
        assert!(html.contains("src=\"../../app.js\""));
        assert!(html.contains("All providers"));
        assert!(html.contains("provider <code>abcdef0123456789</code>"));
        assert!(!html.contains("href=\"v1/schema.json\""));
        assert!(
            !out.join("providers/abcdef0123456789/.index.html.tmp")
                .exists()
        );
        let _ = fs::remove_dir_all(&out);
    }

    #[test]
    fn partial_provider_default_is_false_when_omitted() {
        let partial: Partial = serde_json::from_str(
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000}"#,
        )
        .unwrap();
        assert!(!partial.provider_default);
    }

    #[test]
    fn merge_rejects_invalid_provider_id() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-merge-invalid-{}",
            std::process::id()
        ));
        let partial_dir = root.join("partial");
        let out_dir = root.join("out");
        fs::create_dir_all(&partial_dir).unwrap();
        fs::write(
            partial_dir.join("partial.json"),
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000,"provider_id":"../../pwn","provider_default":false}"#,
        )
        .unwrap();
        let error = run_merge(&partial_dir, &out_dir, None).unwrap_err();
        assert!(error.to_string().contains("invalid provider_id"));
        assert!(!root.join("pwn").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn merge_rejects_missing_provider_id() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-merge-missing-provider-{}",
            std::process::id()
        ));
        let partial_dir = root.join("partial");
        let out_dir = root.join("out");
        fs::create_dir_all(&partial_dir).unwrap();
        fs::write(
            partial_dir.join("partial.json"),
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000,"provider_default":false}"#,
        )
        .unwrap();
        let error = run_merge(&partial_dir, &out_dir, None).unwrap_err();
        assert!(error.to_string().contains("missing provider_id"));
        assert!(!out_dir.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn merge_strips_configured_model_prefix() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-merge-prefix-{}",
            std::process::id()
        ));
        let partial_dir = root.join("partial");
        let out_dir = root.join("out");
        fs::create_dir_all(&partial_dir).unwrap();
        fs::write(
            partial_dir.join("partial.json"),
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000,"provider_id":"abcdef0123456789","provider_default":false,"inventory":["vendor/foo"],"probes":[{"model":"vendor/foo","at":"2026-12-25T00:00:00Z","ok":true,"correct":true,"http":200,"ms":10,"kind":null,"transport":"responses","problem":null,"expected":null,"answer":null}]}"#,
        )
        .unwrap();
        run_merge_with_prefix(&partial_dir, &out_dir, None, "vendor/").unwrap();
        let models: serde_json::Value = serde_json::from_slice(
            &fs::read(out_dir.join("providers/abcdef0123456789/v1/models.json")).unwrap(),
        )
        .unwrap();
        assert!(models["models"].get("foo").is_some());
        assert!(models["models"].get("vendor/foo").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn merge_aborts_when_site_cannot_be_loaded() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-merge-site-error-{}",
            std::process::id()
        ));
        let partial_dir = root.join("partial");
        let out_dir = root.join("out");
        fs::create_dir_all(&partial_dir).unwrap();
        fs::write(
            partial_dir.join("partial.json"),
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000,"provider_id":"abcdef0123456789","provider_default":false,"inventory":["foo"]}"#,
        )
        .unwrap();
        let error = run_merge_with_prefix(
            &partial_dir,
            &out_dir,
            Some("http://127.0.0.1:1".to_string()),
            "",
        )
        .unwrap_err();
        assert!(error.to_string().contains("failed") || error.to_string().contains("HTTP"));
        assert!(!out_dir.join("providers/abcdef0123456789").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn stale_partial_still_rebuilds_current_site() {
        let mut status = StatusDoc {
            schema_version: 1,
            updated_at: "2026-12-25T00:00:02Z".to_string(),
            ..Default::default()
        };
        status.runs.fast.at = Some("2026-12-25T00:00:02Z".to_string());
        let routes = HashMap::from([
            (
                "/v1/status.json",
                (200, serde_json::to_string(&status).unwrap()),
            ),
            (
                "/v1/models.json",
                (200, serde_json::to_string(&ModelsDoc::default()).unwrap()),
            ),
            ("/v1/deep.json", (404, String::new())),
            ("/v1/history/index.json", (404, String::new())),
            ("/v1/providers.json", (404, String::new())),
        ]);
        let (base, server) = serve_site(routes, 5);
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-stale-rebuild-{}",
            std::process::id()
        ));
        let partial_dir = root.join("partial");
        let out_dir = root.join("out");
        fs::create_dir_all(&partial_dir).unwrap();
        fs::write(
            partial_dir.join("partial.json"),
            r#"{"lane":"fast","started_at":"2026-12-25T00:00:00Z","finished_at":"2026-12-25T00:00:01Z","duration_ms":1000,"provider_id":"abcdef0123456789","provider_default":true,"inventory":["a"]}"#,
        )
        .unwrap();
        run_merge_with_prefix(&partial_dir, &out_dir, Some(base), "").unwrap();
        assert!(out_dir.join("v1/status.json").exists());
        assert!(out_dir.join("v1/models.json").exists());
        assert!(
            out_dir
                .join("providers/abcdef0123456789/index.html")
                .exists()
        );
        server.join().unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn site_snapshot_normalization_strips_model_prefix() {
        use upstream_verifier::model::{ModelState, ModelsDoc};

        let mut models = ModelsDoc::default();
        models
            .models
            .insert("vendor/foo".to_string(), ModelState::default());
        let mut snapshot = SiteSnapshot {
            models: Some(models),
            ..Default::default()
        };
        normalize_site_snapshot(&mut snapshot, "vendor/");
        let models = snapshot.models.unwrap();
        assert!(models.models.contains_key("foo"));
        assert!(!models.models.contains_key("vendor/foo"));
    }

    fn model_state(
        status: upstream_verifier::model::ModelStatus,
        availability_ok: Option<bool>,
    ) -> upstream_verifier::model::ModelState {
        let mut state = upstream_verifier::model::ModelState {
            status,
            ..Default::default()
        };
        state.last_availability = availability_ok.map(|ok| upstream_verifier::model::ProbeRef {
            at: "2026-12-25T00:00:00Z".to_string(),
            ok,
            ..Default::default()
        });
        state
    }

    #[test]
    fn deep_candidates_cover_all_working_models_and_new_models() {
        use upstream_verifier::model::{ModelStatus, ModelsDoc};

        let mut doc = ModelsDoc::default();
        doc.models
            .insert("a".to_string(), model_state(ModelStatus::Ok, Some(true)));
        doc.models.insert(
            "b".to_string(),
            model_state(ModelStatus::Degraded, Some(false)),
        );
        doc.models.insert(
            "c".to_string(),
            model_state(ModelStatus::Unavailable, Some(false)),
        );
        doc.models
            .insert("d".to_string(), model_state(ModelStatus::Unknown, None));
        doc.models
            .insert("e".to_string(), model_state(ModelStatus::Unknown, None));
        doc.models.insert(
            "f".to_string(),
            model_state(ModelStatus::Removed, Some(true)),
        );
        let snapshot = upstream_verifier::site::SiteSnapshot {
            models: Some(doc),
            ..Default::default()
        };
        let inventory: Vec<String> = ["a", "b", "c", "d", "e", "f", "g"]
            .iter()
            .map(|model| model.to_string())
            .collect();
        let new_set: BTreeSet<String> = ["e".to_string()].into_iter().collect();

        assert_eq!(
            deep_candidates(&snapshot, &inventory, &new_set),
            vec!["e".to_string(), "a".to_string()]
        );
    }

    #[test]
    fn deep_candidates_fall_back_to_inventory_without_availability() {
        let snapshot = upstream_verifier::site::SiteSnapshot::default();
        let inventory: Vec<String> = ["a", "b"].iter().map(|model| model.to_string()).collect();
        let new_set = BTreeSet::new();
        assert_eq!(
            deep_candidates(&snapshot, &inventory, &new_set),
            vec!["a".to_string(), "b".to_string()]
        );
    }
}
