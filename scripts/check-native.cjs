'use strict';

const { spawnSync } = require('node:child_process');
const { existsSync } = require('node:fs');
const { nativePath, manifest } = require('./common.cjs');

const hint = `Run "npm run build" first; the launcher tests execute native/win32-x64/xbot-cli.exe directly.`;

if (!existsSync(nativePath)) {
  throw new Error(`Missing ${nativePath}. ${hint}`);
}
const result = spawnSync(nativePath, ['--version'], { encoding: 'utf8', shell: false });
if (result.error) throw result.error;
if (result.status !== 0) {
  throw new Error(`xbot-cli --version exited ${result.status ?? result.signal}. ${hint}`);
}
const expected = `xbot-cli ${manifest.version}`;
const actual = (result.stdout || '').trim();
if (actual !== expected) {
  throw new Error(`Stale native binary: ${expected} expected, ${actual} found. ${hint}`);
}
console.log(`Native executable matches package version: ${actual}`);
