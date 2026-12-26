#!/usr/bin/env node
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
// Minimal DOM/fetch harness for the static dashboard script.
import fs from "node:fs";
import vm from "node:vm";

const html = fs.readFileSync(new URL("../site-static/index.html", import.meta.url), "utf8");
const start = html.indexOf("<script>");
const end = html.indexOf("</script>");
if (start < 0 || end < 0) throw new Error("dashboard script not found");
const script = html.slice(start + "<script>".length, end);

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
