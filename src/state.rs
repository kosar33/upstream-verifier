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

use chrono::Utc;
use serde_json::json;

use crate::asm::digest64;
use crate::model::{
    ApiStatus, AvailabilityState, DeepDoc, DeepRun, HistoryEvent, ImageRef, ImageResult, LmfpdRef,
    LmfpdResult, MathResult, MathTaskRef, ModelProbe, ModelState, ModelStatus, ModelsDoc, Partial,
    ProbeRef, RunStamp, StatusDoc, Summary,
};
use crate::scenario::ErrorKind;
use crate::site::SiteSnapshot;

pub struct MergeResult {
    pub status: StatusDoc,
    pub models: ModelsDoc,
    pub deep: DeepDoc,
    pub history: BTreeMap<String, Vec<HistoryEvent>>,
    pub skipped_stale: bool,
}

pub fn merge_partial(current: SiteSnapshot, partial: &Partial) -> MergeResult {
    let baseline = !current
        .models
        .as_ref()
        .is_some_and(|doc| doc.models.is_empty())
        && current.models.is_some();
    let known_before: BTreeSet<String> = current
        .models
        .as_ref()
        .map(|doc| doc.models.keys().cloned().collect())
        .unwrap_or_default();

    let lane_stamp = current
        .status
        .as_ref()
        .and_then(|status| match partial.lane.as_str() {
            "fast" => status.runs.fast.at.as_deref(),
            "deep" => status.runs.deep.at.as_deref(),
            "math" => status.runs.math.at.as_deref(),
            "heavy" => status.runs.heavy.at.as_deref(),
            _ => None,
        });
    if lane_stamp
        .is_some_and(|at| !partial.finished_at.is_empty() && partial.finished_at.as_str() <= at)
    {
        let now = partial.finished_at.clone();
        let mut history = current.history;
        append_history(&mut history, &mut [], &now);
        return MergeResult {
            status: current.status.unwrap_or_default(),
            models: current.models.unwrap_or_default(),
            deep: current.deep.unwrap_or_default(),
            history,
            skipped_stale: true,
        };
    }

    let mut status = current.status.unwrap_or_default();
    let mut models_doc = current.models.unwrap_or_default();
    let mut deep_doc = current.deep.unwrap_or_default();
    let mut history = current.history;
    let mut new_events: Vec<HistoryEvent> = Vec::new();
    let now = partial.finished_at.clone();

    status.schema_version = crate::model::SCHEMA_VERSION;
    models_doc.schema_version = crate::model::SCHEMA_VERSION;
    deep_doc.schema_version = crate::model::SCHEMA_VERSION;
    if partial.provider_id.is_some() {
        status.provider_id = partial.provider_id.clone();
    }

    if let Some(api) = &partial.api {
        let api_is_newer =
            status.api.checked_at.is_empty() || api.at.as_str() >= status.api.checked_at.as_str();
        if !api_is_newer {
            // A long-running lane carries an API observation from its start;
            // do not overwrite a fresher observation from another lane.
        } else {
            let old_status = status.api.status;
            let old_kind = status.api.error_kind;
            status.api.checked_at = api.at.clone();
            status.api.http = api.http;
            status.api.latency_ms = Some(api.ms);
            status.api.models_count = api.models_count;
            if api.ok {
                status.api.status = ApiStatus::Ok;
                status.api.error_kind = None;
                status.api.consecutive_failures = 0;
            } else {
                status.api.consecutive_failures = status.api.consecutive_failures.saturating_add(1);
                let kind = api.kind.unwrap_or(ErrorKind::Unknown);
                status.api.status = match kind {
                    ErrorKind::Auth | ErrorKind::Forbidden => ApiStatus::AuthFailed,
                    ErrorKind::Maintenance => ApiStatus::Maintenance,
                    ErrorKind::RateLimited | ErrorKind::GlobalRateLimited => ApiStatus::RateLimited,
                    _ => ApiStatus::Unavailable,
                };
                status.api.error_kind = Some(kind);
            }
            if old_status != status.api.status || old_kind != status.api.error_kind {
                new_events.push(HistoryEvent {
                    ts: now.clone(),
                    kind: "api_status".to_string(),
                    model: None,
                    status: Some(api_status_str(status.api.status).to_string()),
                    detail: Some(json!({
                        "http": api.http,
                        "error_kind": status.api.error_kind.map(ErrorKind::as_str),
                        "models_count": api.models_count,
                    })),
                    id: None,
                });
            }
        }
    }

    if partial.lane == "fast"
        && let Some(inventory) = &partial.inventory
    {
        let mut inventory = inventory.clone();
        inventory.sort();
        inventory.dedup();
        let inventory_set: BTreeSet<String> = inventory.iter().cloned().collect();
        if !baseline {
            for model in &inventory {
                models_doc
                    .models
                    .entry(model.clone())
                    .or_insert_with(|| ModelState {
                        status: ModelStatus::Unknown,
                        first_seen: Some(now.clone()),
                        last_seen: Some(now.clone()),
                        removed_at: None,
                        new: false,
                        consecutive_failures: 0,
                        last_availability: None,
                        last_math: None,
                        last_image: None,
                        last_lmfpd: None,
                        reference_math: BTreeMap::new(),
                    });
            }
        } else {
            for model in &inventory {
                let state = models_doc.models.entry(model.clone()).or_insert_with(|| {
                    new_events.push(HistoryEvent {
                        ts: now.clone(),
                        kind: "new_model".to_string(),
                        model: Some(model.clone()),
                        status: Some("discovered".to_string()),
                        detail: None,
                        id: None,
                    });
                    ModelState {
                        status: ModelStatus::Unknown,
                        first_seen: Some(now.clone()),
                        last_seen: Some(now.clone()),
                        removed_at: None,
                        new: true,
                        consecutive_failures: 0,
                        last_availability: None,
                        last_math: None,
                        last_image: None,
                        last_lmfpd: None,
                        reference_math: BTreeMap::new(),
                    }
                });
                state.last_seen = Some(now.clone());
                if state.status == ModelStatus::Removed {
                    state.status = ModelStatus::Unknown;
                    state.removed_at = None;
                    state.new = true;
                    state.last_seen = Some(now.clone());
                    new_events.push(HistoryEvent {
                        ts: now.clone(),
                        kind: "new_model".to_string(),
                        model: Some(model.clone()),
                        status: Some("reappeared".to_string()),
                        detail: None,
                        id: None,
                    });
                }
            }
            for (model, state) in models_doc.models.iter_mut() {
                if !inventory_set.contains(model) && state.status != ModelStatus::Removed {
                    state.status = ModelStatus::Removed;
                    state.removed_at = Some(now.clone());
                    state.new = false;
                    new_events.push(HistoryEvent {
                        ts: now.clone(),
                        kind: "removed_model".to_string(),
                        model: Some(model.clone()),
                        status: Some("removed".to_string()),
                        detail: None,
                        id: None,
                    });
                }
            }
        }
    }

    for model in &partial.new_models {
        if models_doc.models.contains_key(model) {
            continue;
        }
        let state = ensure_model(
            &mut models_doc,
            model,
            &now,
            baseline,
            &known_before,
            &mut new_events,
        );
        if !state.new {
            state.new = true;
            new_events.push(HistoryEvent {
                ts: now.clone(),
                kind: "new_model".to_string(),
                model: Some(model.clone()),
                status: Some("discovered".to_string()),
                detail: None,
                id: None,
            });
        }
    }

    for probe in &partial.probes {
        if probe.kind.is_some_and(ErrorKind::is_global) {
            // A global rate limit, auth failure, or maintenance response is
            // not evidence about this model. The run metadata/API state carry
            // the failure; the previous per-model observation stays fresh
            // until a real model response is obtained.
            continue;
        }
        let stale = models_doc
            .models
            .get(&probe.model)
            .and_then(|state| {
                state
                    .last_availability
                    .as_ref()
                    .or(state.last_math.as_ref())
            })
            .is_some_and(|last| probe.at.as_str() < last.at.as_str());
        if stale {
            continue;
        }
        let state = ensure_model(
            &mut models_doc,
            &probe.model,
            &now,
            baseline,
            &known_before,
            &mut new_events,
        );
        let old_status = state.status;
        let probe_ref = ProbeRef {
            at: probe.at.clone(),
            ok: probe.ok,
            correct: probe.correct,
            http: probe.http,
            ms: Some(probe.ms),
            kind: probe.kind,
            transport: probe.transport.clone(),
            problem: probe.problem.clone(),
            expected: probe.expected.clone(),
            answer: probe.answer.clone(),
        };
        state.last_availability = Some(probe_ref.clone());
        // Keep the historical field populated for consumers of the original
        // v1 contract. `last_availability` is the canonical name going
        // forward; both fields describe the same cheap liveness probe.
        state.last_math = Some(probe_ref);
        apply_availability_result(state, probe);
        if old_status != state.status {
            new_events.push(HistoryEvent {
                ts: now.clone(),
                kind: "model_status".to_string(),
                model: Some(probe.model.clone()),
                status: Some(model_status_str(state.status).to_string()),
                detail: Some(json!({
                    "http": probe.http,
                    "error_kind": probe.kind.map(ErrorKind::as_str),
                })),
                id: None,
            });
        }
    }

    for result in &partial.lmfpd {
        if result.error_kind.is_some_and(ErrorKind::is_global) {
            continue;
        }
        let stale = models_doc
            .models
            .get(&result.model)
            .and_then(|state| state.last_lmfpd.as_ref())
            .is_some_and(|last| result.at.as_str() < last.at.as_str());
        if stale {
            continue;
        }
        let state = ensure_model(
            &mut models_doc,
            &result.model,
            &now,
            baseline,
            &known_before,
            &mut new_events,
        );
        state.last_lmfpd = Some(LmfpdRef {
            at: result.at.clone(),
            decision: result.decision.clone(),
            prediction: result.prediction.clone(),
            probability: result.probability,
            samples: result.samples,
            scored_samples: result.scored_samples,
            ms: result.ms,
            inconclusive: result.inconclusive,
            kind: result.error_kind,
        });
        new_events.push(HistoryEvent {
            ts: now.clone(),
            kind: "lmfpd".to_string(),
            model: Some(result.model.clone()),
            status: Some(if result.inconclusive {
                "inconclusive".to_string()
            } else {
                "scored".to_string()
            }),
            detail: Some(json!({
                "decision": result.decision,
                "prediction": result.prediction,
                "probability": result.probability,
                "samples": result.samples,
                "scored_samples": result.scored_samples,
                "error_kind": result.error_kind.map(ErrorKind::as_str),
            })),
            id: None,
        });
    }

    for result in &partial.images {
        if result.kind.is_some_and(ErrorKind::is_global) {
            continue;
        }
        let stale = models_doc
            .models
            .get(&result.model)
            .and_then(|state| state.last_image.as_ref())
            .is_some_and(|last| result.at.as_str() < last.at.as_str());
        if stale {
            continue;
        }
        let state = ensure_model(
            &mut models_doc,
            &result.model,
            &now,
            baseline,
            &known_before,
            &mut new_events,
        );
        state.last_image = Some(ImageRef {
            at: result.at.clone(),
            accepted: result.accepted,
            http: result.http,
            ms: Some(result.ms),
            kind: result.kind,
            transport: result.transport.clone(),
        });
        new_events.push(HistoryEvent {
            ts: now.clone(),
            kind: "image".to_string(),
            model: Some(result.model.clone()),
            status: Some(
                if result.accepted {
                    "accepted"
                } else {
                    "rejected"
                }
                .to_string(),
            ),
            detail: Some(json!({
                "http": result.http,
                "error_kind": result.kind.map(ErrorKind::as_str),
                "ms": result.ms,
            })),
            id: None,
        });
    }

    for result in &partial.math {
        if result.kind.is_some_and(ErrorKind::is_global) {
            continue;
        }
        let stale = models_doc
            .models
            .get(&result.model)
            .and_then(|state| state.reference_math.get(&result.task))
            .is_some_and(|last| result.at.as_str() < last.at.as_str());
        if stale {
            continue;
        }
        let state = ensure_model(
            &mut models_doc,
            &result.model,
            &now,
            baseline,
            &known_before,
            &mut new_events,
        );
        let task_ref = MathTaskRef {
            at: result.at.clone(),
            task: result.task.clone(),
            correct: result.correct,
            answered: result.answered,
            ms: result.ms,
            kind: result.kind,
        };
        state.reference_math.insert(result.task.clone(), task_ref);
        new_events.push(HistoryEvent {
            ts: now.clone(),
            kind: "math".to_string(),
            model: Some(result.model.clone()),
            status: Some(
                if result.correct {
                    "correct"
                } else if result.answered {
                    "incorrect"
                } else {
                    "unanswered"
                }
                .to_string(),
            ),
            detail: Some(json!({
                "task": result.task,
                "answered": result.answered,
                "ms": result.ms,
                "error_kind": result.kind.map(ErrorKind::as_str),
            })),
            id: None,
        });
    }

    for state in models_doc.models.values_mut() {
        if state.new {
            let lmfpd_done = state
                .last_lmfpd
                .as_ref()
                .is_some_and(|r| !r.inconclusive && r.prediction.is_some());
            let image_done = state.last_image.as_ref().is_some_and(|r| r.accepted);
            let math_done = state
                .reference_math
                .values()
                .any(|r| r.kind.is_none() && r.answered);
            if lmfpd_done && image_done && math_done {
                state.new = false;
            }
        }
    }

    let tested = if partial.lane == "fast" {
        availability_from_partial(partial).checked_models
    } else if partial.lane == "deep" {
        let mut models: BTreeSet<String> = BTreeSet::new();
        models.extend(
            partial
                .lmfpd
                .iter()
                .filter(|r| !r.error_kind.is_some_and(ErrorKind::is_global))
                .map(|r| r.model.clone()),
        );
        models.extend(
            partial
                .images
                .iter()
                .filter(|r| !r.kind.is_some_and(ErrorKind::is_global))
                .map(|r| r.model.clone()),
        );
        models.extend(
            partial
                .math
                .iter()
                .filter(|r| !r.kind.is_some_and(ErrorKind::is_global))
                .map(|r| r.model.clone()),
        );
        models.len()
    } else {
        partial.probes.len() + partial.lmfpd.len() + partial.images.len() + partial.math.len()
    };
    let stamp = RunStamp {
        at: Some(now.clone()),
        duration_ms: Some(partial.duration_ms),
        tested: Some(tested),
    };
    match partial.lane.as_str() {
        "fast" => status.runs.fast = stamp,
        "deep" => status.runs.deep = stamp,
        "math" => status.runs.math = stamp,
        "heavy" => status.runs.heavy = stamp,
        _ => {}
    }

    if partial.lane == "fast" {
        status.availability = availability_from_partial(partial);
    }

    if partial.lane == "deep" {
        let mut models: BTreeSet<String> = BTreeSet::new();
        let lmfpd: Vec<LmfpdResult> = partial
            .lmfpd
            .iter()
            .filter(|r| !r.error_kind.is_some_and(ErrorKind::is_global))
            .cloned()
            .collect();
        let images: Vec<ImageResult> = partial
            .images
            .iter()
            .filter(|r| !r.kind.is_some_and(ErrorKind::is_global))
            .cloned()
            .collect();
        let math: Vec<MathResult> = partial
            .math
            .iter()
            .filter(|r| !r.kind.is_some_and(ErrorKind::is_global))
            .cloned()
            .collect();
        models.extend(lmfpd.iter().map(|r| r.model.clone()));
        models.extend(images.iter().map(|r| r.model.clone()));
        models.extend(math.iter().map(|r| r.model.clone()));
        if now.as_str() > deep_doc.updated_at.as_str() {
            deep_doc.updated_at = now.clone();
        }
        deep_doc.run = Some(DeepRun {
            lane: partial.lane.clone(),
            started_at: partial.started_at.clone(),
            finished_at: partial.finished_at.clone(),
            duration_ms: partial.duration_ms,
            tested_models: models.len(),
        });
        deep_doc.lmfpd = lmfpd;
        deep_doc.images = images;
        deep_doc.math = math;
    }

    if now.as_str() > status.updated_at.as_str() {
        status.updated_at = now.clone();
    }
    if now.as_str() > models_doc.updated_at.as_str() {
        models_doc.updated_at = now.clone();
    }
    status.summary = summarize(&models_doc.models);
    status.new_models = models_doc
        .models
        .iter()
        .filter(|(_, state)| state.new)
        .map(|(id, _)| id.clone())
        .collect();

    append_history(&mut history, &mut new_events, &now);

    MergeResult {
        status,
        models: models_doc,
        deep: deep_doc,
        history,
        skipped_stale: false,
    }
}

