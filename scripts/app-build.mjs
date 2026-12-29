#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const rootDir = path.resolve(fileURLToPath(import.meta.url), '../..');
const tauriCliPath = require.resolve('@tauri-apps/cli/tauri.js');
const unsignedConfigRel = path.join('src-tauri', 'tauri.unsigned.conf.json');
const signingEnvVars = [
  'TAURI_SIGNING_PRIVATE_KEY',
  'TAURI_SIGNING_PRIVATE_KEY_PATH',
  'TAURI_PRIVATE_KEY',
  'TAURI_PRIVATE_KEY_PATH',
];

const rawArgs = process.argv.slice(2);
const allowUnsigned = rawArgs.includes('--allow-unsigned');
const passthroughArgs = rawArgs.filter((arg) => arg !== '--allow-unsigned');

const hasSigningKey = signingEnvVars.some(
  (name) => typeof process.env[name] === 'string' && process.env[name].trim().length > 0,
);

const childEnv = { ...process.env };
const cliArgs = ['build', ...passthroughArgs];

if (!hasSigningKey) {
  if (!allowUnsigned) {
    console.error(
      'TAURI_SIGNING_PRIVATE_KEY is not configured. Set a signing key or pass --allow-unsigned for a local unsigned build.',
    );
    process.exit(1);
  }

  for (const name of [
    ...signingEnvVars,
    'TAURI_SIGNING_PRIVATE_KEY_PASSWORD',
    'TAURI_PRIVATE_KEY_PASSWORD',
  ]) {
    delete childEnv[name];
  }

  const msg =
    'TAURI_SIGNING_PRIVATE_KEY is not configured; building unsigned artifacts (--allow-unsigned).';
  console.log(process.env.GITHUB_ACTIONS === 'true' ? `::warning::${msg}` : `note: ${msg}`);
  cliArgs.push('--config', unsignedConfigRel, '--no-sign');
}

console.log(`$ tauri ${cliArgs.join(' ')}`);
const result = spawnSync(process.execPath, [tauriCliPath, ...cliArgs], {
  cwd: rootDir,
  stdio: 'inherit',
  env: childEnv,
});

if (result.error) {
  console.error(`Failed to run Tauri CLI build: ${result.error.message}`);
  process.exit(1);
}

process.exit(result.status ?? 1);
