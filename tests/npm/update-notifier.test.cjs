'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { createServer } = require('node:http');
const { join } = require('node:path');
const { tmpdir } = require('node:os');
const { existsSync, mkdtempSync, rmSync } = require('node:fs');
const { version } = require('../../package.json');
const { compareVersions, notifierEnabled, updateNotice } = require('../../bin/xbot-cli.cjs');
const launcher = join(__dirname, '..', '..', 'bin', 'xbot-cli.cjs');

test('compareVersions orders release versions and ignores pre-release suffix', () => {
  assert.ok(compareVersions('0.8.0', '0.7.2') > 0);
  assert.ok(compareVersions('0.7.2', '0.8.0') < 0);
  assert.ok(compareVersions('1.0.0', '0.99.9') > 0);
  assert.equal(compareVersions('0.7.2', '0.7.2'), 0);
  assert.ok(compareVersions('0.8.0-beta.1', '0.7.2') > 0);
  assert.equal(compareVersions(version, version), 0);
});

test('notifier is opt-in under piped stderr and honors env switches', () => {
  assert.equal(notifierEnabled(), false); // node:test 的 stderr 不是 TTY
  process.env.CI = 'true';
  assert.equal(notifierEnabled(), false); // CI 环境默认关闭
  delete process.env.CI;
  process.env.XBOT_UPDATE_NOTIFIER = '1';
  assert.equal(notifierEnabled(), true);
  assert.equal(notifierEnabled(['app', 'create', 'skills', '--dry-run']), true);
  assert.equal(notifierEnabled(['--expect-app', 'skills', 'flow', 'list']), true);
  assert.equal(notifierEnabled(['--json', 'skills', 'list']), false);
  assert.equal(notifierEnabled(['--format=text', 'skills', 'read', 'xbot-cli']), false);
  assert.equal(notifierEnabled(['--yes', 'install', '--global', '--skills']), false);
  process.env.CI = 'true';
  assert.equal(notifierEnabled(), true); // 显式开关优先于 CI
  delete process.env.CI;
  process.env.XBOT_NO_UPDATE_NOTIFIER = '1';
  assert.equal(notifierEnabled(), false);
  delete process.env.XBOT_NO_UPDATE_NOTIFIER;
  delete process.env.XBOT_UPDATE_NOTIFIER;
});

test('launcher skips registry and cache for skills, then notifies once for ordinary commands', async () => {
  let requests = 0;
  const registry = createServer((req, res) => {
    requests += 1;
    res.setHeader('content-type', 'application/json');
    res.end(JSON.stringify({ version: '999.0.0' }));
  });
  await new Promise((resolve) => registry.listen(0, '127.0.0.1', resolve));
  const base = `http://127.0.0.1:${registry.address().port}`;

  const work = mkdtempSync(join(tmpdir(), 'xbot-update-test-'));
  const env = {
    ...process.env,
    XBOT_UPDATE_NOTIFIER: '1',
    XBOT_UPDATE_REGISTRY: base,
    XBOT_UPDATE_CACHE_DIR: join(work, 'cache'),
  };
  const run = (args = ['--version']) => new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [launcher, ...args], {
      cwd: work, env, shell: false,
    });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => { stdout += chunk; });
    child.stderr.on('data', (chunk) => { stderr += chunk; });
    child.on('error', reject);
    child.on('close', (status) => resolve({ status, stdout, stderr }));
  });

  try {
    for (const args of [
      ['skills', 'check', '--json'],
      ['--format', 'json', '--dry-run', 'skills', 'update', '--force'],
      ['--json', '--dry-run', 'install', '--skills'],
    ]) {
      const result = await run(args);
      assert.equal(result.status, 0, result.stderr);
      assert.equal(result.stderr, '');
      assert.equal(JSON.parse(result.stdout).ok, true);
      assert.equal(requests, 0);
      assert.equal(existsSync(env.XBOT_UPDATE_CACHE_DIR), false);
    }

    const first = await run();
    assert.equal(first.stdout.trim(), `xbot-cli ${version}`);
    assert.match(first.stderr, /新版本 xbot-cli 999\.0\.0 可用/);
    assert.match(first.stderr, /xbot-cli update 升级/);

    const second = await run();
    assert.equal(second.stdout.trim(), `xbot-cli ${version}`);
    assert.equal(second.stderr, '');
  } finally {
    registry.close();
    rmSync(work, { recursive: true, force: true });
  }
});

test('updateNotice stays silent when registry is unreachable', async () => {
  const work = mkdtempSync(join(tmpdir(), 'xbot-update-test-'));
  process.env.XBOT_UPDATE_NOTIFIER = '1';
  process.env.XBOT_UPDATE_REGISTRY = 'http://127.0.0.1:1';
  process.env.XBOT_UPDATE_CACHE_DIR = join(work, 'cache');
  try {
    assert.equal(await updateNotice(), '');
  } finally {
    delete process.env.XBOT_UPDATE_NOTIFIER;
    delete process.env.XBOT_UPDATE_REGISTRY;
    delete process.env.XBOT_UPDATE_CACHE_DIR;
    rmSync(work, { recursive: true, force: true });
  }
});
