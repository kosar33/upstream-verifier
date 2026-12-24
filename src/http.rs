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

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::scenario::{ErrorKind, Transport, classify_http};

#[derive(Clone, Debug)]
pub struct CallError {
    pub http: Option<u16>,
    pub ms: u64,
    pub kind: ErrorKind,
}

#[derive(Clone, Debug)]
pub struct ModelList {
    pub models: Vec<String>,
    pub ms: u64,
    pub http: u16,
}

#[derive(Clone, Debug)]
pub struct ProbeResponse {
    pub http: u16,
    pub ms: u64,
    pub transport: Transport,
    pub text: String,
    pub response_model: Option<String>,
    pub finish_reason: Option<String>,
    pub status: Option<String>,
    pub usage: Option<Value>,
}

pub struct ApiClient {
    base_url: String,
    api_key: String,
    agent: ureq::Agent,
    preferred_transport: Transport,
}

impl ApiClient {
    pub fn new(
        base_url: String,
        api_key: String,
        timeout: Duration,
        preferred_transport: Transport,
    ) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout(timeout)
            .build();
        Self {
            base_url,
            api_key,
            agent,
            preferred_transport,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn auth(&self, request: ureq::Request) -> ureq::Request {
        request
            .set("Authorization", &format!("Bearer {}", self.api_key))
            .set("Accept", "application/json")
            .set("User-Agent", "upstream-verifier/0.1")
    }

    pub fn get_models(&self) -> Result<ModelList, CallError> {
        let start = Instant::now();
        let request = self.auth(self.agent.get(&self.url("/models")));
        match request.call() {
            Ok(response) => {
                let status = response.status();
                let body = response.into_string().unwrap_or_default();
                let ms = start.elapsed().as_millis() as u64;
                let value: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(CallError {
                            http: Some(status),
                            ms,
                            kind: ErrorKind::BadResponse,
                        });
                    }
                };
                let models = parse_model_list(&value);
                if models.is_empty() {
                    return Err(CallError {
                        http: Some(status),
                        ms,
                        kind: ErrorKind::BadResponse,
                    });
                }
                Ok(ModelList {
                    models,
                    ms,
                    http: status,
                })
            }
            Err(error) => Err(self.map_ureq_error(error, start)),
        }
    }

    pub fn probe_text(
        &self,
        model: &str,
        prompt: &str,
        max_tokens: u32,
    ) -> Result<ProbeResponse, CallError> {
        self.probe(model, prompt, None, max_tokens)
    }

    pub fn probe_image(
        &self,
        model: &str,
        prompt: &str,
        image_data_url: &str,
        max_tokens: u32,
    ) -> Result<ProbeResponse, CallError> {
        self.probe(model, prompt, Some(image_data_url), max_tokens)
    }

    fn probe(
        &self,
        model: &str,
        prompt: &str,
        image_data_url: Option<&str>,
        max_tokens: u32,
    ) -> Result<ProbeResponse, CallError> {
        let first = if self.preferred_transport == Transport::ChatCompletions {
            Transport::ChatCompletions
        } else {
            Transport::Responses
        };
        let first_result = self.probe_with(first, model, prompt, image_data_url, max_tokens);
        let should_fallback = matches!(
            &first_result,
            Err(CallError {
                kind: ErrorKind::NotFound
                    | ErrorKind::Unsupported
                    | ErrorKind::InvalidRequest
                    | ErrorKind::NoChannel,
                ..
            })
        ) && first == Transport::Responses;
        if should_fallback {
            match self.probe_with(
                Transport::ChatCompletions,
                model,
                prompt,
                image_data_url,
                max_tokens,
            ) {
                Ok(response) => Ok(response),
                Err(second) => {
                    // Keep the first error only when the second did not get a
                    // more informative HTTP status.
                    if second.http.is_none() && first_result.is_err() {
                        first_result
                    } else {
                        Err(second)
                    }
                }
            }
        } else {
            first_result
        }
    }

    fn probe_with(
        &self,
        transport: Transport,
        model: &str,
        prompt: &str,
        image_data_url: Option<&str>,
        max_tokens: u32,
    ) -> Result<ProbeResponse, CallError> {
        let start = Instant::now();
        let (path, payload) = match transport {
            Transport::Responses => (
                "/responses",
                responses_payload(model, prompt, image_data_url, max_tokens),
            ),
            Transport::ChatCompletions => (
                "/chat/completions",
                chat_payload(model, prompt, image_data_url, max_tokens),
            ),
        };
        let request = self
            .auth(self.agent.post(&self.url(path)))
            .set("Content-Type", "application/json");
        match request.send_json(payload) {
            Ok(response) => {
                let status = response.status();
                let body = response.into_string().unwrap_or_default();
                let ms = start.elapsed().as_millis() as u64;
                let value: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(CallError {
                            http: Some(status),
                            ms,
                            kind: ErrorKind::BadResponse,
                        });
                    }
                };
                let parsed = match transport {
                    Transport::Responses => parse_responses(&value),
                    Transport::ChatCompletions => parse_chat(&value),
                };
                Ok(ProbeResponse {
                    http: status,
                    ms,
                    transport,
                    text: parsed.text,
                    response_model: string_field(&value, "model"),
                    finish_reason: parsed.finish_reason,
                    status: parsed.status,
                    usage: value.get("usage").cloned(),
                })
            }
            Err(error) => Err(self.map_ureq_error(error, start)),
        }
    }

    fn map_ureq_error(&self, error: ureq::Error, start: Instant) -> CallError {
        let ms = start.elapsed().as_millis() as u64;
        match error {
            ureq::Error::Status(status, response) => {
                let body = response.into_string().unwrap_or_default();
                let (code, message) = parse_error_body(&body);
                CallError {
                    http: Some(status),
                    ms,
                    kind: classify_http(status, code.as_deref(), message.as_deref()),
                }
            }
            ureq::Error::Transport(transport) => {
                let kind = if transport
                    .message()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .contains("timed out")
                {
                    ErrorKind::Timeout
                } else {
                    ErrorKind::Network
                };
                CallError {
                    http: None,
                    ms,
                    kind,
                }
            }
        }
    }
}

