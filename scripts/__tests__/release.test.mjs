import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { collectRelease } from '../release-collect.mjs';

const repoRoot = path.resolve(fileURLToPath(import.meta.url), '../../..');
const tempDirs = [];

function makeTempWorkspace(version = '0.8.0') {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'scoreko-release-test-'));
  tempDirs.push(dir);
  fs.writeFileSync(
    path.join(dir, 'package.json'),
    JSON.stringify({
      name: 'scoreko',
      version,
      repository: { url: 'git+https://github.com/Pandipipas/scoreko.git' },
    }),
  );
  return dir;
}

function writeFile(filePath, content, mtimeMs) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content);
  if (mtimeMs !== undefined) {
    const time = new Date(mtimeMs);
    fs.utimesSync(filePath, time, time);
  }
}

afterEach(() => {
  while (tempDirs.length > 0) {
    fs.rmSync(tempDirs.pop(), { recursive: true, force: true });
  }
});

describe('release scripts', () => {
  it('exits non-zero from app-build.mjs when no signing key is configured', () => {
    const env = { ...process.env };
    for (const key of [
      'TAURI_SIGNING_PRIVATE_KEY',
      'TAURI_SIGNING_PRIVATE_KEY_PATH',
      'TAURI_PRIVATE_KEY',
      'TAURI_PRIVATE_KEY_PATH',
    ]) {
      delete env[key];
    }

    const result = spawnSync(process.execPath, [path.join(repoRoot, 'scripts', 'app-build.mjs')], {
      cwd: repoRoot,
      env,
      encoding: 'utf-8',
    });

    expect(result.status).toBe(1);
    expect(result.stderr).toContain('TAURI_SIGNING_PRIVATE_KEY');
  });

  it('ignores stale versions, picks newest matching build, and builds latest.json fresh', () => {
    const root = makeTempWorkspace('0.8.0');
    const rawSig = 'untrusted comment: minisign signature\nRWRTESTSIG\n';

    writeFile(
      path.join(root, 'src-tauri/target/release/bundle/nsis/Scoreko_0.7.0_x64-setup.exe'),
      'stale-0.7.0',
      Date.now() + 10_000,
    );
    writeFile(
      path.join(root, 'src-tauri/target/release/bundle/nsis/Scoreko_0.7.0_x64-setup.exe.sig'),
      'stale-sig',
    );
    writeFile(
      path.join(root, 'src-tauri/target/release/bundle/nsis/Scoreko_0.8.0_x64-setup.exe'),
      'older-0.8.0',
      1_700_000_000_000,
    );
    writeFile(
      path.join(root, 'src-tauri/target/release/bundle/nsis/Scoreko_0.8.0_x64-setup.exe.sig'),
      'older-sig',
    );
    writeFile(
      path.join(
        root,
        'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Scoreko_0.8.0_x64-setup.exe',
      ),
      'newest-0.8.0',
      1_800_000_000_000,
    );
    writeFile(
      path.join(
        root,
        'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/Scoreko_0.8.0_x64-setup.exe.sig',
      ),
      rawSig,
    );
    writeFile(
      path.join(root, 'release/latest.json'),
      JSON.stringify({ platforms: { 'linux-x86_64': { signature: 'stale', url: 'stale' } } }),
    );

    const manifest = collectRelease({ rootDir: root, env: {} });

    expect(fs.readFileSync(path.join(root, 'release/Scoreko-setup-0.8.0.exe'), 'utf-8')).toBe(
      'newest-0.8.0',
    );
    expect(Object.keys(manifest.platforms)).toEqual(['windows-x86_64', 'windows-x86_64-nsis']);
    expect(manifest.platforms['windows-x86_64'].signature).toBe(
      Buffer.from(rawSig.trim(), 'utf-8').toString('base64'),
    );
  });

  it('fails collection when a matched updater installer is missing its .sig file', () => {
    const root = makeTempWorkspace('0.8.0');
    writeFile(
      path.join(root, 'src-tauri/target/release/bundle/appimage/Scoreko_0.8.0_amd64.AppImage'),
      'unsigned-appimage',
    );

    expect(() => collectRelease({ rootDir: root, env: {} })).toThrow(/Missing signature/);
  });

  it('fails collection when no signatures exist to generate latest.json', () => {
    const root = makeTempWorkspace('0.8.0');

    expect(() => collectRelease({ rootDir: root, env: {} })).toThrow(/No updater \.sig files/);
  });

  it('keeps bundled static/lib/purify.min.js in sync with installed dompurify', () => {
    const bundled = fs.readFileSync(path.join(repoRoot, 'static/lib/purify.min.js'), 'utf-8');
    const installed = fs.readFileSync(
      path.join(repoRoot, 'node_modules/dompurify/dist/purify.min.js'),
      'utf-8',
    );

    expect(bundled).toBe(installed);
  });
});
