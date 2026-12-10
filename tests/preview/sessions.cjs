"use strict";
const {execFile} = require("node:child_process");
const {promisify} = require("node:util");
const {randomUUID} = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const {createFixture} = require("./fixture.cjs");
const run = promisify(execFile);
const executable = path.resolve(process.argv[2] || "target/debug/xbot-cli.exe");
const base = {...process.env};
delete base.XBOT_WEB_PIPE; delete base.XBOT_WEB_TAB_ID;
const a = {...base, XBOT_WEB_SESSION: "test-a-" + randomUUID()};
const b = {...base, XBOT_WEB_SESSION: "test-b-" + randomUUID()};
const report = {executable, cases: []};
async function cli(env, ...args) {
  try {
    const {stdout} = await run(executable, [...args, "--json"], {env, windowsHide: true, maxBuffer: 4 * 1024 * 1024});
    return JSON.parse(stdout).data;
  } catch (error) {
    error.response = JSON.parse(error.stderr || "{}");
    throw error;
  }
}
async function evaluate(env, expression) { return (await cli(env, "web", "eval", "return " + expression + ";")).result; }
function ref(snapshot, label) {
  const id = snapshot.result.split("\n").find(l => l.includes(label))?.match(/\[ref=([^\]]+)\]/)?.[1];
  assert.ok(id, "Missing ref " + label);
  return id;
}
function pass(name) { report.cases.push({name, passed: true}); console.log("PASS " + name); }
async function main() {
  const fixture = await createFixture();
  let openedA, openedB;
  try {
    openedA = await cli(a, "web", "open", fixture.url);
    assert.equal(openedA.snapshot, undefined);
    const initial = await cli(a, "web", "snapshot");
    let id = ref(initial, 'textbox "Input DOM"');
    assert.ok(initial.elements.some(e => e.ref === id && e.role === "textbox"));
    openedB = await cli(b, "web", "open", fixture.url + "?second=1");
    assert.notEqual(openedA.browser_context.tab_id, openedB.browser_context.tab_id);
    const filled = await cli(a, "web", "fill", id, "BOUND_A", "--no-snapshot");
    assert.equal(filled.browser_context.tab_id, openedA.browser_context.tab_id);
    assert.equal(filled.snapshot, undefined);
    assert.equal(await evaluate(a, 'document.querySelector("#input").value'), "BOUND_A");
    assert.equal(await evaluate(b, 'document.querySelector("#input").value'), "");
    pass("active tab switch does not retarget old refs");

    await evaluate(a, '(()=>{const el=document.querySelector("#input");el._ariaRef={ref:"e999"};el._xbotPreviewAriaRef={ref:"e888",role:"textbox",name:"foreign"};window.__pwIS={foreign:true};return true;})()');
    await cli(a, "web", "fill", id, "MAP_SURVIVED", "--no-snapshot");
    assert.equal(await evaluate(a, 'document.querySelector("#input").value'), "MAP_SURVIVED");
    pass("private node map survives foreign expando and snapshot engine changes");

    await evaluate(a, '(()=>{const el=document.querySelector("#input"),next=el.cloneNode(true);next.value="";el.replaceWith(next);return true;})()');
    await assert.rejects(cli(a, "web", "fill", id, "DO_NOT_WRITE", "--no-snapshot"),
      e => e.response.error?.code === "WEB_REF_STALE");
    await assert.rejects(cli(a, "web", "xpath", id),
      e => e.response.error?.code === "WEB_REF_STALE");
    assert.equal(await evaluate(a, 'document.querySelector("#input").value'), "");
    pass("replaced node is rejected before fill, with explicit stale-ref error");

    let snapshot = await cli(a, "web", "snapshot");
    id = ref(snapshot, 'textbox "Input DOM"');
    await cli(a, "web", "fill", id, "RECOVERED", "--no-snapshot");
    assert.equal(await evaluate(a, 'document.querySelector("#input").value'), "RECOVERED");
    pass("fresh snapshot recovers a replaced textbox");

    await cli(a, "web", "reload", "--no-snapshot");
    await assert.rejects(cli(a, "web", "fill", id, "WRONG_DOCUMENT", "--no-snapshot"),
      e => e.response.error?.code === "WEB_REF_STALE");
    pass("navigation invalidates refs even if numeric ids might be reused");
    snapshot = await cli(a, "web", "snapshot");
    id = ref(snapshot, 'textbox "Input DOM"');
    await cli(a, "web", "fill", id, "NEW_DOCUMENT", "--no-snapshot");
    assert.equal(await evaluate(a, 'document.querySelector("#input").value'), "NEW_DOCUMENT");
    pass("fresh snapshot recovers after navigation");

    await evaluate(a, `(()=>{
      const group=document.createElement("section");group.setAttribute("aria-label","Complete tree");
      for(let i=0;i<80;i++){const b=document.createElement("button");b.textContent="Long item "+i+" "+"A".repeat(160);group.append(b);}
      const mixed=document.createElement("div");mixed.role="checkbox";mixed.setAttribute("aria-checked","mixed");mixed.textContent="Mixed state";group.append(mixed);
      document.body.append(group);return true;
    })()`);
    snapshot = await cli(a, "web", "snapshot");
    const snapshotId = snapshot.snapshot_id;
    const overview = await run(executable, ["web", "snapshot", "--snapshot", snapshotId], {env:a, windowsHide:true, maxBuffer:4*1024*1024});
    assert.ok([...overview.stdout].length <= 10001);
    assert.ok(overview.stdout.includes("frame f"));
    assert.ok(overview.stdout.includes("### AccTree"));
    assert.ok(overview.stdout.split(/\r?\n/).some(line => /^\s*- .*\[ref=e\d+\]/.test(line)));
    assert.ok(!overview.stdout.includes('textbox "Input frame-"'));
    assert.ok(!overview.stdout.includes('textbox "Input cross-"'));
    assert.ok(overview.stdout.includes("部分显示"));
    report.overview_sample = overview.stdout;
    const tree = await run(executable, ["web", "snapshot", "--snapshot", snapshotId, "--full", "--snapshot-view", "compact", "--format", "text"], {env:a, windowsHide:true, maxBuffer:4*1024*1024});
    assert.ok(!tree.stdout.includes("[ref="));
    assert.ok(!tree.stdout.includes("REF | 类型 | 名称"));
    assert.ok(!tree.stdout.includes("├─") && !tree.stdout.includes("└─"));
    report.tree_sample = tree.stdout.split(/\r?\n/).slice(0, 70).join("\n");
    assert.ok(tree.stdout.includes("Long item 79 " + "A".repeat(160)));
    assert.ok(tree.stdout.includes('checked="mixed"'));
    assert.ok(!tree.stdout.includes("部分显示"));
    const legacy = await run(executable, ["web", "snapshot", "--snapshot", snapshotId, "--full", "--snapshot-view", "tree", "--format", "text"], {env:a, windowsHide:true, maxBuffer:4*1024*1024});
    assert.ok(legacy.stdout.includes("[ref="));
    assert.ok(legacy.stdout.includes("├─") || legacy.stdout.includes("└─"));
    report.display_size = {compact_bytes:Buffer.byteLength(tree.stdout), tree_bytes:Buffer.byteLength(legacy.stdout)};
    assert.ok(report.display_size.compact_bytes < report.display_size.tree_bytes);
    const allRefs = [];
    function walk(node, ancestors = []) {
      if (node.ref) allRefs.push(node.ref);
      if (node.ref?.startsWith("f")) {
        const prefix=node.ref.split("e")[0];
        for (const host of node.shadow_hosts || []) {
          if (/^(f\d+)?e\d+$/.test(host)) assert.ok(host.startsWith(prefix), "Shadow host ref must use its frame scope");
        }
      }
      if (node.role === "document") {
        assert.equal(ancestors.at(-1)?.role, "iframe", "Frame document must be nested under its actual owner");
      }
      for (const child of node.children || []) walk(child, [...ancestors, node]);
    }
    walk(snapshot.tree);
    for (const id of allRefs) assert.ok(tree.stdout.split(/\r?\n/).some(line => line.trimStart().startsWith(id + " ")), "Tree lost " + id);
    assert.ok(snapshot.frames.length >= 2);
    pass("compact tree retains every ref, >60 nodes, long names, mixed states and actual frame hierarchy");
    const frame = snapshot.frames.find(frame => frame.url.endsWith("/frame"));
    assert.ok(frame);
    const scoped = await run(executable,["web","snapshot","--snapshot",snapshotId,"--frame",frame.prefix],{env:a,windowsHide:true,maxBuffer:4*1024*1024});
    assert.ok(scoped.stdout.includes('textbox "Input frame-"'));
    assert.ok(!scoped.stdout.includes('textbox "Input nested-"'));
    assert.ok(!scoped.stdout.includes('textbox "Input DOM"'));
    assert.ok(scoped.stdout.includes("### AccTree"));
    const acctree = await run(executable,["web","snapshot","--snapshot",snapshotId,"--snapshot-view","acctree","--full"],{env:a,windowsHide:true,maxBuffer:4*1024*1024});
    for (const id of allRefs) assert.ok(acctree.stdout.includes(`[ref=${id}]`), "AccTree lost " + id);
    assert.ok(!acctree.stdout.includes("├─") && !acctree.stdout.includes("└─"));
    report.acctree_sample = acctree.stdout.split(/\r?\n/).slice(0,70).join("\n");
    const table = await run(executable,["web","snapshot","--snapshot",snapshotId,"--frame",frame.prefix,"--snapshot-view","table"],{env:a,windowsHide:true,maxBuffer:4*1024*1024});
    assert.ok(table.stdout.includes("ref  parent  role  name  state"));
    const input = frame.elements.find(node => node.name === "Input frame-" && node.role === "textbox");
    assert.ok(input);
    const root = await run(executable,["web","snapshot","--snapshot",snapshotId,"--root",input.ref,"--snapshot-view","jsonl"],{env:a,windowsHide:true,maxBuffer:4*1024*1024});
    const rootRows = root.stdout.trim().split(/\r?\n/).map(JSON.parse);
    assert.equal(rootRows[0].snapshot_id,snapshotId);
    assert.equal(rootRows[0].cached,true);
    assert.equal(rootRows.find(row => row.type === "node").ref,input.ref);
    let offset = 0;
    const pagedRefs = [];
    for(let page = 0; page < 100; page++) {
      const output = await run(executable,["web","snapshot","--snapshot",snapshotId,"--frame",frame.prefix,"--snapshot-view","jsonl","--limit","7","--max-chars","4096","--offset",String(offset)],{env:a,windowsHide:true,maxBuffer:4*1024*1024});
      assert.ok([...output.stdout].length <= 4097);
      const rows = output.stdout.trim().split(/\r?\n/).map(JSON.parse);
      assert.equal(rows[0].snapshot_id,snapshotId);
      pagedRefs.push(...rows.filter(row => row.type === "node" && row.ref).map(row => row.ref));
      const next = rows.at(-1).next_offset;
      if(next === null)break;
      assert.ok(next > offset);
      offset = next;
    }
    assert.equal(new Set(pagedRefs).size,pagedRefs.length);
    assert.ok(pagedRefs.includes(input.ref));
    report.scoped_sample = scoped.stdout;
    report.table_sample = table.stdout;
    report.jsonl_sample = root.stdout;
    pass("AccTree default, connected tree, compact, table and JSONL reuse the same bounded snapshot and exact refs");
    await evaluate(a,`(()=>{document.querySelector("#same-frame").src="/frame?changed=1";return true;})()`);
    await evaluate(a,`new Promise((resolve,reject)=>{let attempts=0;const check=()=>{const doc=document.querySelector("#same-frame").contentDocument;if(doc?.readyState==="complete"&&doc.URL.includes("changed=1"))resolve(true);else if(attempts++>100)reject(Error("frame navigation timeout"));else setTimeout(check,50);};check();})`);
    await assert.rejects(cli(a,"web","snapshot","--snapshot",snapshotId,"--frame",frame.prefix),error => error.response.error?.code === "WEB_SNAPSHOT_STALE");
    pass("iframe navigation rejects cached expansion instead of silently capturing a different document");
    const limited = await run(executable, ["web", "snapshot", "--role", "textbox", "--limit", "2", "--format", "text"], {env:a, windowsHide:true});
    assert.match(limited.stdout, /筛选树/);
    assert.match(limited.stdout, /部分显示/);
    pass("filtering and line limits are explicit and clearly marked");
    report.passed = true;
  } finally {
    if (openedB) await cli(b, "web", "close").catch(() => {});
    if (openedA) await cli(a, "web", "close").catch(() => {});
    await fixture.close();
    fs.mkdirSync("dist", {recursive:true});
    fs.writeFileSync("dist/preview-sessions.json", JSON.stringify(report, null, 2) + "\n");
  }
}
main().catch(error => {console.error(error.stderr || error.stack); process.exitCode = 1;});
