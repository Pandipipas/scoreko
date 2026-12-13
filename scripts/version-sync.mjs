#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.resolve(fileURLToPath(import.meta.url), '../..');
const packageJsonPath = path.join(rootDir, 'package.json');
const cargoTomlPath = path.join(rootDir, 'src-tauri', 'Cargo.toml');
const tauriConfPath = path.join(rootDir, 'src-tauri', 'tauri.conf.json');

const isCheck = process.argv.includes('--check');

const pkg = JSON.parse(fs.readFileSync(packageJsonPath, 'utf-8'));
const targetVersion = pkg.version;
if (!targetVersion) {
  console.error("package.json is missing a 'version' field");
  process.exit(1);
}

let hasMismatch = false;

function syncTextVersion(filePath, label, pattern) {
  if (!fs.existsSync(filePath)) return;
  const content = fs.readFileSync(filePath, 'utf-8');
  const match = content.match(pattern);
  if (!match) {
    console.error(`${label} is missing a version field`);
    hasMismatch = true;
    return;
  }

  const current = match[2];
  if (current === targetVersion) {
    console.log(`ok  ${label} (${targetVersion})`);
    return;
  }

  if (isCheck) {
    console.error(`err ${label} is ${current}, package.json is ${targetVersion}`);
    hasMismatch = true;
    return;
  }

  fs.writeFileSync(filePath, content.replace(pattern, `$1"${targetVersion}"`), 'utf-8');
  console.log(`ok  ${label} updated to ${targetVersion}`);
}

syncTextVersion(cargoTomlPath, 'Cargo.toml', /(\[package\][\s\S]*?version\s*=\s*)"([^"]+)"/);

if (fs.existsSync(tauriConfPath)) {
  const tauriConfig = JSON.parse(fs.readFileSync(tauriConfPath, 'utf-8'));
  if (tauriConfig.version === '../package.json' || tauriConfig.version === targetVersion) {
    console.log(`ok  tauri.conf.json (${tauriConfig.version})`);
  } else if (isCheck) {
    console.error(
      `err tauri.conf.json is ${tauriConfig.version}, package.json is ${targetVersion}`,
    );
    hasMismatch = true;
  } else {
    tauriConfig.version = targetVersion;
    fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConfig, null, 2) + '\n', 'utf-8');
    console.log(`ok  tauri.conf.json updated to ${targetVersion}`);
  }
}

if (isCheck && hasMismatch) {
  console.error('Version check failed. Run `npm run version:sync` to fix.');
  process.exit(1);
}

console.log(`ok  All versions in sync (v${targetVersion})`);