fn ensure_model<'a>(
    models: &'a mut ModelsDoc,
    model: &str,
    now: &str,
    baseline: bool,
    known_before: &BTreeSet<String>,
    new_events: &mut Vec<HistoryEvent>,
) -> &'a mut ModelState {
    let existed = models.models.contains_key(model);
    let state = models
        .models
        .entry(model.to_string())
        .or_insert_with(|| ModelState {
            status: ModelStatus::Unknown,
            first_seen: Some(now.to_string()),
            last_seen: Some(now.to_string()),
            removed_at: None,
            new: baseline && !known_before.contains(model),
            consecutive_failures: 0,
            last_availability: None,
            last_math: None,
            last_image: None,
            last_lmfpd: None,
            reference_math: BTreeMap::new(),
        });
    if !existed && state.new {
        new_events.push(HistoryEvent {
            ts: now.to_string(),
            kind: "new_model".to_string(),
            model: Some(model.to_string()),
            status: Some("discovered".to_string()),
            detail: None,
            id: None,
        });
    }
    state
}

pub fn global_stop_reason(kind: ErrorKind) -> String {
    match kind {
        ErrorKind::Auth | ErrorKind::Forbidden => "global_auth_failure".to_string(),
        ErrorKind::GlobalRateLimited | ErrorKind::RateLimited => "global_rate_limited".to_string(),
        ErrorKind::Maintenance => "global_maintenance".to_string(),
        other => format!("global_{}", other.as_str()),
    }
}

