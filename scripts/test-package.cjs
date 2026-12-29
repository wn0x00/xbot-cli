'use strict';

const assert = require('node:assert/strict');
const { copyFileSync, mkdirSync, mkdtempSync, existsSync, readFileSync, readdirSync, rmSync, writeFileSync } = require('node:fs');
const { join, resolve, relative } = require('node:path');
const { tmpdir } = require('node:os');
const { createHash } = require('node:crypto');
const { spawnSync } = require('node:child_process');
const { root, manifest, run, npm } = require('./common.cjs');

function skillFiles(directory, prefix = '') {
  return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const path = prefix ? `${prefix}/${entry.name}` : entry.name;
    return entry.isDirectory() ? skillFiles(join(directory, entry.name), path) : [path];
  }).sort();
}

const dist = join(root, 'dist');
mkdirSync(dist, { recursive: true });
const packed = JSON.parse(npm(['pack', '--json', '--pack-destination', dist], {
  encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
}).stdout)[0];
const expected = ['LICENSE', 'README.md', 'bin/xbot-cli.cjs', 'native/win32-x64/xbot-cli.exe',
  'package.json', 'scripts/preinstall.cjs'].sort();
assert.deepEqual(packed.files.map(file => file.path).sort(), expected, 'Unexpected npm package content');
const tarball = join(dist, packed.filename);
const scratch = mkdtempSync(join(tmpdir(), 'xbot-cli package test '));
const prefix = join(scratch, 'install prefix');
const workdir = join(scratch, 'user workspace');
const home = join(scratch, 'home');
const cliEnv = {
  ...process.env, USERPROFILE: home, HOME: home, XBOT_NO_UPDATE_NOTIFIER: '1',
  XBOT_SHELL_CLI: join(scratch, 'missing-backend.exe'),
};
mkdirSync(workdir, { recursive: true });
mkdirSync(prefix, { recursive: true });
mkdirSync(home, { recursive: true });
writeFileSync(join(prefix, 'xbot.cmd'), '@echo off\r\nrem legacy shim for @guanzhu.me/xbot-cli\r\n');

