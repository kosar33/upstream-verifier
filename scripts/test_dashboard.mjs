#!/usr/bin/env node
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
// Minimal DOM/fetch harness for the static dashboard script.
import fs from "node:fs";
import vm from "node:vm";

const html = fs.readFileSync(new URL("../site-static/index.html", import.meta.url), "utf8");
if (html.includes("<style") || html.includes("<script>")) {
  throw new Error("dashboard must not contain inline style or script blocks");
}
if (html.includes("'unsafe-inline'")) {
  throw new Error("dashboard CSP must not allow unsafe-inline");
}
if (!html.includes('href="app.css"') || !html.includes('src="app.js"')) {
  throw new Error("dashboard must load external app.css and app.js");
}
const script = fs.readFileSync(new URL("../site-static/app.js", import.meta.url), "utf8");

async function run({ pathname = "/", responses }) {
  const elements = {};
  const calls = [];
  const getElement = (id) => {
    if (!elements[id]) elements[id] = { id, innerHTML: "", textContent: "", hidden: false };
    return elements[id];
  };
  const fetch = async (url) => {
    calls.push(url);
    const spec = responses[url];
    if (!spec) {
      return {
        ok: false,
        status: 404,
        json: async () => { throw new Error("404"); },
        text: async () => "",
      };
    }
    return {
      ok: spec.status >= 200 && spec.status < 300,
      status: spec.status,
      json: async () => JSON.parse(spec.body),
      text: async () => spec.body,
    };
  };
  const context = {
    document: { getElementById: getElement },
    location: { pathname },
    fetch,
    console,
    Promise, Set, Map, Object, String, Number, Math, Date, JSON, Array, Boolean, Error,
  };
  vm.createContext(context);
  vm.runInContext(script, context);
  await new Promise((resolve) => setTimeout(resolve, 50));
  return { elements, calls };
}

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

const status500 = await run({
  responses: {
    "v1/status.json": { status: 500, body: "{}" },
    "v1/models.json": {
      status: 200,
      body: JSON.stringify({
        models: {
          foo: { status: "ok", last_availability: { ok: true, at: "2026-12-25T00:00:00Z" } },
        },
      }),
    },
    "v1/history/index.json": { status: 200, body: "[]" },
    "v1/aa_ratings.json": { status: 404, body: "{}" },
    "v1/providers.json": { status: 200, body: '{"providers":[]}' },
  },
});
assert(status500.elements.summary.innerHTML.includes("Could not load status.json"), "status error not shown");
assert(status500.elements.models.innerHTML.includes("foo"), "models not rendered after status failure");
assert(status500.elements.events.innerHTML.includes("No events yet"), "events not rendered");

const partial = await run({
  responses: {
    "v1/status.json": { status: 200, body: "{}" },
    "v1/models.json": { status: 200, body: '{"models":null}' },
    "v1/history/index.json": { status: 200, body: "[]" },
    "v1/aa_ratings.json": { status: 404, body: "{}" },
    "v1/providers.json": { status: 200, body: '{"providers":[]}' },
  },
});
assert(partial.elements.sweep.textContent.includes("No availability sweep data"), "missing sweep state");
assert(partial.elements.models.innerHTML.includes("No models yet"), "models null not handled");
assert(!partial.elements.runs.innerHTML.includes("never"), "false never state");

const rating = await run({
  responses: {
    "v1/status.json": { status: 200, body: "{}" },
    "v1/models.json": {
      status: 200,
      body: JSON.stringify({
        models: {
          foo: {
            status: "ok",
            last_lmfpd: { prediction: "foo", probability: 0.9, inconclusive: false },
          },
        },
      }),
    },
    "v1/history/index.json": { status: 200, body: "[]" },
    "v1/aa_ratings.json": {
      status: 200,
      body: JSON.stringify({
        index: "AA",
        fetched_at: "2026-12-25T00:00:00Z",
        models: [{ name: "Foo", base_name: "Foo", score: 50, slug: "foo" }],
      }),
    },
    "v1/providers.json": { status: 200, body: '{"providers":[]}' },
  },
});
assert(rating.elements.rating.innerHTML.includes("<progress"), "rating bar is not a progress element");
assert(!rating.elements.rating.innerHTML.includes("style="), "rating bar uses inline style");
assert(rating.elements.models.innerHTML.includes("foo (0.900)"), "scored LMFPD prediction not shown");

