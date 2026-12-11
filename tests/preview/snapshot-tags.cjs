"use strict";
// Live regression on a disposable page, including an engine injected by an older CLI.
const assert = require("node:assert/strict");
const {execFile} = require("node:child_process");
const {randomUUID} = require("node:crypto");
const http = require("node:http");
const path = require("node:path");
const {promisify} = require("node:util");
const run = promisify(execFile);
const executable = path.resolve(process.argv[2] || "native/win32-x64/xbot-cli.exe");
const legacy = process.argv[3] && path.resolve(process.argv[3]);
const env = {...process.env, XBOT_WEB_SESSION: "snapshot-tags-" + randomUUID()};
delete env.XBOT_WEB_PIPE;
delete env.XBOT_WEB_TAB_ID;
delete env.XBOT_CLI_WEB_BINDING;
async function invoke(exe, args, json = true) {
  try {
    const {stdout} = await run(exe, [...args, "--browser", "chrome", ...(json ? ["--json"] : [])],
      {env, windowsHide: true, timeout: 90_000, maxBuffer: 8 * 1024 * 1024});
    return json ? JSON.parse(stdout).data : stdout;
  } catch (error) {
    const value = JSON.parse(error.stderr || "{}");
    throw Object.assign(Error(JSON.stringify(value)), {response: value});
  }
}
const cli = (...args) => invoke(executable, args);
const markup = body => `<!doctype html><meta charset="utf-8"><title>Snapshot tags lab</title>
<style>body{font:16px Arial;margin:20px}div,span{display:block;padding:8px}iframe{width:600px;height:150px}</style>${body}`;
async function main() {
  const server = http.createServer((req, res) => {
    res.writeHead(200, {"content-type": "text/html; charset=utf-8"});
    res.end(markup(req.url === "/frame" ? '<textarea placeholder="Frame input"></textarea>' : `
      <div aria-label="Wrapper"><span aria-label="Hint">Hint</span>
      <textarea id="query" placeholder="Hot suggestion"></textarea><button>Search</button></div>
      <div aria-label="Noninteractive wrapper" style="pointer-events:none"><button style="pointer-events:auto">Child A</button><button style="pointer-events:auto">Child B</button></div>
      <x-tags></x-tags><iframe src="/frame"></iframe>
      <script>document.querySelector('x-tags').attachShadow({mode:'open'}).innerHTML='<input aria-label="Shadow input">';</script>`));
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  let opened = false;
  try {
    await cli("web", "open", `http://127.0.0.1:${server.address().port}/`);
    opened = true;
    let previous;
    if (legacy) previous = await invoke(legacy, ["web", "snapshot"]);
    const captured = await cli("web", "snapshot");
    const textbox = captured.elements.find(el => el.name === "Hot suggestion");
    assert.equal(textbox.role, "textbox");
    assert.equal(textbox.tag, "textarea");
    assert.equal(captured.snapshot_display.show_tag, true);
    if (previous) assert.equal(textbox.ref, previous.elements.find(el => el.name === "Hot suggestion").ref);
    assert.ok(captured.elements.some(el => el.name === "Shadow input" && el.tag === "input"));
    const nodes = [];
    function walk(node) { nodes.push(node); for (const child of node.children || []) walk(child); }
    walk(captured.tree);
    assert.ok(nodes.some(node => node.tag === "div"));
    assert.ok(nodes.some(node => node.tag === "span"));
    assert.ok(nodes.some(node => node.name === "Noninteractive wrapper" && !node.ref && node.tag === "div"));
    const frameBox = captured.elements.find(el => el.name === "Frame input");
    assert.equal(frameBox.tag, "textarea");
    assert.match(frameBox.ref, /^f\d+e\d+$/);
    for (const view of ["acctree", "tree", "compact", "table", "jsonl"]) {
      const args = ["web", "snapshot", "--snapshot", captured.snapshot_id, "--snapshot-view", view, "--full"];
      const shown = await invoke(executable, args, false);
      const hidden = await invoke(executable, [...args, "--show-tag", "false"], false);
      assert.ok(shown.includes(textbox.ref) && hidden.includes(textbox.ref));
      if (view === "jsonl") {
        const records = shown.trim().split("\n").map(line => JSON.parse(line));
        assert.equal(records.find(node => node.ref === textbox.ref).tag, "textarea");
        assert.ok(hidden.trim().split("\n").map(line => JSON.parse(line)).every(node => node.tag === undefined));
      } else {
        assert.ok(shown.includes(view === "table" ? "\ttextbox\ttextarea\t" : "textbox <textarea>"));
        assert.ok(!hidden.includes("<textarea>"));
      }
    }
    const xpath = await cli("web", "xpath", textbox.ref);
    assert.equal(xpath.validation, "browser_verified");
    assert.ok(xpath.xpaths.includes("//textarea[@id='query']"));
    await cli("web", "fill", textbox.ref, "verified");
    const value = await cli("web", "eval", "return await activePage.evaluate(() => document.querySelector('#query').value);");
    assert.equal(value.result, "verified");
    console.log("PASS DOM tags, all five styles, hide switch, unchanged refs, iframe, open ShadowRoot, XPath and fill" +
      (legacy ? ", cached legacy engine" : ""));
  } finally {
    try {
      if (opened) await cli("web", "close").catch(error => {
        if (!error.message.includes("Target page, context or browser has been closed")) throw error;
      });
    } finally {
      await new Promise(resolve => { server.close(resolve); server.closeAllConnections(); });
    }
  }
}
main().catch(error => { console.error(error.stack); process.exitCode = 1; });