try {
  // Exercise the real preinstall lifecycle inside this isolated npm prefix.
  npm(['install', '--global', '--prefix', prefix, '--offline', '--no-audit', '--no-fund', tarball]);
  const packageRoot = join(prefix, 'node_modules', ...manifest.name.split('/'));
  const launcher = join(packageRoot, 'bin', 'xbot-cli.cjs');
  assert.ok(!existsSync(join(packageRoot, 'skills')), 'npm must ship only the EXE copy of Skills');
  assert.ok(!existsSync(join(prefix, 'xbot.cmd')), '0.8.2 起不再创建 xbot shim');
  for (const command of ['xbot-cli']) {
    const shim = join(prefix, `${command}.cmd`);
    assert.ok(existsSync(shim), `npm must create ${command}.cmd`);
    function invokeShim(args) {
      const quotedArgs = args.map(arg => `'${arg.replaceAll("'", "''")}'`).join(' ');
      return run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
        `& '${shim.replaceAll("'", "''")}' ${quotedArgs}; exit $LASTEXITCODE`], {
        cwd: workdir, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
        env: cliEnv,
      });
    }
    const version = invokeShim(['--version']);
    assert.equal(version.stdout.trim(), `xbot-cli ${manifest.version}`);
    assert.equal(version.stderr, '');
    const versionCommand = invokeShim(['version']);
    assert.equal(versionCommand.stdout, version.stdout, `${command} version must match --version`);
    assert.equal(versionCommand.stderr, '');
    const versionJson = invokeShim(['version', '--json']);
    assert.deepEqual(JSON.parse(versionJson.stdout), {
      data: { name: 'xbot-cli', version: manifest.version }, ok: true,
    });
    assert.equal(versionJson.stderr, '');
    for (const args of [[], ['--help'], ['app'], ['web'], ['browser'], ['platform']]) {
      const help = invokeShim(args);
      assert.match(help.stdout, /Usage:/, `${command} ${args.join(' ')} must show help`);
      assert.equal(help.stderr, '');
    }
    const webPreview = invokeShim(['web', 'open', 'example.com', '--dry-run', '--json']);
    const webData = JSON.parse(webPreview.stdout).data;
    assert.equal(webData.dry_run, true);
    assert.equal(webData.arguments.url, 'https://example.com/');
    assert.equal(webData.snapshot_after, false);
    assert.equal(webData.python_after, true);
    assert.equal(webPreview.stderr, '');
    const activatePreview = invokeShim(['win32', 'activate', '--hwnd', '0x7b', '--pid', '456', '--dry-run', '--json']);
    const activateData = JSON.parse(activatePreview.stdout).data;
    assert.equal(activateData.action, 'win32.activate');
    assert.deepEqual(activateData.target, { hwnd: '0x7b', pid: 456 });
    assert.equal(activateData.arguments.restore, false);
    assert.equal(activateData.validation.runtime, 'not_checked');
    assert.equal(activatePreview.stderr, '');
    const activateSchema = JSON.parse(invokeShim(['schema', 'win32', 'activate']).stdout).data;
    assert.deepEqual(activateSchema.effects, ['modify_target_process']);
    assert.equal(activateSchema.requires_studio, false);
    const windowListSchema = JSON.parse(invokeShim(['schema', 'win32', 'list']).stdout).data;
    assert.deepEqual(windowListSchema.effects, ['read']);
    assert.equal(windowListSchema.requires_studio, false);
    const clientSchema = JSON.parse(invokeShim(['schema', 'info']).stdout).data;
    assert.deepEqual(clientSchema.effects, ['read']);
    assert.equal(clientSchema.requires_studio, false);
    assert.equal(clientSchema.supports_dry_run, false);
    const windows = invokeShim(['win32', 'list', '--title', '__xbot_package_unmatched_window_83c29a__', '--json']);
    assert.deepEqual(JSON.parse(windows.stdout).data.windows, []);
    assert.equal(windows.stderr, '');
    const xpathPreview = invokeShim(['web', 'xpath', 'e4', 'e5', '--dry-run', '--json']);
    const xpathData = JSON.parse(xpathPreview.stdout).data;
    assert.deepEqual(xpathData.arguments.refs, ['e4', 'e5']);
    assert.deepEqual(xpathData.effects, ['read']);
    assert.equal(xpathData.python_after, false);
    const noPython = invokeShim(['web', 'open', 'example.com', '--no-python', '--dry-run', '--json']);
    assert.equal(JSON.parse(noPython.stdout).data.python_after, false);
  }
  function invoke(args, input) {
    const result = spawnSync(process.execPath, [launcher, ...args], {
      cwd: workdir, input, encoding: 'utf8', shell: false,
      env: cliEnv,
    });
    assert.ifError(result.error);
    return result;
  }
  assert.equal(invoke(['--version']).stdout.trim(), `xbot-cli ${manifest.version}`);
  const removedCommand = invoke(['maintain', 'resources', '--json']);
  assert.equal(removedCommand.status, 2);
  assert.equal(JSON.parse(removedCommand.stderr).error.code, 'BAD_ARGS');
  for (const args of [[], ['app']]) {
    const result = invoke(args);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /Usage:/);
  }
  const error = invoke(['app', 'open', '--json']);
  assert.equal(error.status, 2);
  assert.equal(error.stdout, '');
  assert.equal(JSON.parse(error.stderr).error.code, 'BAD_ARGS');
  const discovery = invoke(['schema', 'flow', 'code', 'write']);
  assert.equal(JSON.parse(discovery.stdout).data.name, 'flow code write');
  const platformCatalog = invoke(['platform', 'api', 'list', '--json']);
  assert.equal(platformCatalog.status, 0, platformCatalog.stderr);
  assert.equal(JSON.parse(platformCatalog.stdout).data.endpoints.length, 44);
  const platformDocs = invoke(['platform', 'docs', '--json']);
  assert.equal(JSON.parse(platformDocs.stdout).data.documents.length, 68);
  const platformPreview = invoke(['platform', 'job', 'logs', 'job-1', '--dry-run', '--json']);
  assert.equal(platformPreview.status, 0, platformPreview.stderr);
  assert.equal(JSON.parse(platformPreview.stdout).data.arguments.body.jobUuid, 'job-1');
  const preview = invoke(['flow', 'code', 'write', 'main', '--file', '-', '--dry-run', '--json'], 'print("npm stdin")\n');
  assert.equal(preview.status, 0, preview.stderr);
  assert.equal(JSON.parse(preview.stdout).data.dry_run, true);
  const parameterPreview = invoke(['flow', 'params', 'set', 'main', '--operations', '-', '--dry-run', '--json'],
    JSON.stringify([{ op: 'upsert', name: 'items', type: 'list', direction: 'In' }]));
  assert.equal(parameterPreview.status, 0, parameterPreview.stderr);
  assert.equal(JSON.parse(parameterPreview.stdout).data.arguments.operations[0].type, 'list');
  const sourcePreview = invoke(['flow', 'source', 'write', 'main', '--file', '-', '--dry-run', '--json'],
    'xbot_visual.programing.log(text="preview")\n');
  assert.equal(sourcePreview.status, 0, sourcePreview.stderr);
  assert.equal(JSON.parse(sourcePreview.stdout).data.arguments.content, 'xbot_visual.programing.log(text="preview")\n');
  const sourceSchema = invoke(['schema', 'flow', 'source', 'edit']);
  assert.equal(sourceSchema.status, 0, sourceSchema.stderr);
  assert.equal(JSON.parse(sourceSchema.stdout).data.supports_dry_run, true);
  const packagePreview = invoke(['python', 'package', 'install', 'openpyxl==3.1.5', 'requests', '--dry-run', '--json']);
  assert.equal(packagePreview.status, 0, packagePreview.stderr);
  assert.deepEqual(JSON.parse(packagePreview.stdout).data.arguments.packages,
    [{ package_name: 'openpyxl', version: '3.1.5' }, { package_name: 'requests' }]);
  for (const operation of ['list', 'install', 'uninstall']) {
    const result = invoke(['schema', 'python', 'package', operation]);
    assert.equal(result.status, 0, result.stderr);
    const contract = JSON.parse(result.stdout).data;
    assert.equal(contract.requires_studio, true);
    assert.equal(contract.supports_dry_run, operation !== 'list');
    assert.deepEqual(contract.effects, operation === 'list' ? ['read'] :
      ['modify_python_environment', 'write_app_dependencies']);
  }
  const names = ['xbot-cli', 'xbot-activity-dev', 'xbot-activity-fix'];
  function skillsJson(...args) {
    const result = invoke(['skills', ...args, '--json']);
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout).data;
  }
  function statuses(...args) {
    return Object.fromEntries(skillsJson('check', ...args).skills.map(skill => [skill.name, skill.status]));
  }
  function assertInstalled(base, data) {
    assert.deepEqual(data.skills.map(skill => skill.name), names);
    for (const bundled of data.skills) {
      const installedRoot = join(base, '.agents', 'skills', bundled.name);
      const sourceRoot = join(root, 'skills', bundled.name);
      assert.equal(bundled.path, installedRoot);
      const expected = skillFiles(sourceRoot);
      assert.deepEqual(skillFiles(installedRoot), expected);
      assert.deepEqual(bundled.files.map(file =>
        relative(installedRoot, file).replaceAll('\\', '/')).sort(), expected);
      for (const file of expected) {
        assert.deepEqual(readFileSync(join(installedRoot, file)), readFileSync(join(sourceRoot, file)),
          `Installed ${bundled.name} resource differs: ${file}`);
      }
    }
  }

  // Simulate files left in node_modules by an older install. The EXE is authoritative.
  const stale = join(packageRoot, 'skills', 'xbot-cli');
  mkdirSync(stale, { recursive: true });
  writeFileSync(join(stale, 'SKILL.md'), 'stale copy');
  assert.deepEqual(skillsJson('list').skills.map(skill => skill.name).sort(), [...names].sort());
  const source = join(root, 'skills', 'xbot-cli');
  assert.equal(skillsJson('read', 'xbot-cli').content, readFileSync(join(source, 'SKILL.md'), 'utf8'));
  const reference = 'references/operations.md';
  assert.equal(skillsJson('read', 'xbot-cli', reference).content, readFileSync(join(source, reference), 'utf8'));
  assert.deepEqual(statuses(), Object.fromEntries(names.map(name => [name, 'missing'])));
  assert.ok(!existsSync(join(workdir, '.agents')));
  const legacy = invoke(['install', '--skills', '--json']);
  assert.equal(legacy.status, 0, legacy.stderr);
  const installed = JSON.parse(legacy.stdout).data;
  assertInstalled(workdir, installed);
  assert.deepEqual(installed.files, installed.skills[0].files);
  assertInstalled(home, skillsJson('install', '--global'));

  const local = join(workdir, '.agents', 'skills', 'xbot-cli');
  const prompt = '自定义说明\n';
  writeFileSync(join(local, 'SKILL.md'), prompt);
  const current = Object.fromEntries(names.map(name => [name, 'current']));
  assert.deepEqual(statuses(), { ...current, 'xbot-cli': 'modified' });
  assert.deepEqual(statuses('--global'), current);
  assert.equal(skillsJson('update', '--dry-run', '--force').dry_run, true);
  for (const args of [['skills', 'update'], ['install', '--skills', '--yes']]) {
    const blocked = invoke([...args, '--json']);
    assert.notEqual(blocked.status, 0);
    assert.equal(JSON.parse(blocked.stderr).error.code, 'SKILL_CONFLICT');
    assert.equal(readFileSync(join(local, 'SKILL.md'), 'utf8'), prompt);
  }
  assert.ok(!existsSync(join(workdir, '.agents', 'skill-backups')));
  const updated = skillsJson('update', '--force');
  const backup = updated.backups.find(item => item.name === 'xbot-cli');
  assert.ok(backup, 'forced Skill update must retain a backup');
  assert.equal(readFileSync(join(backup.path, 'SKILL.md'), 'utf8'), prompt);
  assertInstalled(workdir, updated);
  assert.deepEqual(statuses(), current);
  assertInstalled(home, skillsJson('update', '--global'));

  // An EXE copied out of the npm directory still works without Node or local assets.
  const standalone = join(scratch, 'xbot-cli.exe');
  copyFileSync(join(packageRoot, 'native', 'win32-x64', 'xbot-cli.exe'), standalone);
  const offline = run(standalone, ['install', '--skills', '--json'], {
    cwd: scratch, env: cliEnv, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
  });
  assertInstalled(scratch, JSON.parse(offline.stdout).data);
  const nativeSchema = invoke(['schema', 'win32', 'snapshot']);
  assert.equal(nativeSchema.status, 0, nativeSchema.stderr);
  const nativeContract = JSON.parse(nativeSchema.stdout).data;
  assert.equal(nativeContract.context, 'windows_uia');
  assert.equal(nativeContract.requires_studio, false);
  assert.deepEqual(nativeContract.effects, ['read', 'write_snapshot']);
  const digest = createHash('sha256').update(readFileSync(tarball)).digest('hex');
  console.log(`Package installation verified: ${relative(root, tarball)}`);
  console.log(`SHA256 ${digest}`);
} finally {
  const safeRoot = resolve(tmpdir());
  const target = resolve(scratch);
  if (!target.startsWith(`${safeRoot}\\`) || !target.includes('xbot-cli package test ')) {
    throw new Error(`Refusing to remove unexpected test directory: ${target}`);
  }
  rmSync(target, { recursive: true, force: true });
}
