'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const root = path.resolve(__dirname, '../..');
const cli = path.join(root, 'native/win32-x64/xbot-cli.exe');
const appId = '12345678-1234-1234-1234-123456789abc';

function invoke(args, input) {
  return spawnSync(cli, args, {
    encoding: 'utf8',
    input,
    windowsHide: true,
    env: {
      ...process.env,
      XBOT_SHELL_CLI: 'missing-backend-for-offline-parameter-tests.exe',
      XBOT_MCP_ENDPOINT: 'http://127.0.0.1:1/unavailable',
    },
  });
}

test('extended parameter preview, schema, guide, and fail-closed catalog stay offline', () => {
  const result = invoke(
    [
      'flow', 'params', 'set', 'process2', '--operations', '-',
      '--expect-app', appId, '--dry-run', '--json',
    ],
    JSON.stringify([
      { op: 'upsert', name: 'items', type: 'list', direction: 'In' },
      { op: 'upsert', name: 'page', type: 'xbot._web.browser.WebBrowser', direction: 'In' },
    ]),
  );
  assert.equal(result.status, 0, result.stderr);
  const preview = JSON.parse(result.stdout).data;
  assert.equal(preview.validation.runtime, 'not_checked');
  assert.equal(preview.arguments.operations[0].type, 'list');

  const schema = JSON.parse(invoke(['schema', 'flow', 'params', 'set']).stdout).data;
  assert.deepEqual(schema.effects, ['write']);
  assert.deepEqual(schema.backend_effects.legacy, ['write_files', 'save_existing_edits', 'reload_studio_app']);
  assert.deepEqual(schema.backend_effects.copilot, ['write', 'save_studio_app']);
  assert.equal(schema.dynamic_schema_hint, 'xbot-cli flow params types --json');
  assert.equal(schema.input_shapes.operations.schema.oneOf[0].items.then.properties.type.type, 'string');

  const catalogSchema = JSON.parse(invoke(['schema', 'flow', 'params', 'types']).stdout).data;
  assert.equal(catalogSchema.requires_studio, false);
  assert.match(invoke(['flow', 'params', '--help']).stdout, /types/);

  const missingCatalog = invoke(['flow', 'params', 'types', '--json']);
  assert.equal(missingCatalog.status, 3);
  assert.equal(JSON.parse(missingCatalog.stderr).error.code, 'PARAMETER_RUNTIME_MISSING');

  const rejected = invoke(
    ['flow', 'params', 'set', 'process2', '--operations', '-', '--dry-run', '--json'],
    JSON.stringify([{ op: 'upsert', name: 'invalid', type: 'password', direction: 'In' }]),
  );
  assert.notEqual(rejected.status, 0);
  assert.match(rejected.stderr, /password/);

  const guide = invoke(['guide', 'flow-parameters']);
  assert.equal(guide.status, 0, guide.stderr);
  assert.match(guide.stdout, /readback_verified/);
});