pub fn availability_from_partial(partial: &Partial) -> AvailabilityState {
    let inventory: Option<BTreeSet<&str>> = partial
        .inventory
        .as_ref()
        .map(|models| models.iter().map(String::as_str).collect());
    let listed_models = inventory.as_ref().map(BTreeSet::len);
    let checked_models = partial
        .probes
        .iter()
        .filter(|probe| !probe.kind.is_some_and(ErrorKind::is_global))
        .map(|probe| probe.model.as_str())
        .filter(|model| {
            inventory
                .as_ref()
                .is_some_and(|listed| listed.contains(model))
        })
        .collect::<BTreeSet<_>>()
        .len();
    let stop_reason = partial
        .availability
        .stop_reason
        .clone()
        .or_else(|| {
            partial
                .probes
                .iter()
                .find_map(|probe| probe.kind.filter(|kind| kind.is_global()))
                .map(global_stop_reason)
        })
        .or_else(|| {
            if partial.inventory.is_none() && partial.api.as_ref().is_some_and(|api| !api.ok) {
                Some(format!(
                    "inventory_{}",
                    partial
                        .api
                        .as_ref()
                        .and_then(|api| api.kind)
                        .unwrap_or(ErrorKind::Unknown)
                        .as_str()
                ))
            } else {
                None
            }
        });
    let coverage = listed_models.map(|listed| {
        if listed == 0 {
            1.0
        } else {
            checked_models.min(listed) as f64 / listed as f64
        }
    });
    let complete = listed_models.is_some_and(|listed| checked_models >= listed);

    AvailabilityState {
        listed_models,
        checked_models,
        coverage,
        complete,
        started_at: if partial.availability.started_at.is_empty() {
            partial.started_at.clone()
        } else {
            partial.availability.started_at.clone()
        },
        finished_at: if partial.availability.finished_at.is_empty() {
            partial.finished_at.clone()
        } else {
            partial.availability.finished_at.clone()
        },
        stop_reason,
    }
}

