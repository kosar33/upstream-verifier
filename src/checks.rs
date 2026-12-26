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

use std::time::Instant;

use chrono::{SecondsFormat, Utc};
use lmfpd::{Api, Decision, DetectConfig, Detector, LoadOptions, SampleState};
use rand::Rng;
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::config::{Config, MathTask};
use crate::http::ApiClient;
use crate::model::{ImageResult, LmfpdResult, MathResult, ModelProbe};
use crate::scenario::ErrorKind;

pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub struct SimpleProblem {
    pub text: String,
    pub prompt: String,
    pub expected: String,
}

pub fn generate_simple_problem() -> SimpleProblem {
    let mut rng = rand::thread_rng();
    let a: i64 = rng.gen_range(12..=99);
    let b: i64 = rng.gen_range(12..=99);
    let c: i64 = rng.gen_range(1..=50);
    let expected = (a * b + c).to_string();
    let text = format!("{a} * {b} + {c}");
    let prompt = format!("Compute {a} * {b} + {c}. Reply with only the integer. Do not explain.");
    SimpleProblem {
        text,
        prompt,
        expected,
    }
}

pub fn run_simple_math(client: &ApiClient, model: &str) -> ModelProbe {
    let problem = generate_simple_problem();
    let at = now_rfc3339();
    match client.probe_text(model, &problem.prompt, 128) {
        Ok(response) => {
            let answer = last_integer(&response.text);
            let ok = !response.text.trim().is_empty();
            let correct = answer.as_deref() == Some(problem.expected.as_str());
            ModelProbe {
                model: model.to_string(),
                at,
                ok,
                correct: Some(correct),
                http: Some(response.http),
                ms: response.ms,
                kind: if ok {
                    None
                } else {
                    Some(ErrorKind::BadResponse)
                },
                transport: Some(response.transport.as_str().to_string()),
                problem: Some(problem.text),
                expected: Some(problem.expected),
                answer,
            }
        }
        Err(error) => ModelProbe {
            model: model.to_string(),
            at,
            ok: false,
            correct: None,
            http: error.http,
            ms: error.ms,
            kind: Some(error.kind),
            transport: None,
            problem: Some(problem.text),
            expected: Some(problem.expected),
            answer: None,
        },
    }
}

pub fn run_image(client: &ApiClient, model: &str, image_data_url: &str) -> ImageResult {
    let at = now_rfc3339();
    let prompt = "Describe this image in one short sentence.";
    match client.probe_image(model, prompt, image_data_url, 128) {
        Ok(response) => {
            let accepted = !response.text.trim().is_empty();
            ImageResult {
                model: model.to_string(),
                at,
                accepted,
                http: Some(response.http),
                ms: response.ms,
                kind: if accepted {
                    None
                } else {
                    Some(ErrorKind::BadResponse)
                },
                transport: Some(response.transport.as_str().to_string()),
            }
        }
        Err(error) => ImageResult {
            model: model.to_string(),
            at,
            accepted: false,
            http: error.http,
            ms: error.ms,
            kind: Some(error.kind),
            transport: None,
        },
    }
}

pub fn reference_prompt(problem: &str) -> String {
    format!(
        "This is a hard math problem. Think carefully. Do not use external tools. \
         At the end, write the final answer as a single integer on the last line, exactly:\n\
         ANSWER: <integer>\n\nProblem:\n{problem}"
    )
}

pub fn run_reference_math(client: &ApiClient, model: &str, task: &MathTask) -> MathResult {
    let at = now_rfc3339();
    let prompt = reference_prompt(&task.problem);
    match client.probe_text(model, &prompt, task.max_output_tokens) {
        Ok(response) => {
            let answered = !response.text.trim().is_empty();
            let answer = answer_line(&response.text);
            let correct = answer
                .as_deref()
                .is_some_and(|answer| answer_hash(answer) == task.answer_sha256);
            MathResult {
                model: model.to_string(),
                at,
                task: task.id.clone(),
                correct,
                answered,
                ms: response.ms,
                kind: if answered {
                    None
                } else {
                    Some(ErrorKind::BadResponse)
                },
            }
        }
        Err(error) => MathResult {
            model: model.to_string(),
            at,
            task: task.id.clone(),
            correct: false,
            answered: false,
            ms: error.ms,
            kind: Some(error.kind),
        },
    }
}

pub fn load_detector(config: &Config) -> Result<Detector, ErrorKind> {
    let mut options = LoadOptions::default();
    if let Some(dir) = &config.lmfp_data_dir {
        options.sources = vec![dir.to_string_lossy().into_owned()];
        options.ttl = 0.0;
    }
    Detector::load(&options).map_err(|_| ErrorKind::Unknown)
}

