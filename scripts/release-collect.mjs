#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.resolve(fileURLToPath(import.meta.url), '../..');
const targetDir = path.join(rootDir, 'src-tauri', 'target');
const releaseDir = path.join(rootDir, 'release');
const packageJsonPath = path.join(rootDir, 'package.json');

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

function resolveRepo(pkg) {
  if (process.env.GITHUB_REPOSITORY) {
    const [owner, repo] = process.env.GITHUB_REPOSITORY.split('/');
    if (owner && repo) return { owner, repo };
  }
  const match = pkg.repository?.url?.match(/github\.com[/:]([^/]+)\/([^/.]+)/);
  return match ? { owner: match[1], repo: match[2] } : { owner: 'Pandipipas', repo: 'scoreko' };
}

const pkg = JSON.parse(fs.readFileSync(packageJsonPath, 'utf-8'));
const version = pkg.version;
const { owner, repo } = resolveRepo(pkg);

fs.mkdirSync(releaseDir, { recursive: true });
console.log(`Collecting Scoreko v${version} (${owner}/${repo}) artifacts into release/`);

const bundleRoots = [
  path.join(targetDir, 'release', 'bundle'),
  path.join(targetDir, 'x86_64-pc-windows-msvc', 'release', 'bundle'),
  path.join(targetDir, 'x86_64-pc-windows-gnu', 'release', 'bundle'),
  path.join(targetDir, 'x86_64-unknown-linux-gnu', 'release', 'bundle'),
];

const bundleSpecs = [
  { subdir: 'nsis', ext: '.exe', destName: `Scoreko-setup-${version}.exe` },
  { subdir: 'appimage', ext: '.AppImage', destName: `Scoreko-${version}.AppImage` },
  { subdir: 'deb', ext: '.deb', destName: `scoreko_${version}_amd64.deb` },
  { subdir: 'rpm', ext: '.rpm', destName: `scoreko-${version}-1.x86_64.rpm` },
];

for (const root of bundleRoots) {
  if (!fs.existsSync(root)) continue;
  for (const spec of bundleSpecs) {
    for (const src of findFiles(path.join(root, spec.subdir), (n) => n.endsWith(spec.ext))) {
      const dest = path.join(releaseDir, spec.destName);
      fs.copyFileSync(src, dest);
      console.log(`  copied ${spec.destName}`);

      const sigSrc = fs.existsSync(`${src}.sig`) ? `${src}.sig` : null;
      if (sigSrc) {
        fs.copyFileSync(sigSrc, `${dest}.sig`);
        console.log(`  copied ${spec.destName}.sig`);
      }
    }
  }
}

const latestJsonPath = path.join(releaseDir, 'latest.json');
let platforms = {};
if (fs.existsSync(latestJsonPath)) {
  try {
    platforms = JSON.parse(fs.readFileSync(latestJsonPath, 'utf-8')).platforms ?? {};
  } catch {
    platforms = {};
  }
}

const releaseTag = process.env.GITHUB_REF_NAME?.startsWith('v')
  ? process.env.GITHUB_REF_NAME
  : `v${version}`;
const baseUrl = `https://github.com/${owner}/${repo}/releases/download/${releaseTag}`;

const winSig = readUpdaterSignature(path.join(releaseDir, `Scoreko-setup-${version}.exe.sig`));
if (winSig) {
  const entry = { signature: winSig, url: `${baseUrl}/Scoreko-setup-${version}.exe` };
  platforms['windows-x86_64'] = entry;
  platforms['windows-x86_64-nsis'] = entry;
}

const linSig = readUpdaterSignature(path.join(releaseDir, `Scoreko-${version}.AppImage.sig`));
if (linSig) {
  const entry = { signature: linSig, url: `${baseUrl}/Scoreko-${version}.AppImage` };
  platforms['linux-x86_64'] = entry;
  platforms['linux-x86_64-appimage'] = entry;
}

if (Object.keys(platforms).length > 0) {
  const manifest = {
    version: `v${version}`,
    notes: `Scoreko Release v${version}`,
    pub_date: new Date().toISOString(),
    platforms,
  };
  fs.writeFileSync(latestJsonPath, JSON.stringify(manifest, null, 2) + '\n', 'utf-8');
  console.log(`ok  latest.json (${Object.keys(platforms).join(', ')})`);
} else {
  console.log('note: no .sig files found, skipping latest.json');
}
