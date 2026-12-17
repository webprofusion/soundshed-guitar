#!/usr/bin/env node
// build-rune-ui.mjs: build the Rune UI library that the app and plugins load into their own window
// (juce/source/RuneUiEditor.cpp). Only the library: not the standalone Rune program, nor its bridge.
//
// Usage: node tools/build-rune-ui.mjs --platform <name> --out <folder>
//   --platform  windows-x64, windows-arm64, macos-arm64, macos-x64, macos-universal, linux-x64 or
//               linux-arm64. Not 32-bit Windows, which Rune does not compile for.
//   --out       Folder to put the library in. An earlier one there goes first, so a failed build
//               leaves none behind to be shipped.
//
// build_windows.bat, build_macos.sh and build_linux.sh run this, then put the library in the
// installer or archive. It needs Rust (https://rustup.rs), and adds a missing target with rustup.
//
// It uses the dist profile, and leaves out what only the standalone program needs of Rune: the result
// is far smaller than what `cargo build --release` makes, and takes longer to build. CARGO_TARGET_DIR
// moves the build tree.

import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, rmSync, statSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CRATE = path.join(REPO, "nano-rune");

const WINDOWS_LIB = "soundshed_nano_rune_ui.dll";
const MACOS_LIB = "libsoundshed_nano_rune_ui.dylib";
const LINUX_LIB = "libsoundshed_nano_rune_ui.so";

// folder: where under --out it goes. An ARM64EC plugin cannot load an ARM64 library but can load an
// x64 one, so Windows on ARM ships both (installedRuneUiFolder in RuneUiEditor.cpp).
const PLATFORMS = {
  "windows-x64": { lib: WINDOWS_LIB, builds: [{ target: "x86_64-pc-windows-msvc", folder: "." }] },
  "windows-arm64": {
    lib: WINDOWS_LIB,
    builds: [
      { target: "aarch64-pc-windows-msvc", folder: "." },
      { target: "x86_64-pc-windows-msvc", folder: "x64" },
    ],
  },
  "macos-arm64": { lib: MACOS_LIB, builds: [{ target: "aarch64-apple-darwin", folder: "." }] },
  "macos-x64": { lib: MACOS_LIB, builds: [{ target: "x86_64-apple-darwin", folder: "." }] },
  // Both at the same place: joined into one file.
  "macos-universal": {
    lib: MACOS_LIB,
    builds: [
      { target: "aarch64-apple-darwin", folder: "." },
      { target: "x86_64-apple-darwin", folder: "." },
    ],
  },
  "linux-x64": { lib: LINUX_LIB, builds: [{ target: "x86_64-unknown-linux-gnu", folder: "." }] },
  "linux-arm64": { lib: LINUX_LIB, builds: [{ target: "aarch64-unknown-linux-gnu", folder: "." }] },
};

