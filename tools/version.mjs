import { readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('../', import.meta.url)));
const args = process.argv.slice(2);
const flags = args.filter(arg => arg.startsWith('--'));
const levels = args.filter(arg => !arg.startsWith('--'));
const level = levels[0] ?? 'patch';
const validVersion = value => typeof value === 'string' && value === value.trim()
  && /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(value);
if (levels.length > 1 || flags.length > 1 || flags.some(arg => !['--build', '--no-build'].includes(arg))
    || (level === 'current' && flags.length)
    || (!['current', 'patch', 'minor', 'major'].includes(level) && !validVersion(level))) {
  throw Error('Usage: version:bump [current | patch | minor | major | X.Y.Z] [--build | --no-build]');
}
const fields = [
  ['package.json', /(^  "version":\s*")([^"]+)(")/m],
  ['package-lock.json', /(^  "version":\s*")([^"]+)(")/m],
  ['package-lock.json', /(^    "":\s*\{[^}]*?\n      "version":\s*")([^"]+)(")/m],
  ['src-tauri/tauri.conf.json', /(^  "version":\s*")([^"]+)(")/m],
  ['src-tauri/Cargo.toml', /(^\[package\][^\[]*?\nversion\s*=\s*")([^"]+)(")/m],
  ['src-tauri/Cargo.lock', /(\[\[package\]\]\s*name = "toolniblet"\s*version = ")([^"]+)(")/],
];
const paths = new Set(fields.map(([path]) => path));
const originals = new Map([...paths].map(path => [path, readFileSync(path, 'utf8')]));
const versions = fields.map(([path, pattern]) => originals.get(path).match(pattern)?.[2]);
const current = versions[0];
const mismatch = versions.findIndex(value => !validVersion(value) || value !== current);
if (mismatch !== -1) throw Error('Project version is missing, invalid, or out of sync in ' + fields[mismatch][0]);
if (level === 'current') {
  console.log(current);
} else {
  const parts = current.split('.').map(BigInt);
  const index = ['major', 'minor', 'patch'].indexOf(level);
  const next = index < 0 ? level : parts
    .map((part, i) => i === index ? part + 1n : i > index ? 0n : part)
    .join('.');
  const updates = new Map(originals);
  for (const [path, pattern] of fields) updates.set(path, updates.get(path).replace(pattern, (_, prefix, version, suffix) => prefix + next + suffix));
  const touched = [];
  try {
    for (const [path, content] of updates) {
      if (content === originals.get(path)) continue;
      touched.push(path);
      writeFileSync(path, content);
    }
  } catch (error) {
    for (const path of touched.reverse()) writeFileSync(path, originals.get(path));
    throw error;
  }
  console.log(current + ' -> ' + next);
  if (flags.includes('--build')) {
    const build = spawnSync(process.execPath, [
      'node_modules/@tauri-apps/cli/tauri.js', 'build', '--', '--locked',
    ], { stdio: 'inherit' });
    if (build.error) throw build.error;
    process.exitCode = build.status ?? 1;
  }
}

