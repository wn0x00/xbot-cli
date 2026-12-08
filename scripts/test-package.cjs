'use strict';

const assert = require('node:assert/strict');
const { mkdirSync, mkdtempSync, existsSync, readFileSync, readdirSync, rmSync, writeFileSync } = require('node:fs');
const { join, resolve, relative } = require('node:path');
const { tmpdir } = require('node:os');
const { createHash } = require('node:crypto');
const { spawnSync } = require('node:child_process');
const { root, manifest, run, npm } = require('./common.cjs');

run(process.execPath, [join(__dirname, 'build.cjs')]);
const dist = join(root, 'dist');
mkdirSync(dist, { recursive: true });
const packed = JSON.parse(npm(['pack', '--ignore-scripts', '--json', '--pack-destination', dist], {
  encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
}).stdout)[0];
const expected = ['LICENSE', 'README.md', 'bin/xbot-cli.cjs', 'native/win32-x64/xbot-cli.exe', 'package.json', 'scripts/preinstall.cjs'].sort();
assert.deepEqual(packed.files.map(file => file.path).sort(), expected, 'Unexpected npm package content');
const tarball = join(dist, packed.filename);
const scratch = mkdtempSync(join(tmpdir(), 'xbot-cli package test '));
const prefix = join(scratch, 'install prefix');
const workdir = join(scratch, 'user workspace');
mkdirSync(workdir, { recursive: true });
mkdirSync(prefix, { recursive: true });
writeFileSync(join(prefix, 'xbot.cmd'), '@echo off\r\nrem legacy shim for @guanzhu.me/xbot-cli\r\n');