function fail(message) {
  console.error(`ERROR: ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 2) {
    const name = argv[i].replace(/^--/, "");
    if (!["platform", "out"].includes(name) || argv[i + 1] === undefined) {
      fail(
        `Usage: node tools/build-rune-ui.mjs --platform <${Object.keys(PLATFORMS).join("|")}> --out <folder>`,
      );
    }
    args[name] = argv[i + 1];
  }
  if (!PLATFORMS[args.platform]) {
    fail(`--platform must be one of: ${Object.keys(PLATFORMS).join(", ")}`);
  }
  if (!args.out) {
    fail("--out is missing");
  }
  return args;
}

const { platform, out } = parseArgs(process.argv.slice(2));
const { lib, builds } = PLATFORMS[platform];
const outDir = path.resolve(out);

// rustup puts its tools here, which a shell opened before Rust was installed does not have on its PATH.
const env = { ...process.env };
const pathName = Object.keys(env).find((name) => name.toUpperCase() === "PATH") ?? "PATH";
const cargoBin = path.join(env.CARGO_HOME ?? path.join(homedir(), ".cargo"), "bin");
env[pathName] = `${env[pathName] ?? ""}${path.delimiter}${cargoBin}`;

if (platform.startsWith("macos")) {
  // The same as the app (CMAKE_OSX_DEPLOYMENT_TARGET in juce/CMakeLists.txt).
  env.MACOSX_DEPLOYMENT_TARGET ??= "11.0";
}

function capture(command, args) {
  const result = spawnSync(command, args, { env, encoding: "utf8" });
  return result.status === 0 ? result.stdout : null;
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { env, stdio: "inherit", ...options });
  if (result.error) {
    fail(`Could not run ${command}: ${result.error.message}`);
  }
  if (result.status !== 0) {
    fail(`${command} ${args.join(" ")} failed (exit code ${result.status ?? result.signal})`);
  }
}

const rustc = capture("rustc", ["-vV"]);
if (rustc === null || capture("cargo", ["--version"]) === null) {
  fail(
    "Rust is not installed, and the Rune UI needs it. Install it from https://rustup.rs, " +
      "or leave the Rune UI out of this build with --no-rune.",
  );
}
const host = /^host: (.+)$/m.exec(rustc)?.[1].trim();

function ensureTarget(target) {
  if (target === host) {
    return;
  }
  const installed = capture("rustup", ["target", "list", "--installed"]);
  if (installed === null) {
    console.log(`  rustup not found; assuming this Rust can build for ${target}`);
    return;
  }
  if (!installed.split(/\r?\n/).includes(target)) {
    console.log(`  Adding the Rust target ${target}...`);
    // From the crate's folder, so a toolchain chosen for it gets the target.
    run("rustup", ["target", "add", target], { cwd: CRATE });
  }
}

/// Cross-compiling for Linux links with the same GCC as build_linux.sh's CMake toolchain files.
function useLinuxCrossCompiler(target) {
  if (target === host || !target.endsWith("-linux-gnu")) {
    return;
  }
  const prefix = target.replace("-unknown", "");
  const name = target.replaceAll("-", "_");
  env[`CARGO_TARGET_${name.toUpperCase()}_LINKER`] ??= `${prefix}-gcc`;
  env[`CC_${name}`] ??= `${prefix}-gcc`;
  env[`CXX_${name}`] ??= `${prefix}-g++`;
  env[`AR_${name}`] ??= `${prefix}-ar`;
}

function buildLibrary(target) {
  ensureTarget(target);
  useLinuxCrossCompiler(target);
  console.log(`  Building the Rune UI for ${target}...`);
  const cross = target === host ? [] : ["--target", target];
  // In the crate's folder: cargo reads .cargo/config.toml from where it runs.
  // Only as a cdylib: Cargo skips link-time optimization for a library that is also built as an rlib.
  run(
    "cargo",
    [
      "rustc",
      "--profile",
      "dist",
      "--no-default-features",
      "--locked",
      "--lib",
      "--crate-type",
      "cdylib",
      ...cross,
    ],
    { cwd: CRATE },
  );
  const tree = path.resolve(CRATE, env.CARGO_TARGET_DIR ?? "target");
  const built = path.join(tree, ...(cross.length > 0 ? [target] : []), "dist", lib);
  if (!existsSync(built)) {
    fail(`cargo reported success but there is no ${built}`);
  }
  return built;
}

/// Symbol names make up a good part of the file and only a debugger reads them. Windows keeps them
/// in a .pdb of its own.
function strip(file, target) {
  if (platform.startsWith("macos")) {
    run("strip", ["-x", file]);
    // Stripping breaks the signature the linker made, and Apple silicon loads nothing unsigned. A
    // release signs it again (build_macos.sh).
    run("codesign", ["--force", "--sign", "-", file]);
  } else if (platform.startsWith("linux")) {
    const tool = target === host ? "strip" : `${target.replace("-unknown", "")}-strip`;
    run(tool, ["--strip-unneeded", file]);
  }
}

for (const folder of [".", "x64"]) {
  rmSync(path.join(outDir, folder, lib), { force: true });
}

const byFolder = new Map();
for (const { target, folder } of builds) {
  byFolder.set(folder, [...(byFolder.get(folder) ?? []), { target, built: buildLibrary(target) }]);
}

for (const [folder, parts] of byFolder) {
  const destination = path.join(outDir, folder, lib);
  mkdirSync(path.dirname(destination), { recursive: true });
  if (parts.length > 1) {
    run("lipo", ["-create", ...parts.map((part) => part.built), "-output", destination]);
  } else {
    copyFileSync(parts[0].built, destination);
  }
  if (!platform.startsWith("windows")) {
    chmodSync(destination, 0o755);
  }
  strip(destination, parts[0].target);
  const size = (statSync(destination).size / 1024 / 1024).toFixed(1);
  console.log(`  ${path.relative(REPO, destination)} (${size} MB)`);
}