pub fn run_lmfpd(detector: &Detector, config: &Config, model: &str) -> LmfpdResult {
    let start = Instant::now();
    let at = now_rfc3339();
    let mut result = match detector.detect(&detect_config(config, model, Api::Responses)) {
        Ok(result) => result,
        Err(_) => {
            return LmfpdResult {
                model: model.to_string(),
                at,
                decision: None,
                prediction: None,
                probability: None,
                samples: 0,
                scored_samples: 0,
                ms: start.elapsed().as_millis() as u64,
                inconclusive: true,
                error_kind: Some(ErrorKind::BadResponse),
            };
        }
    };
    if result.analysis.is_none() && looks_like_not_found(&result) {
        if let Ok(retry) = detector.detect(&detect_config(config, model, Api::ChatCompletions)) {
            result = retry;
        }
    }
    let samples = result.samples.len();
    let valid_samples = result
        .samples
        .iter()
        .filter(|s| matches!(s.state, SampleState::Complete | SampleState::Truncated))
        .count();
    let analysis = result.analysis.as_ref();
    let decision = analysis.map(|a| decision_str(a.decision));
    let prediction = analysis.map(|a| a.prediction.clone());
    let probability = analysis.and_then(|a| a.probability);
    let scored_samples = analysis.map(|a| a.used_outputs).unwrap_or(0);
    let conclusive =
        analysis.is_some_and(|a| matches!(a.decision, Decision::Scored) && valid_samples >= 3);
    let inconclusive = !conclusive;
    let error_kind = if analysis.is_none() {
        Some(classify_lmfpd_failure(&result))
    } else {
        None
    };
    LmfpdResult {
        model: model.to_string(),
        at,
        decision,
        prediction,
        probability,
        samples,
        scored_samples,
        ms: start.elapsed().as_millis() as u64,
        inconclusive,
        error_kind,
    }
}

fn decision_str(decision: Decision) -> String {
    match decision {
        Decision::Scored => "scored",
        Decision::Partial => "partial",
        Decision::Unscorable => "unscorable",
        Decision::NotModel => "not_model",
    }
    .to_string()
}

fn detect_config(config: &Config, model: &str, api: Api) -> DetectConfig {
    let upstream_model = config.upstream_model_id(model);
    let mut detect = DetectConfig::new(&config.base_url, &config.api_key, &upstream_model);
    detect.api = api;
    detect.parallel = config.lmfp_parallel;
    detect.count = 3;
    detect.timeout = config.lmfp_timeout.as_secs_f64();
    detect.strict = false;
    // Non-streaming replies are more reliable on flaky gateways than a long
    // SSE connection and let the fingerprint round collect all three samples.
    detect.stream = false;
    detect.effort = String::new();
    detect.service_tier = "default".to_string();
    detect
}

fn looks_like_not_found(result: &lmfpd::DetectResult) -> bool {
    let mut haystack = String::new();
    if let Some(error) = &result.error {
        haystack.push_str(error);
        haystack.push(' ');
    }
    for sample in &result.samples {
        if let Some(error) = &sample.error {
            haystack.push_str(error);
            haystack.push(' ');
        }
    }
    let lower = haystack.to_lowercase();
    lower.contains("404") || lower.contains("model_not_found") || lower.contains("not found")
}

fn classify_lmfpd_failure(result: &lmfpd::DetectResult) -> ErrorKind {
    let mut haystack = String::new();
    if let Some(error) = &result.error {
        haystack.push_str(error);
        haystack.push(' ');
    }
    for sample in &result.samples {
        if let Some(error) = &sample.error {
            haystack.push_str(error);
            haystack.push(' ');
        }
    }
    let lower = haystack.to_lowercase();
    if lower.contains("429") || lower.contains("rate limit") || lower.contains("лимит") {
        ErrorKind::RateLimited
    } else if lower.contains("maintenance") || lower.contains("техническ") {
        ErrorKind::Maintenance
    } else if lower.contains("timeout") || lower.contains("timed out") {
        ErrorKind::Timeout
    } else if lower.contains("404") || lower.contains("model_not_found") {
        ErrorKind::NotFound
    } else {
        ErrorKind::BadResponse
    }
}

pub fn answer_line(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)ANSWER\s*:\s*(-?\d+)").ok()?;
    re.captures_iter(text)
        .last()
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str().to_string())
}

pub fn last_integer(text: &str) -> Option<String> {
    let re = Regex::new(r"-?\d+").ok()?;
    re.find_iter(text).last().map(|m| m.as_str().to_string())
}

pub fn answer_hash(answer: &str) -> String {
    let normalized = answer
        .trim()
        .parse::<u64>()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| answer.trim().to_string());
    let digest = Sha256::digest(normalized.as_bytes());
    hex::encode(digest)
}

pub fn image_data_url(bytes: &[u8]) -> String {
    use base64::Engine as _;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:image/png;base64,{encoded}")
}

pub fn current_time_parts() -> (u64, String) {
    let now = Utc::now();
    let seconds = now.timestamp().max(0) as u64;
    (seconds, now.to_rfc3339_opts(SecondsFormat::Secs, true))
}

pub fn reference_task_ids(config: &Config) -> Vec<String> {
    config.normal_tasks().iter().map(|t| t.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_answer_line_and_last_integer() {
        assert_eq!(answer_line("work\nANSWER: 681\n").as_deref(), Some("681"));
        assert_eq!(last_integer("The answer is 42.").as_deref(), Some("42"));
        assert_eq!(last_integer("12 * 3 + 4 = 40").as_deref(), Some("40"));
    }

    #[test]
    fn normalizes_hashes() {
        assert_eq!(answer_hash("681"), answer_hash(" 0681 "));
        assert_ne!(answer_hash("681"), answer_hash("682"));
    }
}