fn apply_availability_result(state: &mut ModelState, probe: &ModelProbe) {
    if probe.ok {
        state.consecutive_failures = 0;
        state.status = ModelStatus::Ok;
        return;
    }
    let kind = probe.kind.unwrap_or(ErrorKind::Unknown);
    if kind.is_global() {
        // A service-level failure must not be written down as a property of
        // one model. The run's API state carries that signal.
        return;
    }
    state.consecutive_failures = state.consecutive_failures.saturating_add(1);
    if kind.is_model_specific() || state.consecutive_failures >= 2 {
        state.status = ModelStatus::Unavailable;
    } else {
        state.status = ModelStatus::Degraded;
    }
}

fn summarize(models: &BTreeMap<String, ModelState>) -> Summary {
    let mut summary = Summary {
        total: models.len(),
        ..Summary::default()
    };
    for state in models.values() {
        match state.status {
            ModelStatus::Ok => summary.ok += 1,
            ModelStatus::Degraded => summary.degraded += 1,
            ModelStatus::Unavailable => summary.unavailable += 1,
            ModelStatus::Unknown => summary.unknown += 1,
            ModelStatus::Removed => summary.removed += 1,
        }
        if state.new {
            summary.new += 1;
        }
    }
    summary.active = summary.total.saturating_sub(summary.removed);
    summary
}

