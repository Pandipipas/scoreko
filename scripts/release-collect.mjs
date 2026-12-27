#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const defaultRootDir = path.resolve(fileURLToPath(import.meta.url), '../..');

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function findFiles(dir, predicate) {
  if (!fs.existsSync(dir)) return [];
  const results = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...findFiles(fullPath, predicate));
    } else if (entry.isFile() && predicate(entry.name)) {
      results.push(fullPath);
    }
  }
  return results;
}

function readUpdaterSignature(sigPath) {
  if (!fs.existsSync(sigPath)) return null;
  const raw = fs.readFileSync(sigPath, 'utf-8').trim();
  if (!raw) return null;
  // tauri updater v2 wants the raw minisign block base64-encoded
  return raw.startsWith('untrusted comment') || raw.includes('\n')
    ? Buffer.from(raw, 'utf-8').toString('base64')
    : raw;
}

function resolveRepo(pkg, env) {
  if (env.GITHUB_REPOSITORY) {
    const [owner, repo] = env.GITHUB_REPOSITORY.split('/');
    if (owner && repo) return { owner, repo };
  }
  const match = pkg.repository?.url?.match(/github\.com[/:]([^/]+)\/([^/.]+)/);
  return match ? { owner: match[1], repo: match[2] } : { owner: 'Pandipipas', repo: 'scoreko' };
}

export function collectRelease({ rootDir = defaultRootDir, env = process.env } = {}) {
  const targetDir = path.join(rootDir, 'src-tauri', 'target');
  const releaseDir = path.join(rootDir, 'release');
  const packageJsonPath = path.join(rootDir, 'package.json');

  const pkg = JSON.parse(fs.readFileSync(packageJsonPath, 'utf-8'));
  const version = pkg.version;
  const { owner, repo } = resolveRepo(pkg, env);
  const rpmVersionRe = new RegExp(`-${escapeRegExp(version)}-\\d+\\.`);

  fs.mkdirSync(releaseDir, { recursive: true });
  console.log(`Collecting Scoreko v${version} (${owner}/${repo}) artifacts into release/`);

  const bundleRoots = [
    path.join(targetDir, 'release', 'bundle'),
    path.join(targetDir, 'x86_64-pc-windows-msvc', 'release', 'bundle'),
    path.join(targetDir, 'x86_64-pc-windows-gnu', 'release', 'bundle'),
    path.join(targetDir, 'x86_64-unknown-linux-gnu', 'release', 'bundle'),
  ];

  const bundleSpecs = [
    {
      subdir: 'nsis',
      destName: `Scoreko-setup-${version}.exe`,
      requiresSig: true,
      match: (name) => name.includes(`_${version}_`) && name.endsWith('.exe'),
    },
    {
      subdir: 'appimage',
      destName: `Scoreko-${version}.AppImage`,
      requiresSig: true,
      match: (name) => name.includes(`_${version}_`) && name.endsWith('.AppImage'),
    },
    {
      subdir: 'deb',
      destName: `scoreko_${version}_amd64.deb`,
      requiresSig: false,
      match: (name) => name.includes(`_${version}_`) && name.endsWith('.deb'),
    },
    {
      subdir: 'rpm',
      destName: `scoreko-${version}-1.x86_64.rpm`,
      requiresSig: false,
      match: (name) => rpmVersionRe.test(name) && name.endsWith('.rpm'),
    },
  ];

  for (const spec of bundleSpecs) {
    const matches = bundleRoots.flatMap((root) =>
      findFiles(path.join(root, spec.subdir), spec.match),
    );
    if (matches.length === 0) continue;

    // pick newest if both default target/release and a target-triple dir exist
    matches.sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs);
    const src = matches[0];
    const dest = path.join(releaseDir, spec.destName);
    fs.copyFileSync(src, dest);
    console.log(`  copied ${spec.destName}`);

    const sigSrc = `${src}.sig`;
    if (fs.existsSync(sigSrc)) {
      fs.copyFileSync(sigSrc, `${dest}.sig`);
      console.log(`  copied ${spec.destName}.sig`);
    } else if (spec.requiresSig) {
      throw new Error(`Missing signature for ${spec.destName}: expected ${sigSrc}`);
    }
  }

  const releaseTag = env.GITHUB_REF_NAME?.startsWith('v') ? env.GITHUB_REF_NAME : `v${version}`;
  const baseUrl = `https://github.com/${owner}/${repo}/releases/download/${releaseTag}`;
  const platforms = {};

  const winArtifact = `Scoreko-setup-${version}.exe`;
  const winPath = path.join(releaseDir, winArtifact);
  const winSig = readUpdaterSignature(`${winPath}.sig`);
  if (fs.existsSync(winPath) && !winSig) {
    throw new Error(`Missing or empty signature for ${winArtifact}`);
  }
  if (winSig) {
    const entry = { signature: winSig, url: `${baseUrl}/${winArtifact}` };
    platforms['windows-x86_64'] = entry;
    platforms['windows-x86_64-nsis'] = entry;
  }

  const linArtifact = `Scoreko-${version}.AppImage`;
  const linPath = path.join(releaseDir, linArtifact);
  const linSig = readUpdaterSignature(`${linPath}.sig`);
  if (fs.existsSync(linPath) && !linSig) {
    throw new Error(`Missing or empty signature for ${linArtifact}`);
  }
  if (linSig) {
    const entry = { signature: linSig, url: `${baseUrl}/${linArtifact}` };
    platforms['linux-x86_64'] = entry;
    platforms['linux-x86_64-appimage'] = entry;
  }

  if (Object.keys(platforms).length === 0) {
    throw new Error('No updater .sig files found; refusing to finish without latest.json');
  }

  const manifest = {
    version: `v${version}`,
    notes: `Scoreko Release v${version}`,
    pub_date: new Date().toISOString(),
    platforms,
  };
  const latestJsonPath = path.join(releaseDir, 'latest.json');
  fs.writeFileSync(latestJsonPath, JSON.stringify(manifest, null, 2) + '\n', 'utf-8');
  console.log(`ok  latest.json (${Object.keys(platforms).join(', ')})`);

  return manifest;
}

const isMain =
  Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isMain) {
  try {
    collectRelease();
  } catch (err) {
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }
}
