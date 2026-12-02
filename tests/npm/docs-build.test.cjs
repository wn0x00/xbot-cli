'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { existsSync, mkdtempSync, readFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { buildDocs } = require('../../scripts/build-docs.cjs');

test('GitHub Pages docs build generates valid pages, search index, and zero broken internal links', t => {
  const outDir = mkdtempSync(join(tmpdir(), 'xbot-docs-site-'));
  t.after(() => rmSync(outDir, { recursive: true, force: true }));

  const result = buildDocs(outDir);
  assert.ok(result.pages.length >= 10, `expected >= 10 docs pages, got ${result.pages.length}`);
  assert.ok(result.searchEntries >= 40, `expected >= 40 search entries, got ${result.searchEntries}`);

  for (const required of [
    '.nojekyll',
    'index.html',
    'getting-started.html',
    'cli-reference.html',
    'oapi-reference.html',
    'search-index.json',
    'assets/styles.css',
    'assets/app.js',
    'assets/favicon.svg',
  ]) {
    assert.ok(existsSync(join(outDir, required)), `missing generated file: ${required}`);
  }

  const index = JSON.parse(readFileSync(join(outDir, 'search-index.json'), 'utf8'));
  assert.equal(index.length, result.searchEntries);

  // Collect IDs on every HTML page for anchor verification
  const htmlByFile = new Map();
  const idsByFile = new Map();
  for (const file of result.pages) {
    const html = readFileSync(join(outDir, file), 'utf8');
    htmlByFile.set(file, html);
    const ids = new Set();
    for (const match of html.matchAll(/\bid="([^"]+)"/g)) {
      ids.add(match[1]);
    }
    idsByFile.set(file, ids);
  }

  // Verify every internal link and asset reference resolves cleanly
  const broken = [];
  for (const [file, html] of htmlByFile.entries()) {
    for (const match of html.matchAll(/\b(?:href|src)="([^"]+)"/g)) {
      const target = match[1];
      if (/^(https?:|mailto:|data:|javascript:)/i.test(target)) continue;
      if (target.startsWith('#')) {
        const anchor = decodeURIComponent(target.slice(1));
        if (anchor && !idsByFile.get(file).has(anchor)) {
          broken.push(`${file} -> ${target} (missing anchor)`);
        }
        continue;
      }
      const [relFile, rawAnchor] = target.split('#');
      if (!existsSync(join(outDir, relFile))) {
        broken.push(`${file} -> ${target} (missing file)`);
        continue;
      }
      if (rawAnchor && idsByFile.has(relFile)) {
        const anchor = decodeURIComponent(rawAnchor);
        if (!idsByFile.get(relFile).has(anchor)) {
          broken.push(`${file} -> ${target} (missing anchor in ${relFile})`);
        }
      }
    }
  }
  assert.deepEqual(broken, [], `broken internal links:\n${broken.join('\n')}`);

  // Verify Open API catalog lists all 44 endpoints
  const oapiHtml = htmlByFile.get('oapi-reference.html');
  const oapiRows = (oapiHtml.match(/data-filter-row/g) || []).length;
  assert.equal(oapiRows, 44, `expected 44 OAPI endpoint rows, got ${oapiRows}`);

  // Verify Flow-to-Code catalog lists all 416 visual instructions
  const flowToCodeHtml = htmlByFile.get('flow-to-code.html');
  assert.ok(flowToCodeHtml, 'missing flow-to-code.html');
  const flowRows = (flowToCodeHtml.match(/data-filter-row/g) || []).length;
  assert.equal(flowRows, 416, `expected 416 Flow-to-Code rows, got ${flowRows}`);
});
