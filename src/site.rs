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

use anyhow::{Context, Result, anyhow, bail};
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

pub fn load_site(site_url: Option<&str>) -> Result<SiteSnapshot> {
    load_site_at(site_url)
}

pub fn load_site_for_provider(
    site_url: Option<&str>,
    provider_id: Option<&str>,
    default: bool,
) -> Result<SiteSnapshot> {
    if default || provider_id.is_none() {
        return load_site(site_url);
    }
    let Some(base) = site_url
        .map(|s| s.trim_end_matches('/'))
        .filter(|s| !s.is_empty())
    else {
        return Ok(SiteSnapshot::default());
    };
    let provider_base = format!("{base}/providers/{}", provider_id.unwrap_or_default());
    load_site_at(Some(&provider_base))
}

fn load_site_at(site_url: Option<&str>) -> Result<SiteSnapshot> {
    let Some(base) = site_url.map(|s| s.trim_end_matches('/')) else {
        return Ok(SiteSnapshot::default());
    };
    if base.is_empty() {
        return Ok(SiteSnapshot::default());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let status = fetch_json::<StatusDoc>(&agent, &format!("{base}/v1/status.json"))?;
    let models = fetch_json::<ModelsDoc>(&agent, &format!("{base}/v1/models.json"))?;
    if status.is_none() && models.is_none() {
        return Ok(SiteSnapshot::default());
    }
    if status.is_none() || models.is_none() {
        bail!(
            "incomplete site snapshot at {base}: status_present={} models_present={}",
            status.is_some(),
            models.is_some()
        );
    }
    let deep = fetch_json::<DeepDoc>(&agent, &format!("{base}/v1/deep.json"))?;
    let index: Vec<String> =
        fetch_json(&agent, &format!("{base}/v1/history/index.json"))?.unwrap_or_default();
    let mut history = BTreeMap::new();
    for month in index {
        if !is_month_key(&month) {
            bail!("invalid history month key in {base}: {month:?}");
        }
        let text = fetch_text(&agent, &format!("{base}/v1/history/{month}.jsonl"))?
            .ok_or_else(|| anyhow!("history month {month} is listed in index but missing"))?;
        let mut events = Vec::new();
        for (line_number, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let event = serde_json::from_str::<HistoryEvent>(line)
                .with_context(|| format!("invalid history event {month}:{}", line_number + 1))?;
            events.push(event);
        }
        history.insert(month, events);
    }
    Ok(SiteSnapshot {
        status,
        models,
        deep,
        history,
    })
}

pub fn load_providers(site_url: Option<&str>) -> Result<ProvidersDoc> {
    let Some(base) = site_url
        .map(|s| s.trim_end_matches('/'))
        .filter(|s| !s.is_empty())
    else {
        return Ok(ProvidersDoc::default());
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    Ok(fetch_json(&agent, &format!("{base}/v1/providers.json"))?.unwrap_or_default())
}

pub fn load_providers_from_dir(out_dir: &Path) -> Result<ProvidersDoc> {
    let path = out_dir.join("v1/providers.json");
    match fs::read(&path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).with_context(|| format!("invalid {}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(ProvidersDoc::default()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<Option<String>> {
    match agent
        .get(url)
        .set("Accept", "application/json")
        .set("User-Agent", "upstream-verifier/0.1")
        .call()
    {
        Ok(response) => response
            .into_string()
            .map(Some)
            .with_context(|| format!("cannot read response body from {url}")),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(ureq::Error::Status(code, _)) => bail!("GET {url} returned HTTP {code}"),
        Err(ureq::Error::Transport(error)) => Err(anyhow!("GET {url} failed: {error}")),
    }
}

fn fetch_json<T: DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Result<Option<T>> {
    let Some(text) = fetch_text(agent, url)? else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .with_context(|| format!("invalid JSON from {url}"))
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
        write_atomic(
            &v1.join("history").join(format!("{month}.jsonl")),
            text.as_bytes(),
        )
        .with_context(|| format!("cannot write history month {month}"))?;
    }
    for entry in fs::read_dir(v1.join("history"))
        .with_context(|| format!("cannot read {}", v1.join("history").display()))?
    {
        let entry = entry?;
        let path = entry.path();
        let Some(month) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".jsonl"))
        else {
            continue;
        };
        if !history.contains_key(month) {
            fs::remove_file(&path)
                .with_context(|| format!("cannot remove stale history month {}", path.display()))?;
        }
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
    write_atomic(path, &bytes)
}

pub fn write_text_atomic(path: &Path, text: &str) -> Result<()> {
    write_atomic(path, text.as_bytes())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("invalid output path {}", path.display()))?;
    let temp = path.with_file_name(format!(".{file_name}.tmp"));
    fs::write(&temp, bytes).with_context(|| format!("cannot write {}", temp.display()))?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error).with_context(|| format!("cannot replace {}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;

    use super::*;

    fn serve(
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

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
    }

    #[test]
    fn missing_site_is_empty_but_server_error_is_fatal() {
        let routes = HashMap::from([
            ("/v1/status.json", (404, String::new())),
            ("/v1/models.json", (404, String::new())),
        ]);
        let (base, server) = serve(routes, 2);
        let snapshot = load_site_at(Some(&base)).unwrap();
        assert!(snapshot.status.is_none());
        assert!(snapshot.models.is_none());
        server.join().unwrap();

        let routes = HashMap::from([("/v1/status.json", (500, String::new()))]);
        let (base, server) = serve(routes, 1);
        assert!(load_site_at(Some(&base)).is_err());
        server.join().unwrap();
    }

    #[test]
    fn incomplete_site_snapshot_is_fatal() {
        let routes = HashMap::from([
            ("/v1/status.json", (200, json(&StatusDoc::default()))),
            ("/v1/models.json", (404, String::new())),
        ]);
        let (base, server) = serve(routes, 2);
        assert!(load_site_at(Some(&base)).is_err());
        server.join().unwrap();
    }

    #[test]
    fn malformed_history_is_fatal() {
        let routes = HashMap::from([
            ("/v1/status.json", (200, json(&StatusDoc::default()))),
            ("/v1/models.json", (200, json(&ModelsDoc::default()))),
            ("/v1/deep.json", (404, String::new())),
            (
                "/v1/history/index.json",
                (200, r#"["2026-12"]"#.to_string()),
            ),
            ("/v1/history/2026-12.jsonl", (200, "not-json\n".to_string())),
        ]);
        let (base, server) = serve(routes, 5);
        assert!(load_site_at(Some(&base)).is_err());
        server.join().unwrap();
    }

    #[test]
    fn valid_history_is_loaded() {
        let event = r#"{"ts":"2026-12-25T00:00:00Z","kind":"api_status"}"#;
        let routes = HashMap::from([
            ("/v1/status.json", (200, json(&StatusDoc::default()))),
            ("/v1/models.json", (200, json(&ModelsDoc::default()))),
            ("/v1/deep.json", (404, String::new())),
            (
                "/v1/history/index.json",
                (200, r#"["2026-12"]"#.to_string()),
            ),
            ("/v1/history/2026-12.jsonl", (200, format!("{event}\n"))),
        ]);
        let (base, server) = serve(routes, 5);
        let snapshot = load_site_at(Some(&base)).unwrap();
        assert_eq!(snapshot.history["2026-12"].len(), 1);
        server.join().unwrap();
    }

    #[test]
    fn providers_load_errors_are_fatal_but_missing_file_is_empty() {
        let routes = HashMap::from([("/v1/providers.json", (500, String::new()))]);
        let (base, server) = serve(routes, 1);
        assert!(load_providers(Some(&base)).is_err());
        server.join().unwrap();

        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-providers-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("v1")).unwrap();
        assert!(load_providers_from_dir(&root).unwrap().providers.is_empty());
        fs::write(root.join("v1/providers.json"), b"not-json").unwrap();
        assert!(load_providers_from_dir(&root).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_site_replaces_files_atomically_and_removes_stale_months() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-write-site-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let event = |ts: &str| HistoryEvent {
            ts: ts.to_string(),
            kind: "api_status".to_string(),
            model: None,
            status: None,
            detail: None,
            id: None,
        };
        let mut history = BTreeMap::new();
        history.insert("2026-01".to_string(), vec![event("2026-01-01T00:00:00Z")]);
        write_site(
            &root,
            &StatusDoc::default(),
            &ModelsDoc::default(),
            &DeepDoc::default(),
            &history,
        )
        .unwrap();
        assert!(root.join("v1/history/2026-01.jsonl").exists());

        let mut history = BTreeMap::new();
        history.insert("2026-02".to_string(), vec![event("2026-02-01T00:00:00Z")]);
        write_site(
            &root,
            &StatusDoc::default(),
            &ModelsDoc::default(),
            &DeepDoc::default(),
            &history,
        )
        .unwrap();
        assert!(!root.join("v1/history/2026-01.jsonl").exists());
        assert!(root.join("v1/history/2026-02.jsonl").exists());
        assert!(fs::read_dir(root.join("v1")).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        }));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_atomic_removes_temp_file_when_rename_fails() {
        let root = std::env::temp_dir().join(format!(
            "upstream-verifier-write-atomic-fail-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let target = root.join("target");
        fs::create_dir_all(&target).unwrap();
        assert!(write_atomic(&target, b"x").is_err());
        assert!(!root.join(".target.tmp").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