fn append_history(
    history: &mut BTreeMap<String, Vec<HistoryEvent>>,
    new_events: &mut [HistoryEvent],
    now: &str,
) {
    let mut existing_ids: BTreeSet<String> = BTreeSet::new();
    for events in history.values_mut() {
        for event in events.iter_mut() {
            if event.id.is_none() {
                event.id = Some(event_id(event));
            }
            if let Some(id) = &event.id {
                existing_ids.insert(id.clone());
            }
        }
    }

    for event in new_events {
        if event.id.is_none() {
            event.id = Some(event_id(event));
        }
        if let Some(id) = &event.id
            && !existing_ids.insert(id.clone())
        {
            continue;
        }
        let month = month_key(&event.ts).unwrap_or_else(|| {
            month_key(now).unwrap_or_else(|| Utc::now().format("%Y-%m").to_string())
        });
        history.entry(month).or_default().push(event.clone());
    }
}

fn event_id(event: &HistoryEvent) -> String {
    let mut copy = event.clone();
    copy.id = None;
    let bytes = serde_json::to_vec(&copy).unwrap_or_default();
    format!("{:016x}", digest64(&bytes))
}

fn month_key(ts: &str) -> Option<String> {
    if ts.is_ascii()
        && ts.len() >= 7
        && ts.as_bytes()[4] == b'-'
        && ts[..4].chars().all(|c| c.is_ascii_digit())
        && ts[5..7].chars().all(|c| c.is_ascii_digit())
    {
        Some(ts[..7].to_string())
    } else {
        None
    }
}

pub fn prune_history(
    history: &mut BTreeMap<String, Vec<HistoryEvent>>,
    keep_months: usize,
    reference: &str,
) {
    if keep_months == 0 {
        return;
    }
    let Some(reference_month) = month_key(reference) else {
        return;
    };
    let Some(reference_index) = month_index(&reference_month) else {
        return;
    };
    let keep = i64::try_from(keep_months).unwrap_or(i64::MAX);
    let cutoff = reference_index.saturating_sub(keep - 1);
    history.retain(|month, _| month_index(month).is_some_and(|index| index >= cutoff));
}

fn month_index(month: &str) -> Option<i64> {
    if !month.is_ascii() || month.len() != 7 || month.as_bytes()[4] != b'-' {
        return None;
    }
    let year: i64 = month[..4].parse().ok()?;
    let month_number: i64 = month[5..7].parse().ok()?;
    if !(1..=12).contains(&month_number) {
        return None;
    }
    Some(year * 12 + (month_number - 1))
}

pub fn api_status_str(status: ApiStatus) -> &'static str {
    match status {
        ApiStatus::Ok => "ok",
        ApiStatus::Degraded => "degraded",
        ApiStatus::Unavailable => "unavailable",
        ApiStatus::AuthFailed => "auth_failed",
        ApiStatus::RateLimited => "rate_limited",
        ApiStatus::Maintenance => "maintenance",
    }
}

