"use strict";
// Uses a disposable localhost page and closes only the tab created by this check.
const assert = require("node:assert/strict");
const http = require("node:http");
const path = require("node:path");
const fs = require("node:fs");
const {execFile} = require("node:child_process");
const {promisify} = require("node:util");
const {randomUUID} = require("node:crypto");
const run = promisify(execFile);
const executable = path.resolve(process.argv[2] || "target/debug/xbot-cli.exe");
const env = {...process.env, XBOT_WEB_SESSION:"test-open-" + randomUUID()};
delete env.XBOT_WEB_PIPE;
delete env.XBOT_WEB_TAB_ID;
const browser = process.argv[3] || "edge";
async function cli(...args) {
  const result = await run(executable, ["web", ...args, "--browser", browser, "--json"],
    {env, windowsHide:true, maxBuffer:4 * 1024 * 1024});
  return JSON.parse(result.stdout).data;
}
async function main() {
  let responseFinished = false, created;
  const server = http.createServer((request, response) => {
    if (!request.url.startsWith("/slow")) { response.writeHead(204); response.end(); return; }
    setTimeout(() => {
      response.writeHead(200, {"content-type":"text/html; charset=utf-8"});
      response.end('<!doctype html><title>Open timing fixture</title><button>Ready after delay</button>');
      responseFinished = true;
    }, 1500);
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const url = `http://127.0.0.1:${server.address().port}/slow`;
  try {
    const started = performance.now();
    created = await cli("open", url);
    const openMs = Math.round(performance.now() - started);
    assert.equal(created.snapshot, undefined);
    assert.equal(created.load_state, undefined);
    assert.equal(created.warning, undefined);
    assert.equal(created.url, url);
    assert.ok(responseFinished, "open returned before the original navigation observation completed");
    const snapshot = await cli("snapshot");
    assert.ok(snapshot.result.includes("Ready after delay"));
    assert.equal(snapshot.browser_context.tab_id, created.browser_context.tab_id);
    const report = {ok:true, browser, open_ms:openMs, delayed_response_ms:1500,
      open_waited_for_navigation:true, open_returned_snapshot:false, explicit_snapshot_ready:true};
    fs.mkdirSync("dist", {recursive:true});
    fs.writeFileSync("dist/integration-open-check.json", JSON.stringify(report,null,2) + "\n");
    console.log(JSON.stringify(report,null,2));
  } finally {
    if (created) await cli("close");
    await new Promise(resolve => server.close(resolve));
  }
}
main().catch(error => {console.error(error); process.exitCode=1;});
