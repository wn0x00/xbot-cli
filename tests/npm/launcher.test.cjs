'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { mkdtempSync, readFileSync, readdirSync, rmSync } = require('node:fs');
const { join } = require('node:path');
const { tmpdir } = require('node:os');
const { version } = require('../../package.json');
const launcher = join(__dirname, '..', '..', 'bin', 'xbot-cli.cjs');
const { nativeEnvironment } = require(launcher);

test('npm launcher identifies itself without overriding explicit browser context', () => {
  const original = Object.freeze({
    XBOT_CLI_LAUNCHER_PID: 'old-launcher',
    XBOT_WEB_SESSION: 'isolated-workflow',
    XBOT_WEB_PIPE: 'explicit-pipe',
    XBOT_WEB_TAB_ID: '123',
    PATH: 'unchanged',
  });
  assert.deepEqual(nativeEnvironment(original, 456), {
    ...original, XBOT_CLI_LAUNCHER_PID: '456', XBOT_NODE: process.execPath,
  });
  assert.equal(original.XBOT_CLI_LAUNCHER_PID, 'old-launcher');
  assert.equal(nativeEnvironment().XBOT_CLI_LAUNCHER_PID, String(process.pid));
  assert.equal(nativeEnvironment({ XBOT_NODE: 'explicit-node.exe' }).XBOT_NODE, 'explicit-node.exe');
});

function invoke(args, input) {
  const result = spawnSync(process.execPath, [launcher, ...args], {
    cwd: tmpdir(), input, encoding: 'utf8', shell: false,
    env: { ...process.env, XBOT_SHELL_CLI: 'xbot-cli-nonexistent-shell-for-test.exe' },
  });
  assert.ifError(result.error);
  return result;
}

test('selector failures clean the extracted worker and retain at most five receipts', () => {
  const scratch = mkdtempSync(join(tmpdir(), 'xbot-selector-cleanup-test-'));
  try {
    const missingPython = join(scratch, 'missing-python.exe');
    let receipt;
    for (let index = 0; index < 7; index++) {
      const result = spawnSync(process.execPath, [launcher,
        'selector', 'search', '--python', missingPython, '--json'], {
        cwd: scratch, encoding: 'utf8', shell: false,
        env: { ...process.env, TEMP: scratch, TMP: scratch },
      });
      assert.ifError(result.error);
      assert.equal(result.status, 3, result.stderr);
      assert.equal(result.stdout, '');
      const value = JSON.parse(result.stderr);
      assert.equal(value.error.code, 'SELECTOR_RUNTIME_MISSING');
      assert.equal(value.error.retryable, false);
      assert.equal(value.data.ok, false);
      assert.equal(value.data.applied, null);
      receipt = value.data.receipt;
      assert.deepEqual(JSON.parse(readFileSync(receipt, 'utf8')), value.data);
      assert.deepEqual(readdirSync(scratch), ['xbot-cli']);
      assert.deepEqual(readdirSync(join(scratch, 'xbot-cli')), ['selector-errors']);
      const receipts = readdirSync(join(scratch, 'xbot-cli/selector-errors'));
      assert.equal(receipts.length, Math.min(index + 1, 5));
      assert.ok(receipts.every(name => /^xbot-selector-\d+-\d+\.json$/.test(name)));
    }
    assert.equal(JSON.parse(readFileSync(receipt, 'utf8')).phase, 'unknown');
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test('npm launcher keeps help and version offline', () => {
  for (const args of [[], ['app'], ['flow', 'code'], ['--help']]) {
    const result = invoke(args);
    assert.equal(result.status, 0);
    assert.equal(result.stderr, '');
    assert.match(result.stdout, /Usage:/);
  }
  assert.equal(invoke(['--version']).stdout.trim(), `xbot-cli ${version}`);
});

test('npm launcher preserves structured error stream and native exit status', () => {
  const result = invoke(['app', 'open', '--json']);
  assert.equal(result.status, 2);
  assert.equal(result.stdout, '');
  assert.equal(JSON.parse(result.stderr).error.code, 'BAD_ARGS');
});

test('npm launcher keeps stdin and shell metacharacters as literal data', () => {
  const content = 'print("中文 & | %PATH% $()")\n';
  const result = invoke(['flow', 'code', 'write', 'main', '--file', '-', '--dry-run', '--json'], content);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stderr, '');
  const data = JSON.parse(result.stdout).data;
  assert.equal(data.dry_run, true);
  assert.ok(JSON.stringify(data).includes('中文 & | %PATH% $()'));
});
