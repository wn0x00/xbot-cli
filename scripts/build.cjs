'use strict';

const { createHash } = require('node:crypto');
const { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } = require('node:fs');
const { dirname, join } = require('node:path');
const { homedir } = require('node:os');
const { root, target, nativePath, run, checkVersions } = require('./common.cjs');

if (process.platform !== 'win32' || process.arch !== 'x64') {
  throw new Error('Build the npm package on Windows x64 with the MSVC Rust toolchain.');
}
checkVersions();

// npm ships skills/ directly. Only an explicit full build needs to refresh
// the offline copy embedded in a standalone executable.
const stamp = join(root, 'target', 'npm-native.sha256');
function listFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile())
    .map(entry => join(entry.parentPath, entry.name).slice(root.length + 1))
    .filter(rel => !rel.replaceAll('\\', '/').startsWith('payload/shim/target/'))
    .sort();
}

function nativeFingerprint() {
  const hash = createHash('sha256');
  const sources = [...listFiles(join(root, 'src')), ...listFiles(join(root, 'payload'))].sort();
  for (const file of ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml',
    'build.rs', 'scripts/build.cjs', 'scripts/common.cjs', 'scripts/build-payload.ps1',
    'docs/platform-api-reference.json', ...sources]) {
    const data = readFileSync(join(root, file));
    hash.update(`${file}\0${data.length}\0`).update(data);
  }
  return hash.update(readFileSync(nativePath)).digest('hex');
}

if (process.env.npm_lifecycle_event === 'prepack' && existsSync(nativePath) &&
    existsSync(stamp) && readFileSync(stamp, 'utf8') === nativeFingerprint()) {
  require('./check-package.cjs');
  console.log('Reusing verified native executable for npm pack');
  return;
}

// Use deterministic release flags and avoid embedding the maintainer's local paths
// in dependency panic messages. Encoded flags preserve paths containing spaces.
const flags = [
  '-C', 'target-feature=+crt-static',
  `--remap-path-prefix=${homedir()}=/build/home`,
  `--remap-path-prefix=${process.env.CARGO_HOME || join(homedir(), '.cargo')}=/build/cargo`,
  `--remap-path-prefix=${root}=/build/xbot-cli`,
];
run('cargo', ['build', '--release', '--locked', '--target', target], {
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') },
});
const metadata = JSON.parse(run('cargo', ['metadata', '--no-deps', '--format-version', '1'], {
  encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
}).stdout);
mkdirSync(dirname(nativePath), { recursive: true });
copyFileSync(join(metadata.target_directory, target, 'release', 'xbot-cli.exe'), nativePath);
require('./check-package.cjs');
mkdirSync(dirname(stamp), { recursive: true });
writeFileSync(stamp, nativeFingerprint());
console.log(`Built ${target} npm executable relative to ${root}`);