fn responses_payload(
    model: &str,
    prompt: &str,
    image_data_url: Option<&str>,
    max_tokens: u32,
) -> Value {
    let mut content = vec![json!({"type": "input_text", "text": prompt})];
    if let Some(url) = image_data_url {
        content.push(json!({"type": "input_image", "image_url": url}));
    }
    json!({
        "model": model,
        "input": [{"role": "user", "content": content}],
        "max_output_tokens": max_tokens,
        "store": false
    })
}

fn chat_payload(model: &str, prompt: &str, image_data_url: Option<&str>, max_tokens: u32) -> Value {
    let content = if let Some(url) = image_data_url {
        json!([
            {"type": "text", "text": prompt},
            {"type": "image_url", "image_url": {"url": url}}
        ])
    } else {
        json!(prompt)
    };
    json!({
        "model": model,
        "messages": [{"role": "user", "content": content}],
        "max_tokens": max_tokens,
        "store": false
    })
}

struct ParsedResponse {
    text: String,
    finish_reason: Option<String>,
    status: Option<String>,
}

fn parse_responses(value: &Value) -> ParsedResponse {
    let mut parts = Vec::new();
    if let Some(text) = value.get("output_text").and_then(Value::as_str) {
        if !text.is_empty() {
            parts.push(text.to_string());
        }
    }
    if parts.is_empty() {
        if let Some(output) = value.get("output").and_then(Value::as_array) {
            for item in output {
                if item.get("type").and_then(Value::as_str) == Some("output_text") {
                    if let Some(text) = item.get("text").and_then(Value::as_str) {
                        parts.push(text.to_string());
                    }
                }
                if item.get("type").and_then(Value::as_str) == Some("message") {
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for block in content {
                            if block.get("type").and_then(Value::as_str) == Some("output_text") {
                                if let Some(text) = block.get("text").and_then(Value::as_str) {
                                    parts.push(text.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    ParsedResponse {
        text: parts.join("\n"),
        finish_reason: value
            .get("incomplete_details")
            .and_then(|v| v.get("reason"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| string_field(value, "status")),
        status: string_field(value, "status"),
    }
}

fn parse_chat(value: &Value) -> ParsedResponse {
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first());
    let text = choice
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .map(|content| {
            if let Some(s) = content.as_str() {
                s.to_string()
            } else if let Some(a) = content.as_array() {
                a.iter()
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("")
            } else {
                String::new()
            }
        })
        .unwrap_or_default();
    ParsedResponse {
        text,
        finish_reason: choice
            .and_then(|c| c.get("finish_reason"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        status: None,
    }
}

fn parse_model_list(value: &Value) -> Vec<String> {
    let mut ids: Vec<String> = value
        .get("data")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("id").and_then(Value::as_str))
                .filter(|id| !id.is_empty())
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    ids
}

fn parse_error_body(body: &str) -> (Option<String>, Option<String>) {
    let value: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return (None, Some(body.chars().take(500).collect())),
    };
    let error = value.get("error").unwrap_or(&value);
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    (code, message)
}

fn string_field(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}