pub fn model_status_str(status: ModelStatus) -> &'static str {
    match status {
        ModelStatus::Ok => "ok",
        ModelStatus::Degraded => "degraded",
        ModelStatus::Unavailable => "unavailable",
        ModelStatus::Unknown => "unknown",
        ModelStatus::Removed => "removed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ApiProbe, ImageResult, LmfpdResult, MathResult, ModelProbe};

    fn partial(lane: &str) -> Partial {
        Partial {
            lane: lane.to_string(),
            started_at: "2026-12-24T00:00:00Z".to_string(),
            finished_at: "2026-12-24T00:00:01Z".to_string(),
            duration_ms: 1000,
            provider_id: Some("0123456789abcdef".to_string()),
            provider_default: true,
            api: Some(ApiProbe {
                at: "2026-12-24T00:00:00Z".to_string(),
                ok: true,
                http: Some(200),
                ms: 10,
                kind: None,
                models_count: Some(2),
            }),
            inventory: Some(vec!["a".into(), "b".into()]),
            availability: AvailabilityState::default(),
            new_models: vec![],
            probes: vec![],
            lmfpd: vec![],
            images: vec![],
            math: vec![],
        }
    }

    fn availability_probe(model: &str, at: &str, ok: bool, kind: Option<ErrorKind>) -> ModelProbe {
        ModelProbe {
            model: model.to_string(),
            at: at.to_string(),
            ok,
            correct: None,
            http: kind.map(|_| 429).or(Some(200)),
            ms: 5,
            kind,
            transport: Some("responses".to_string()),
            problem: None,
            expected: None,
            answer: None,
        }
    }

    #[test]
    fn detects_new_model_on_second_run() {
        let first = merge_partial(SiteSnapshot::default(), &partial("fast"));
        assert_eq!(first.models.models.len(), 2);
        assert!(first.models.models.values().all(|m| !m.new));

        let mut next = partial("fast");
        next.inventory = Some(vec!["a".into(), "b".into(), "c".into()]);
        next.finished_at = "2026-12-24T00:15:00Z".to_string();
        let second = merge_partial(
            SiteSnapshot {
                status: first.status.clone().into(),
                models: first.models.clone().into(),
                deep: first.deep.clone().into(),
                history: first.history,
            },
            &next,
        );
        assert!(second.models.models["c"].new);
        assert!(second.status.new_models.contains(&"c".to_string()));
        assert!(
            second
                .history
                .values()
                .flatten()
                .any(|e| e.kind == "new_model")
        );
    }

    #[test]
    fn global_failure_does_not_blame_model() {
        let first = merge_partial(SiteSnapshot::default(), &partial("fast"));
        let mut probe = partial("fast");
        probe.finished_at = "2026-12-24T00:15:00Z".to_string();
        probe.api = Some(ApiProbe {
            at: "2026-12-24T00:14:59Z".to_string(),
            ok: false,
            http: Some(429),
            ms: 5,
            kind: Some(ErrorKind::GlobalRateLimited),
            models_count: Some(2),
        });
        probe.probes.push(ModelProbe {
            model: "a".into(),
            at: "2026-12-24T00:15:00Z".into(),
            ok: false,
            correct: None,
            http: Some(429),
            ms: 5,
            kind: Some(ErrorKind::GlobalRateLimited),
            transport: None,
            problem: None,
            expected: None,
            answer: None,
        });
        let second = merge_partial(
            SiteSnapshot {
                status: first.status.into(),
                models: first.models.into(),
                deep: first.deep.into(),
                history: first.history,
            },
            &probe,
        );
        assert_eq!(second.models.models["a"].status, ModelStatus::Unknown);
        assert_eq!(second.status.api.status, ApiStatus::RateLimited);
    }

    #[test]
    fn inventory_failure_publishes_incomplete_sweep_without_blaming_models() {
        let mut first = partial("fast");
        first.probes = vec![availability_probe("a", "2026-12-24T00:00:01Z", true, None)];
        let first_result = merge_partial(SiteSnapshot::default(), &first);

        let mut failed = partial("fast");
        failed.finished_at = "2026-12-24T00:15:01Z".to_string();
        failed.inventory = None;
        failed.probes.clear();
        failed.api = Some(ApiProbe {
            at: "2026-12-24T00:15:00Z".to_string(),
            ok: false,
            http: None,
            ms: 3,
            kind: Some(ErrorKind::Network),
            models_count: None,
        });
        let second = merge_partial(
            SiteSnapshot {
                status: Some(first_result.status),
                models: Some(first_result.models),
                deep: Some(first_result.deep),
                history: first_result.history,
            },
            &failed,
        );

        assert_eq!(second.status.availability.listed_models, None);
        assert_eq!(second.status.availability.coverage, None);
        assert!(!second.status.availability.complete);
        assert_eq!(
            second.status.availability.stop_reason.as_deref(),
            Some("inventory_network")
        );
        assert_eq!(second.models.models["a"].status, ModelStatus::Ok);
        assert_eq!(
            second.models.models["a"]
                .last_availability
                .as_ref()
                .map(|probe| probe.at.as_str()),
            Some("2026-12-24T00:00:01Z")
        );
    }

    #[test]
    fn records_full_availability_coverage_and_freshness() {
        let mut sweep = partial("fast");
        sweep.probes = vec![
            availability_probe("a", "2026-12-24T00:00:01Z", true, None),
            availability_probe("b", "2026-12-24T00:00:02Z", true, None),
        ];
        let result = merge_partial(SiteSnapshot::default(), &sweep);

        assert_eq!(result.status.availability.listed_models, Some(2));
        assert_eq!(result.status.availability.checked_models, 2);
        assert_eq!(result.status.availability.coverage, Some(1.0));
        assert!(result.status.availability.complete);
        assert_eq!(result.status.availability.stop_reason, None);
        assert_eq!(
            result.models.models["a"]
                .last_availability
                .as_ref()
                .map(|probe| probe.at.as_str()),
            Some("2026-12-24T00:00:01Z")
        );
    }

    #[test]
    fn coverage_counts_only_distinct_models_from_current_inventory() {
        let mut sweep = partial("fast");
        sweep.probes = vec![
            availability_probe("a", "2026-12-24T00:00:01Z", true, None),
            availability_probe("a", "2026-12-24T00:00:02Z", true, None),
            availability_probe("outside-inventory", "2026-12-24T00:00:03Z", true, None),
        ];
        let result = merge_partial(SiteSnapshot::default(), &sweep);

        assert_eq!(result.status.availability.checked_models, 1);
        assert_eq!(result.status.availability.coverage, Some(0.5));
        assert!(!result.status.availability.complete);
    }

    #[test]
    fn incomplete_global_sweep_preserves_previous_model_observation() {
        let mut first = partial("fast");
        first.probes = vec![availability_probe("a", "2026-12-24T00:00:01Z", true, None)];
        let first_result = merge_partial(SiteSnapshot::default(), &first);

        let mut second = partial("fast");
        second.finished_at = "2026-12-24T00:15:01Z".to_string();
        second.api = Some(ApiProbe {
            at: "2026-12-24T00:15:00Z".to_string(),
            ok: false,
            http: Some(429),
            ms: 5,
            kind: Some(ErrorKind::GlobalRateLimited),
            models_count: Some(2),
        });
        second.probes = vec![availability_probe(
            "a",
            "2026-12-24T00:15:01Z",
            false,
            Some(ErrorKind::GlobalRateLimited),
        )];
        let second_result = merge_partial(
            SiteSnapshot {
                status: Some(first_result.status),
                models: Some(first_result.models),
                deep: Some(first_result.deep),
                history: first_result.history,
            },
            &second,
        );

        assert!(!second_result.status.availability.complete);
        assert_eq!(
            second_result.status.availability.stop_reason.as_deref(),
            Some("global_rate_limited")
        );
        assert_eq!(second_result.status.availability.checked_models, 0);
        assert_eq!(second_result.status.api.status, ApiStatus::RateLimited);
        assert_eq!(second_result.models.models["a"].status, ModelStatus::Ok);
        assert_eq!(
            second_result.models.models["a"]
                .last_availability
                .as_ref()
                .map(|probe| probe.at.as_str()),
            Some("2026-12-24T00:00:01Z")
        );
    }

    #[test]
    fn new_model_clears_after_full_deep_suite() {
        let first = merge_partial(SiteSnapshot::default(), &partial("fast"));
        let mut second_fast = partial("fast");
        second_fast.inventory = Some(vec!["a".into(), "b".into(), "c".into()]);
        second_fast.finished_at = "2026-12-24T00:15:00Z".to_string();
        let second = merge_partial(
            SiteSnapshot {
                status: first.status.into(),
                models: first.models.into(),
                deep: first.deep.into(),
                history: first.history,
            },
            &second_fast,
        );
        assert!(second.models.models["c"].new);

        let mut deep = partial("deep");
        deep.inventory = None;
        deep.new_models = vec!["c".into()];
        deep.finished_at = "2026-12-24T00:30:00Z".to_string();
        deep.lmfpd.push(LmfpdResult {
            model: "c".into(),
            at: "2026-12-24T00:25:00Z".into(),
            decision: Some("scored".into()),
            prediction: Some("c".into()),
            probability: Some(0.99),
            samples: 3,
            scored_samples: 3,
            ms: 1000,
            inconclusive: false,
            error_kind: None,
        });
        deep.images.push(ImageResult {
            model: "c".into(),
            at: "2026-12-24T00:26:00Z".into(),
            accepted: true,
            http: Some(200),
            ms: 100,
            kind: None,
            transport: Some("responses".into()),
        });
        deep.math.push(MathResult {
            model: "c".into(),
            at: "2026-12-24T00:27:00Z".into(),
            task: "math-2026-i-14".into(),
            correct: true,
            answered: true,
            ms: 200,
            kind: None,
        });
        let third = merge_partial(
            SiteSnapshot {
                status: second.status.into(),
                models: second.models.into(),
                deep: second.deep.into(),
                history: second.history,
            },
            &deep,
        );
        assert!(!third.models.models["c"].new);
        assert!(!third.status.new_models.contains(&"c".to_string()));
        assert!(third.status.runs.deep.at.is_some());
        assert_eq!(third.status.runs.deep.tested, Some(1));
        assert_eq!(third.deep.lmfpd.len(), 1);
    }

    #[test]
    fn forbidden_stops_sweep_and_does_not_blame_model() {
        let mut sweep = partial("fast");
        sweep.probes = vec![availability_probe(
            "a",
            "2026-12-24T00:00:01Z",
            false,
            Some(ErrorKind::Forbidden),
        )];
        let result = merge_partial(SiteSnapshot::default(), &sweep);
        assert_eq!(
            result.status.availability.stop_reason.as_deref(),
            Some("global_auth_failure")
        );
        assert_eq!(result.status.availability.checked_models, 0);
        assert_eq!(result.models.models["a"].status, ModelStatus::Unknown);
        assert!(result.models.models["a"].last_availability.is_none());
    }

    #[test]
    fn global_deep_failures_are_not_recorded_per_model() {
        let mut deep = partial("deep");
        deep.inventory = None;
        deep.finished_at = "2026-12-24T00:30:00Z".to_string();
        deep.lmfpd.push(LmfpdResult {
            model: "a".into(),
            at: "2026-12-24T00:25:00Z".into(),
            decision: None,
            prediction: None,
            probability: None,
            samples: 0,
            scored_samples: 0,
            ms: 10,
            inconclusive: true,
            error_kind: Some(ErrorKind::Auth),
        });
        deep.images.push(ImageResult {
            model: "a".into(),
            at: "2026-12-24T00:26:00Z".into(),
            accepted: false,
            http: Some(403),
            ms: 10,
            kind: Some(ErrorKind::Forbidden),
            transport: None,
        });
        deep.math.push(MathResult {
            model: "a".into(),
            at: "2026-12-24T00:27:00Z".into(),
            task: "math-2026-i-14".into(),
            correct: false,
            answered: false,
            ms: 10,
            kind: Some(ErrorKind::Maintenance),
        });
        let result = merge_partial(SiteSnapshot::default(), &deep);
        assert!(!result.models.models.contains_key("a"));
        assert!(result.deep.lmfpd.is_empty());
        assert!(result.deep.images.is_empty());
        assert!(result.deep.math.is_empty());
        assert_eq!(result.status.runs.deep.tested, Some(0));
    }

    #[test]
    fn new_model_stays_new_after_failed_math() {
        let first = merge_partial(SiteSnapshot::default(), &partial("fast"));
        let mut second_fast = partial("fast");
        second_fast.inventory = Some(vec!["a".into(), "b".into(), "c".into()]);
        second_fast.finished_at = "2026-12-24T00:15:00Z".to_string();
        let second = merge_partial(
            SiteSnapshot {
                status: first.status.into(),
                models: first.models.into(),
                deep: first.deep.into(),
                history: first.history,
            },
            &second_fast,
        );
        assert!(second.models.models["c"].new);

        let mut deep = partial("deep");
        deep.inventory = None;
        deep.new_models = vec!["c".into()];
        deep.finished_at = "2026-12-24T00:30:00Z".to_string();
        deep.lmfpd.push(LmfpdResult {
            model: "c".into(),
            at: "2026-12-24T00:25:00Z".into(),
            decision: Some("scored".into()),
            prediction: Some("c".into()),
            probability: Some(0.99),
            samples: 3,
            scored_samples: 3,
            ms: 1000,
            inconclusive: false,
            error_kind: None,
        });
        deep.images.push(ImageResult {
            model: "c".into(),
            at: "2026-12-24T00:26:00Z".into(),
            accepted: true,
            http: Some(200),
            ms: 100,
            kind: None,
            transport: Some("responses".into()),
        });
        deep.math.push(MathResult {
            model: "c".into(),
            at: "2026-12-24T00:27:00Z".into(),
            task: "math-2026-i-14".into(),
            correct: false,
            answered: false,
            ms: 200,
            kind: Some(ErrorKind::BadResponse),
        });
        let third = merge_partial(
            SiteSnapshot {
                status: second.status.into(),
                models: second.models.into(),
                deep: second.deep.into(),
                history: second.history,
            },
            &deep,
        );
        assert!(third.models.models["c"].new);
        assert!(third.status.new_models.contains(&"c".to_string()));
    }

    #[test]
    fn stale_partial_is_skipped_and_history_ids_are_backfilled() {
        let first = merge_partial(SiteSnapshot::default(), &partial("fast"));
        let mut stale = partial("fast");
        stale.finished_at = "2026-12-24T00:00:01Z".to_string();
        let result = merge_partial(
            SiteSnapshot {
                status: Some(first.status),
                models: Some(first.models),
                deep: Some(first.deep),
                history: first.history,
            },
            &stale,
        );
        assert!(result.skipped_stale);
        assert!(
            result
                .history
                .values()
                .flatten()
                .all(|event| event.id.is_some())
        );
    }

    fn history_event(ts: &str) -> HistoryEvent {
        HistoryEvent {
            ts: ts.to_string(),
            kind: "test".to_string(),
            model: None,
            status: None,
            detail: None,
            id: None,
        }
    }

    #[test]
    fn prune_history_keeps_recent_months() {
        let mut history = BTreeMap::new();
        for month in ["2025-01", "2025-12", "2026-01", "2026-02"] {
            history.insert(
                month.to_string(),
                vec![history_event(&format!("{month}-01T00:00:00Z"))],
            );
        }
        prune_history(&mut history, 2, "2026-02-15T00:00:00Z");
        assert_eq!(
            history.keys().map(String::as_str).collect::<Vec<_>>(),
            vec!["2026-01", "2026-02"]
        );
    }

    #[test]
    fn prune_history_zero_or_invalid_reference_keeps_all() {
        let mut history = BTreeMap::new();
        history.insert(
            "2025-01".to_string(),
            vec![history_event("2025-01-01T00:00:00Z")],
        );
        prune_history(&mut history, 0, "2026-02-15T00:00:00Z");
        assert_eq!(history.len(), 1);
        prune_history(&mut history, 1, "not-a-date");
        assert_eq!(history.len(), 1);
    }
}