try {
  // Exercise the real preinstall lifecycle inside this isolated npm prefix.
  npm(['install', '--global', '--prefix', prefix, '--offline', '--no-audit', '--no-fund', tarball]);
  const launcher = join(prefix, 'node_modules', ...manifest.name.split('/'), 'bin', 'xbot-cli.cjs');
  assert.ok(!existsSync(join(prefix, 'xbot.cmd')), '0.8.2 起不再创建 xbot shim');
  for (const command of ['xbot-cli']) {
    const shim = join(prefix, `${command}.cmd`);
    assert.ok(existsSync(shim), `npm must create ${command}.cmd`);
    function invokeShim(args) {
      const quotedArgs = args.map(arg => `'${arg.replaceAll("'", "''")}'`).join(' ');
      return run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
        `& '${shim.replaceAll("'", "''")}' ${quotedArgs}; exit $LASTEXITCODE`], {
        cwd: workdir, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
        env: { ...process.env, XBOT_SHELL_CLI: join(scratch, 'missing-backend.exe') },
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
    assert.equal(webData.snapshot_after, true);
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
    const clientSchema = JSON.parse(invokeShim(['schema', 'client', 'info']).stdout).data;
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
      env: { ...process.env, XBOT_SHELL_CLI: join(scratch, 'missing-backend.exe') },
    });
    assert.ifError(result.error);
    return result;
  }
  assert.equal(invoke(['--version']).stdout.trim(), `xbot-cli ${manifest.version}`);
  const maintenance = invoke(['maintenance', 'resources', '--json']);
  assert.equal(maintenance.status, 0, maintenance.stderr);
  assert.equal(JSON.parse(maintenance.stdout).data.resources.length, 13);
  const collectionModule = join(workdir, 'collection-module.py');
  const exported = invoke(['maintenance', 'export', 'collection-module', '--out', collectionModule, '--json']);
  assert.equal(exported.status, 0, exported.stderr);
  assert.equal(JSON.parse(exported.stdout).data.executed, false);
  assert.deepEqual(readFileSync(collectionModule), readFileSync(join(root, 'src/maintenance/assets/collection-compat.py')));
  const policyTemplate = join(workdir, 'metadata-policy.json');
  const policyExport = invoke(['maintenance', 'export', 'metadata-policy', '--out', policyTemplate, '--json']);
  assert.equal(policyExport.status, 0, policyExport.stderr);
  assert.equal(JSON.parse(readFileSync(policyTemplate, 'utf8')).schema_version, 1);
  assert.equal(existsSync(join(workdir, '.agents')), false, 'Maintenance must work without installed Skills');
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
  const parameterGuide = invoke(['guide', 'flow-parameters', '--json']);
  assert.equal(parameterGuide.status, 0, parameterGuide.stderr);
  assert.equal(JSON.parse(parameterGuide.stdout).data.markdown,
    readFileSync(join(root, 'docs/flow-parameters.md'), 'utf8'));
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
  const skill = invoke(['install', '--skills', '--json']);
  assert.equal(skill.status, 0, skill.stderr);
  const skillRoot = join(workdir, '.agents', 'skills', 'xbot-cli');
  const sourceSkillRoot = join(root, 'skills', 'xbot-cli');
  function skillFiles(directory, prefix = '') {
    return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
      const path = prefix ? `${prefix}/${entry.name}` : entry.name;
      return entry.isDirectory() ? skillFiles(join(directory, entry.name), path) : [path];
    }).sort();
  }
  const expectedSkillFiles = skillFiles(sourceSkillRoot);
  assert.deepEqual(skillFiles(skillRoot), expectedSkillFiles);
  assert.deepEqual(JSON.parse(skill.stdout).data.files.map(path =>
    relative(skillRoot, path).replaceAll('\\', '/')).sort(), expectedSkillFiles);
  for (const file of expectedSkillFiles) {
    assert.deepEqual(readFileSync(join(skillRoot, file)), readFileSync(join(sourceSkillRoot, file)),
      `Installed Skill resource differs: ${file}`);
  }
  const bundledSkills = JSON.parse(skill.stdout).data.skills;
  assert.deepEqual(bundledSkills.map(skill => skill.name), ['xbot-cli', 'xbot-activity-dev', 'xbot-activity-fix']);
  for (const bundled of bundledSkills) {
    const installedRoot = join(workdir, '.agents', 'skills', bundled.name);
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
  const standardsGuide = invoke(['guide', 'development-standards', '--json']);
  assert.equal(standardsGuide.status, 0, standardsGuide.stderr);
  assert.equal(JSON.parse(standardsGuide.stdout).data.markdown,
    readFileSync(join(root, 'skills', 'xbot-activity-dev', 'SKILL.md'), 'utf8'));
  assert.match(invoke(['guide', 'cli-contract']).stdout, /^# /);
  for (const [topic, resource] of [
    ['maintenance-runtime', 'docs/maintenance-runtime.md'],
    ['flow-mapping', 'docs/xbot-visual-to-xbot.md'],
    ['locator-contracts', 'docs/locator-maintenance.md'],
    ['uia-contracts', 'docs/uia-maintenance.md'],
    ['cli-doc', 'skills/xbot-cli/SKILL.md'],
    ['activity-dev', 'skills/xbot-activity-dev/SKILL.md'],
    ['activity-fix', 'skills/xbot-activity-fix/SKILL.md'],
    ['activity-metadata', 'skills/xbot-activity-dev/references/metadata.md'],
    ['maintenance', 'skills/xbot-activity-fix/SKILL.md'],
    ['element-preconditions', 'skills/xbot-activity-fix/SKILL.md'],
    ['run-existing', 'skills/xbot-cli/references/operations.md'],
    ['development-standards', 'skills/xbot-activity-dev/SKILL.md'],
    ['automation-routing', 'skills/xbot-activity-fix/SKILL.md'],
    ['web-module', 'skills/xbot-activity-fix/references/web-repair.md'],
    ['win-design', 'skills/xbot-activity-fix/references/windows-repair.md'],
    ['win-repair', 'skills/xbot-activity-fix/references/windows-repair.md'],
    ['cli-contract', 'skills/xbot-cli/references/operations.md'],
    ['codeflow', 'skills/xbot-activity-dev/SKILL.md'],
    ['python-packages', 'skills/xbot-cli/references/operations.md'],
    ['visualflow', 'skills/xbot-cli/references/operations.md'],
    ['mcp', 'skills/xbot-cli/references/operations.md'],
    ['flow-parameters', 'docs/flow-parameters.md'],
    ['browser', 'skills/xbot-cli/references/operations.md'],
    ['recovery', 'skills/xbot-activity-fix/SKILL.md'],
    ['locator-repair', 'skills/xbot-activity-fix/references/web-repair.md'],
    ['locator-usage', 'skills/xbot-activity-fix/references/web-repair.md'],
    ['collection-repair', 'skills/xbot-activity-fix/references/web-repair.md'],
    ['oapi', 'skills/xbot-cli/references/operations.md'],
    ['platform', 'skills/xbot-cli/references/operations.md'],
  ]) {
    const result = invoke(['guide', topic, '--json']);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(JSON.parse(result.stdout).data.markdown,
      readFileSync(join(root, resource), 'utf8'), `Stale embedded guide: ${topic}`);
  }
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
