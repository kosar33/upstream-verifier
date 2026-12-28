/*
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
*/

(async () => {
  const providerPage = /\/providers\/[0-9a-f]{16}\/?$/.test(location.pathname);
  const fmt = (s) => {
    if (!s) return "—";
    const date = new Date(s);
    if (Number.isNaN(date.getTime())) return "—";
    return `${date.toLocaleString(undefined, { timeZone: "UTC" })} UTC`;
  };
  const cls = (s) => s === "ok" ? "ok" : (s === "unavailable" || s === "auth_failed" || s === "maintenance" ? "bad" : "warn");
  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
  const safeHref = (s) => {
    const value = String(s ?? "").replace(/[\u0000-\u001f\u007f]/g, "").trim();
    if (/^https:\/\//i.test(value)) return value;
    if (/^[a-z][a-z0-9+.-]*:/i.test(value) || value.startsWith("//")) return "#";
    return value || "#";
  };
  const norm = (s) => String(s ?? "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
  const ratingAlias = Object.assign(Object.create(null), {
    "hy4flash": "tencent hy4 flash",
    "hy4 flash": "tencent hy4 flash",
    "hy4": "tencent hy4",
    "command a plus": "command a"
  });
  const setHtml = (id, html) => {
    const element = document.getElementById(id);
    if (element) element.innerHTML = html;
  };
  const setText = (id, text) => {
    const element = document.getElementById(id);
    if (element) element.textContent = text;
  };
  const fetchJson = async (url) => {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return response.json();
  };
  const fetchText = async (url) => {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return response.text();
  };
  const load = async (label, loader) => {
    try {
      return { ok: true, value: await loader() };
    } catch (error) {
      return { ok: false, error: `${label}: ${error && error.message ? error.message : error}` };
    }
  };
  const errorCard = (message) => `<div class="card bad">${esc(message)}</div>`;
  const errorRow = (columns, message) => `<tr><td colspan="${columns}" class="bad small">${esc(message)}</td></tr>`;
  const formatLmfpd = (lmfpd, inDeepList) => {
    if (!lmfpd || typeof lmfpd !== "object") return inDeepList ? "pending" : "not in list";
    const prediction = String(lmfpd.prediction || "").trim();
    const probabilityValue = lmfpd.probability == null ? NaN : Number(lmfpd.probability);
    const probability = Number.isFinite(probabilityValue) ? probabilityValue.toFixed(3) : "";
    if (prediction) {
      const details = [];
      if (probability) details.push(probability);
      if (lmfpd.inconclusive) details.push("partial");
      return details.length ? `${prediction} (${details.join(", ")})` : prediction;
    }
    if (lmfpd.decision) return String(lmfpd.decision);
    if (lmfpd.kind) return `no prediction (${lmfpd.kind})`;
    return lmfpd.inconclusive ? "no result" : "—";
  };
  const formatImage = (image, inDeepList) => {
    if (!image || typeof image !== "object") return inDeepList ? "pending" : "not in list";
    if (typeof image.accepted === "boolean") {
      return image.accepted ? "accepted" : (image.kind || "rejected");
    }
    return image.kind || "—";
  };
  const formatMath = (referenceMath) => {
    if (!referenceMath || typeof referenceMath !== "object" || !Object.keys(referenceMath).length) {
      return "not in list";
    }
    return Object.entries(referenceMath).map(([task, rawResult]) => {
      const result = rawResult && typeof rawResult === "object" ? rawResult : {};
      return `${task}: ${result.correct ? "correct" : (result.answered ? "incorrect" : "unanswered")}`;
    }).join("; ");
  };

  const renderStatus = (result) => {
    if (!result.ok) {
      setHtml("summary", errorCard(`Could not load status.json: ${result.error}`));
      setHtml("runs", errorCard(`Could not load status.json: ${result.error}`));
      setText("meta", "Status data is unavailable.");
      setText("sweep", "Availability sweep data is unavailable.");
      return;
    }
    const status = result.value && typeof result.value === "object" ? result.value : {};
    const api = status.api && typeof status.api === "object" ? status.api : {};
    const summary = status.summary && typeof status.summary === "object" ? status.summary : {};
    const availability = status.availability && typeof status.availability === "object" ? status.availability : null;
    const coverageValue = availability ? Number(availability.coverage) : NaN;
    const coverage = Number.isFinite(coverageValue)
      ? `${Math.round(coverageValue * 100)}%`
      : "—";
    const checked = availability && availability.listed_models != null
      ? `${availability.checked_models ?? 0}/${availability.listed_models}`
      : "—";
    const cards = [
      ["API", api.status ?? "—", cls(api.status)],
      ["active", summary.active ?? "—", ""],
      ["ok", summary.ok ?? "—", "ok"],
      ["degraded", summary.degraded ?? "—", "warn"],
      ["unavailable", summary.unavailable ?? "—", "bad"],
      ["new", summary.new ?? "—", "warn"],
      ["total", summary.total ?? "—", ""],
      ["availability", checked, availability && availability.complete ? "ok" : "warn"],
      ["coverage", coverage, availability && availability.complete ? "ok" : "warn"],
      ["complete", availability ? (availability.complete ? "yes" : "no") : "—", availability && availability.complete ? "ok" : "warn"]
    ];
    setHtml("summary", cards.map(([key, value, className]) =>
      `<div class="card"><div class="k">${esc(key)}</div><div class="v ${className}">${esc(value)}</div></div>`).join(""));
    const runs = status.runs && typeof status.runs === "object" ? status.runs : {};
    const runCards = [["fast", runs.fast], ["deep", runs.deep], ["math", runs.math], ["heavy", runs.heavy]].map(([name, run]) => {
      const at = run && run.at ? fmt(run.at) : "—";
      const duration = run && run.duration_ms != null ? `${Math.round(run.duration_ms / 1000)}s` : "—";
      const tested = run && run.tested != null ? run.tested : "—";
      return `<div class="card"><div class="k">${esc(name)} last run</div><div class="v">${esc(at)}</div><div class="small muted">tested ${esc(tested)} · ${esc(duration)}</div></div>`;
    });
    setHtml("runs", runCards.join(""));
    setText("meta",
      `updated ${fmt(status.updated_at)} · API checked ${fmt(api.checked_at)} · models count ${api.models_count ?? "—"}${status.provider_id ? ` · provider ${status.provider_id}` : ""}`);
    if (!availability) {
      setText("sweep", "No availability sweep data yet.");
    } else if (availability.complete) {
      setText("sweep", `Last availability sweep: complete (${checked}), ${fmt(availability.started_at)} – ${fmt(availability.finished_at)}.`);
    } else {
      setText("sweep", `Last availability sweep: incomplete (${checked}, ${coverage}), ${fmt(availability.started_at)} – ${fmt(availability.finished_at)}${availability.stop_reason ? `; stopped: ${availability.stop_reason}` : ""}. Previous per-model results were preserved.`);
    }
  };

  const renderModels = (result) => {
    if (!result.ok) {
      setHtml("models", errorRow(6, `Could not load models.json: ${result.error}`));
      return;
    }
    const models = result.value && typeof result.value === "object" ? result.value : {};
    const entries = Object.entries(models.models || {});
    entries.sort(([idA, rawA], [idB, rawB]) => {
      const removedA = rawA && rawA.status === "removed" ? 1 : 0;
      const removedB = rawB && rawB.status === "removed" ? 1 : 0;
      if (removedA !== removedB) return removedA - removedB;
      return idA < idB ? -1 : idA > idB ? 1 : 0;
    });
    const rows = entries.map(([id, raw]) => {
      const model = raw && typeof raw === "object" ? raw : {};
      const probe = model.last_availability && typeof model.last_availability === "object" ? model.last_availability : null;
      const sm = probe ? (probe.ok ? (probe.correct === false ? "ok (wrong math)" : "ok") : (probe.kind || "error")) : "—";
      const smFreshness = probe && probe.at ? ` <span class="muted small">${esc(fmt(probe.at))}</span>` : "";
      const image = model.last_image && typeof model.last_image === "object" ? model.last_image : null;
      const inDeepList = Boolean(model.new && model.status !== "unavailable" && model.status !== "removed")
        || Boolean(probe && probe.ok);
      const im = formatImage(image, inDeepList);
      const lmfpd = model.last_lmfpd && typeof model.last_lmfpd === "object" ? model.last_lmfpd : null;
      const fp = formatLmfpd(lmfpd, inDeepList);
      const referenceMath = model.reference_math && typeof model.reference_math === "object" ? model.reference_math : null;
      const rm = formatMath(referenceMath);
      return `<tr><td><code>${esc(id)}</code>${model.new ? ' <span class="warn small">new</span>' : ""}</td>
        <td class="${cls(model.status)}">${esc(model.status ?? "—")}</td><td>${esc(sm)}${smFreshness}</td><td>${esc(im)}</td><td>${esc(fp)}</td><td>${esc(rm)}</td></tr>`;
    });
    setHtml("models", rows.join("") || '<tr><td colspan="6" class="muted">No models yet.</td></tr>');
  };

  const renderRating = (modelsResult, ratingsResult) => {
    const heading = document.getElementById("rating-heading");
    const note = document.getElementById("rating-note");
    const chart = document.getElementById("rating");
    if (!heading || !note || !chart) return;
    if (!ratingsResult.ok || !ratingsResult.value || !Array.isArray(ratingsResult.value.models) || !modelsResult.ok) {
      heading.hidden = true;
      note.hidden = true;
      chart.hidden = true;
      return;
    }
    const ratings = ratingsResult.value;
    const models = modelsResult.value && typeof modelsResult.value === "object" ? modelsResult.value : {};
    const byBase = new Map();
    for (const raw of ratings.models) {
      if (!raw || typeof raw !== "object") continue;
      const key = norm(raw.base_name);
      const score = Number(raw.score);
      if (!key || !Number.isFinite(score)) continue;
      const row = { ...raw, score };
      const previous = byBase.get(key);
      if (!previous || score > previous.score) byBase.set(key, row);
    }
    const grouped = new Map();
    let working = 0;
    let skipped = 0;
    for (const [id, raw] of Object.entries(models.models || {})) {
      const model = raw && typeof raw === "object" ? raw : {};
      if (model.status !== "ok") continue;
      working += 1;
      const lmfpd = model.last_lmfpd && typeof model.last_lmfpd === "object" ? model.last_lmfpd : {};
      const prediction = String(lmfpd.prediction || "").trim().split("/").pop();
      if (!prediction) { skipped += 1; continue; }
      const key = norm(prediction);
      const aa = byBase.get(ratingAlias[key] || key);
      if (!aa) { skipped += 1; continue; }
      const entry = grouped.get(aa.slug || key) || { aa, predictions: new Set(), modelIds: new Set(), partial: false };
      entry.predictions.add(prediction);
      entry.modelIds.add(id);
      entry.partial = entry.partial || Boolean(lmfpd.inconclusive);
      grouped.set(aa.slug || key, entry);
    }
    const entries = [...grouped.values()].sort((a, b) =>
      b.aa.score - a.aa.score || String(a.aa.base_name ?? a.aa.name ?? "").localeCompare(String(b.aa.base_name ?? b.aa.name ?? "")));
    heading.hidden = false;
    note.hidden = false;
    chart.hidden = false;
    note.innerHTML = `${esc(ratings.index || "Artificial Analysis Intelligence Index")} mapped by the LMFPD-recognized model, not by the provider model id. Only working models with a recognized name and an Artificial Analysis match are shown. Snapshot ${esc(fmt(ratings.fetched_at))}; ${esc(skipped)} of ${esc(working)} working model(s) not mapped. <a href="${esc(safeHref(ratings.source || "https://artificialanalysis.ai/leaderboards/models"))}">Artificial Analysis</a>`;
    chart.innerHTML = entries.length ? entries.map(entry => {
      const names = [...entry.predictions].sort();
      const ids = [...entry.modelIds].sort();
      const count = entry.modelIds.size > 1 ? ` <span class="muted small">×${entry.modelIds.size}</span>` : "";
      const partial = entry.partial ? ' <span class="warn small">partial</span>' : "";
      const aaName = entry.aa.name ?? entry.aa.base_name ?? "";
      const tip = `recognized: ${names.join(", ")}\nmodel ids: ${ids.join(", ")}\nAA: ${aaName} (${entry.aa.score})`;
      const width = Math.max(0, Math.min(100, Number(entry.aa.score) || 0));
      return `<div class="bar-row" title="${esc(tip)}"><div class="bar-name">${esc(entry.aa.base_name ?? entry.aa.name ?? "")}${count}${partial}</div><div class="bar-track"><progress class="bar-fill" max="100" value="${width}" aria-label="${esc(aaName)} score"></progress></div><div class="bar-score">${esc(entry.aa.score)}</div></div>`;
    }).join("") : '<div class="muted">No working model with a recognized name and an Artificial Analysis match yet.</div>';
  };

  const renderProviders = (result) => {
    const heading = document.getElementById("providers-heading");
    const note = document.getElementById("providers-note");
    const container = document.getElementById("providers");
    if (!heading || !note || !container) return;
    if (providerPage) {
      heading.hidden = true;
      note.hidden = true;
      container.innerHTML = "";
      return;
    }
    if (!result.ok) {
      heading.hidden = false;
      note.hidden = false;
      container.innerHTML = `<span class="bad small">Could not load providers.json: ${esc(result.error)}</span>`;
      return;
    }
    const providers = result.value && typeof result.value === "object" ? result.value : {};
    if (!Array.isArray(providers.providers) || !providers.providers.length) {
      heading.hidden = true;
      note.hidden = true;
      container.innerHTML = "";
      return;
    }
    heading.hidden = false;
    note.hidden = false;
    container.innerHTML = providers.providers.map(raw => {
      const provider = raw && typeof raw === "object" ? raw : {};
      const availability = provider.availability && typeof provider.availability === "object" ? provider.availability : {};
      const coverageValue = Number(availability.coverage);
      const coverage = Number.isFinite(coverageValue) ? `${Math.round(coverageValue * 100)}%` : "—";
      return `<a href="${esc(safeHref(provider.path))}"><code>${esc(provider.id)}</code> · ${esc(provider.api_status ?? "—")} · ${esc(coverage)}</a>`;
    }).join("");
  };

  const renderEvents = async (indexResult) => {
    if (!indexResult.ok) {
      setHtml("events", errorRow(4, `Could not load history index: ${indexResult.error}`));
      return;
    }
    const months = Array.isArray(indexResult.value)
      ? indexResult.value.filter(month => /^\d{4}-\d{2}$/.test(String(month))).slice().sort().reverse().slice(0, 3)
      : [];
    const results = await Promise.all(months.map(month =>
      load(`history ${month}`, () => fetchText(`v1/history/${month}.jsonl`))));
    const failed = results.filter(result => !result.ok);
    const texts = results.filter(result => result.ok).map(result => result.value);
    const events = texts.join("\n").split("\n").filter(Boolean).map(line => {
      try {
        const value = JSON.parse(line);
        return value && typeof value === "object" ? value : null;
      } catch {
        return null;
      }
    }).filter(Boolean);
    events.sort((a, b) => String(b.ts || "").localeCompare(String(a.ts || "")));
    const rows = events.slice(0, 40).map(event => {
      let status = event.status || "—";
      if (event.kind === "lmfpd") {
        const detail = event.detail && typeof event.detail === "object" ? event.detail : {};
        const prediction = String(detail.prediction || "").trim();
        if (prediction) {
          status = `${prediction}${event.status === "inconclusive" ? " (partial)" : ""}`;
        } else if (detail.decision) {
          status = String(detail.decision);
        } else if (detail.error_kind) {
          status = `no prediction (${detail.error_kind})`;
        } else if (event.status === "inconclusive") {
          status = "no result";
        }
      }
      return `<tr><td class="small">${esc(event.ts || "—")}</td><td><code>${esc(event.kind || "—")}</code></td><td><code>${esc(event.model || "—")}</code></td><td>${esc(status)}</td></tr>`;
    }).join("");
    const failureRow = failed.length
      ? errorRow(4, `Could not load ${failed.map(result => result.error).join("; ")}`)
      : "";
    setHtml("events", failureRow + rows || '<tr><td colspan="4" class="muted">No events yet.</td></tr>');
  };

  const [statusResult, modelsResult, indexResult, ratingsResult, providersResult] = await Promise.all([
    load("status", () => fetchJson("v1/status.json")),
    load("models", () => fetchJson("v1/models.json")),
    load("history index", () => fetchJson("v1/history/index.json")),
    load("ratings", () => fetchJson(providerPage ? "../../v1/aa_ratings.json" : "v1/aa_ratings.json")),
    providerPage ? Promise.resolve({ ok: true, value: null }) : load("providers", () => fetchJson("v1/providers.json"))
  ]);
  renderStatus(statusResult);
  renderModels(modelsResult);
  renderRating(modelsResult, ratingsResult);
  renderProviders(providersResult);
  await renderEvents(indexResult);
})();