const lmfpd = await run({
  responses: {
    "v1/status.json": { status: 200, body: "{}" },
    "v1/models.json": {
      status: 200,
      body: JSON.stringify({
        models: {
          partial: {
            status: "ok",
            last_lmfpd: { prediction: "foo", probability: null, inconclusive: true, decision: "partial" },
          },
          failed: {
            status: "ok",
            last_lmfpd: { prediction: null, probability: null, inconclusive: true, decision: null, kind: "timeout" },
          },
          decision: {
            status: "ok",
            last_lmfpd: { prediction: null, probability: null, inconclusive: true, decision: "unscorable" },
          },
          empty: {
            status: "ok",
            last_lmfpd: { prediction: null, probability: null, inconclusive: true },
          },
          removed: { status: "removed" },
          pending: { status: "ok", new: true },
        },
      }),
    },
    "v1/history/index.json": { status: 200, body: '["2026-12"]' },
    "v1/history/2026-12.jsonl": {
      status: 200,
      body: [
        JSON.stringify({
          ts: "2026-12-26T00:00:00Z",
          kind: "lmfpd",
          model: "partial",
          status: "inconclusive",
          detail: { prediction: "foo", error_kind: null },
        }),
        JSON.stringify({
          ts: "2026-12-26T00:00:01Z",
          kind: "lmfpd",
          model: "failed",
          status: "inconclusive",
          detail: { prediction: null, decision: null, error_kind: "timeout" },
        }),
        JSON.stringify({
          ts: "2026-12-26T00:00:02Z",
          kind: "lmfpd",
          model: "empty",
          status: "inconclusive",
          detail: {},
        }),
      ].join("\n"),
    },
    "v1/aa_ratings.json": { status: 404, body: "{}" },
    "v1/providers.json": { status: 200, body: '{"providers":[]}' },
  },
});
assert(lmfpd.elements.models.innerHTML.includes("foo (partial)"), "partial LMFPD prediction not shown");
assert(lmfpd.elements.models.innerHTML.includes("no prediction (timeout)"), "LMFPD error kind not shown");
assert(lmfpd.elements.models.innerHTML.includes("unscorable"), "LMFPD decision not shown");
assert(lmfpd.elements.models.innerHTML.includes("no result"), "empty LMFPD result not shown");
assert(lmfpd.elements.models.innerHTML.includes("not in list"), "missing model not marked as not in list");
assert(lmfpd.elements.models.innerHTML.includes("pending"), "new model not marked as pending");
assert(!lmfpd.elements.models.innerHTML.includes("inconclusive"), "models still show inconclusive");
assert(
  lmfpd.elements.models.innerHTML.indexOf("<code>partial</code>") <
    lmfpd.elements.models.innerHTML.indexOf("<code>removed</code>"),
  "removed models are not sorted after active models",
);
assert(lmfpd.elements.events.innerHTML.includes("foo (partial)"), "history partial prediction not shown");
assert(lmfpd.elements.events.innerHTML.includes("no prediction (timeout)"), "history error kind not shown");
assert(lmfpd.elements.events.innerHTML.includes("no result"), "history empty LMFPD result not shown");
assert(!lmfpd.elements.events.innerHTML.includes("inconclusive"), "history still shows inconclusive");

const provider = await run({
  pathname: "/providers/abcdef0123456789/",
  responses: {
    "v1/status.json": { status: 200, body: "{}" },
    "v1/models.json": { status: 200, body: '{"models":{}}' },
    "v1/history/index.json": { status: 200, body: "[]" },
    "../../v1/aa_ratings.json": { status: 404, body: "{}" },
  },
});
assert(!provider.calls.includes("v1/providers.json"), "provider page fetched providers.json");
assert(provider.calls.includes("../../v1/aa_ratings.json"), "provider page rating URL wrong");
assert(provider.elements["providers-heading"].hidden, "provider section not hidden");

const unsafe = await run({
  responses: {
    "v1/status.json": { status: 200, body: "{}" },
    "v1/models.json": { status: 200, body: '{"models":{}}' },
    "v1/history/index.json": { status: 200, body: "[]" },
    "v1/aa_ratings.json": { status: 404, body: "{}" },
    "v1/providers.json": {
      status: 200,
      body: JSON.stringify({
        providers: [{ id: "abcdef0123456789", path: "java\nscript:alert(1)", summary: {} }],
      }),
    },
  },
});
assert(!unsafe.elements.providers.innerHTML.includes("javascript:"), "unsafe provider href rendered");

console.log("dashboard harness ok");
