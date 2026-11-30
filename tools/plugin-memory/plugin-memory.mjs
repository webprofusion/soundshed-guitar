#!/usr/bin/env node
// Measures the plugin's memory with no editor open: builds plugin-memory.exe when its source is
// newer than the exe, then runs it against a CLAP build.
//
//   node tools/plugin-memory/plugin-memory.mjs [--clap PATH] [--real-profile] [-- probe options]
//
// Probe options pass straight through: --instances N, --seconds S, --rate HZ, --block N,
// --state FILE, --save-state FILE. See README.md. Windows only (it drives vcvars64.bat).
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..', '..');
const fwd = (p) => p.replace(/\\/g, '/');

if (process.platform !== 'win32') {
  console.error('plugin-memory is Windows only');
  process.exit(2);
}

const args = process.argv.slice(2);
const split = args.indexOf('--');
const own = split < 0 ? args : args.slice(0, split);
const passThrough = split < 0 ? [] : args.slice(split + 1);
const realProfile = own.includes('--real-profile');
const clapIndex = own.indexOf('--clap');
const clap = resolve(
  clapIndex >= 0 ? own[clapIndex + 1] : join(repo, 'juce/builds/SoundshedGuitar_artefacts/Release/CLAP/Soundshed Guitar.clap'),
);
if (!existsSync(clap)) {
  console.error(`No CLAP at ${clap}\nBuild it: cmake --build juce/builds --config Release --target SoundshedGuitar_CLAP`);
  process.exit(2);
}

function findVs() {
  if (process.env.SSG_VS_ROOT) return process.env.SSG_VS_ROOT;
  const vswhere = 'C:/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe';
  if (existsSync(vswhere)) {
    const query = ['-latest', '-prerelease', '-products', '*', '-property', 'installationPath'];
    const r = spawnSync(vswhere, [...query, '-requires', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64'], {
      encoding: 'utf8',
    });
    const p = r.stdout.trim().split(/\r?\n/)[0];
    if (p) return p;
  }
  throw new Error('Visual Studio not found: set SSG_VS_ROOT to its installation folder');
}

const out = join(here, 'build');
const exe = join(out, 'plugin-memory.exe');
const source = join(here, 'plugin-memory.cpp');
mkdirSync(out, { recursive: true });

if (!existsSync(exe) || statSync(exe).mtimeMs < statSync(source).mtimeMs) {
  const vs = findVs();
  const clapInclude = join(repo, 'juce/modules/clap-juce-extensions/clap-libs/clap/include');
  const bat = join(out, 'build.bat');
  writeFileSync(
    bat,
    [
      '@echo off',
      `call "${fwd(vs)}/VC/Auxiliary/Build/vcvars64.bat" >nul 2>&1`,
      `cd /d "${fwd(out)}"`,
      `cl /nologo /std:c++20 /EHsc /O2 /MD /I "${fwd(clapInclude)}" "${fwd(source)}" /Fe:plugin-memory.exe psapi.lib user32.lib winmm.lib || exit /b 1`,
      '',
    ].join('\r\n'),
  );
  const r = spawnSync('cmd.exe', ['/d', '/c', bat], { stdio: 'inherit' });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

// The core resolves its data root (settings, presets, document store) from APPDATA. A fresh
// profile measures the factory default preset and leaves the real profile alone; JUCE's own
// special locations (the startup log, the resource root) still come from the OS.
const env = { ...process.env };
if (!realProfile) {
  const profile = join(out, 'profile');
  rmSync(profile, { recursive: true, force: true });
  mkdirSync(profile, { recursive: true });
  env.APPDATA = profile;
  console.log(`plugin data root: ${profile} (fresh; pass --real-profile to use your own)`);
} else {
  console.log('plugin data root: your real profile (the plugin may write settings to it)');
}

const r = spawnSync(exe, [clap, ...passThrough], { stdio: 'inherit', env });
process.exit(r.status ?? 1);
