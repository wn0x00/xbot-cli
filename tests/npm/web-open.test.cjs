"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const source = fs.readFileSync(path.join(__dirname, "../../src/web/assets/open-page.js"), "utf8");

function bridge({windows = [], manifestVersion = 3, queryError, createError} = {}) {
  const calls = [], runtime = {getManifest: () => ({manifest_version: manifestVersion})};
  const pending = {id: 41, url: "about:blank", pendingUrl: "https://example.com/", status: "loading"};
  const api = {
    runtime,
    windows: {
      getAll(query, callback) {
        calls.push(["windows.getAll", query]);
        if (queryError) runtime.lastError = {message: queryError};
        callback(windows);
        delete runtime.lastError;
      },
      create(options, callback) {
        calls.push(["windows.create", options]);
        if (createError) runtime.lastError = {message: createError};
        callback({tabs: [pending]});
        delete runtime.lastError;
      },
    },
    tabs: {
      create(options, callback) {
        calls.push(["tabs.create", options]);
        if (createError) runtime.lastError = {message: createError};
        callback(pending);
        delete runtime.lastError;
      },
    },
  };
  return {open: vm.runInNewContext("(" + source + ")", {chrome: api}), calls, pending};
}

test("tab creation helper creates the first normal window", async () => {
  const {open, calls, pending} = bridge();
  assert.equal(await open("https://example.com/"), pending);
  assert.deepEqual(calls.map(call => call[0]), ["windows.getAll", "windows.create"]);
  assert.equal(calls[1][1].url, "https://example.com/");
  assert.equal(calls[1][1].type, "normal");
});

test("open uses a focused normal window and preserves the URL as literal data", async () => {
  const {open, calls, pending} = bridge({windows: [{id: 5}, {id: 9, focused: true}]});
  const url = 'https://example.com/?q="中文"&x=`$()';
  assert.equal(await open(url), pending);
  assert.deepEqual(calls.map(call => call[0]), ["windows.getAll", "tabs.create"]);
  assert.equal(calls[1][1].windowId, 9);
  assert.equal(calls[1][1].url, url);
  assert.equal(calls[1][1].active, true);
});

test("open can create a tab when all existing normal windows are unfocused", async () => {
  const {open, calls} = bridge({windows: [{id: 7}]});
  await open("about:blank");
  assert.equal(calls[1][1].windowId, 7);
});

test("open preserves the extension's Manifest V3 incognito preference", async () => {
  const windows = [{id: 7, focused: true}, {id: 9, incognito: true}];
  for (const manifestVersion of [2, 3]) {
    const {open, calls} = bridge({windows, manifestVersion});
    await open("https://example.com/");
    assert.equal(calls[1][1].windowId, manifestVersion === 3 ? 9 : 7);
  }
});

test("window query failure does not create a tab or window", async () => {
  const {open, calls} = bridge({queryError: "cannot enumerate windows"});
  await assert.rejects(open("https://example.com/"), /cannot enumerate windows/);
  assert.deepEqual(calls.map(call => call[0]), ["windows.getAll"]);
});

for (const windows of [[], [{id: 5}]]) {
  test(`an ambiguous ${windows.length ? "tab" : "window"} create result is never retried`, async () => {
    const {open, calls} = bridge({windows, createError: "create result unknown"});
    await assert.rejects(open("https://example.com/"), /create result unknown/);
    assert.equal(calls.filter(call => call[0].endsWith(".create")).length, 1);
  });
}
