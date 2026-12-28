#!/usr/bin/env node
// gen-third-party-licenses.mjs: write third-party-licenses/, the full licence texts of the libraries
// compiled into the app, its plugins and the Rune UI library. The installers ship that folder with
// LICENSE and THIRD_PARTY_NOTICES.md, which is written by hand.
//
// Usage: node tools/gen-third-party-licenses.mjs [--check | --rust | --native]
//   (none)    Write both files.
//   --rust    Only rust-crates.txt: every crate in the Rune UI library, on each platform it is built
//             for (tools/build-rune-ui.mjs). Needs Rust, and fetches the crates it does not have.
//   --native  Only native-libraries.txt: the C and C++ libraries. Needs a configured juce/Builds, which
//             holds the downloaded ones.
//   --check   Write nothing; fail when rust-crates.txt does not list the crates in Cargo.lock's versions.
//
// Run it after changing nano-rune/Cargo.lock, or a library in CMake (add it to NATIVE below).

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CRATE = path.join(REPO, "nano-rune");
const OUT = path.join(REPO, "third-party-licenses");
const RUST_OUT = path.join(OUT, "rust-crates.txt");
const NATIVE_OUT = path.join(OUT, "native-libraries.txt");
const RULE = "=".repeat(80);

const RUST_TARGETS = [
  "x86_64-pc-windows-msvc",
  "aarch64-pc-windows-msvc",
  "x86_64-apple-darwin",
  "aarch64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
];

const DEPS = "juce/Builds/_deps";
const JUCE = "juce/JUCE/modules";
const JUCE_LV2 = `${JUCE}/juce_audio_processors_headless/format_types/LV2_SDK`;
const JUCE_CODECS = `${JUCE}/juce_audio_formats/codecs`;
const CLAP = "juce/modules/clap-juce-extensions";
const NODE = "core/ui/node_modules";

const mit = (copyright) => `${copyright}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

// name, home, and where its licence is (file) or what it says (text).
const NATIVE = [
  { name: "JUCE", home: "https://juce.com (used under the AGPLv3; its text is LICENSE, beside this folder)", file: "juce/JUCE/LICENSE.md" },
  { name: "zlib (in JUCE)", home: "https://zlib.net", file: `${JUCE}/juce_core/zip/zlib/LICENSE` },
  { name: "HarfBuzz (in JUCE)", home: "https://github.com/harfbuzz/harfbuzz", file: `${JUCE}/juce_graphics/fonts/harfbuzz/COPYING` },
  { name: "SheenBidi (in JUCE)", home: "https://github.com/Tehreer/SheenBidi", file: `${JUCE}/juce_graphics/unicode/sheenbidi/LICENSE` },
  { name: "LunaSVG (in JUCE)", home: "https://github.com/sammycage/lunasvg", file: `${JUCE}/juce_graphics/drawables/lunasvg/LICENSE` },
  { name: "PlutoVG (in JUCE)", home: "https://github.com/sammycage/plutovg", file: `${JUCE}/juce_graphics/drawables/lunasvg/plutovg/LICENSE` },
  { name: "libpng (in JUCE)", home: "http://www.libpng.org", file: `${JUCE}/juce_graphics/image_formats/pnglib/LICENSE` },
  { name: "Independent JPEG Group's software (in JUCE)", home: "https://ijg.org", text: "This software is based in part on the work of the Independent JPEG Group." },
  { name: "libwebp (in JUCE and the older native UI)", home: "https://chromium.googlesource.com/webm/libwebp", file: `${JUCE}/juce_graphics/image_formats/libwebp/COPYING` },
  { name: "FLAC (in JUCE)", home: "https://xiph.org/flac", file: `${JUCE_CODECS}/flac/Flac Licence.txt` },
  { name: "libogg (in JUCE)", home: "https://xiph.org/ogg", file: `${JUCE_CODECS}/ogg/COPYING` },
  { name: "libvorbis (in JUCE)", home: "https://xiph.org/vorbis", file: `${JUCE_CODECS}/vorbis/COPYING` },
  { name: "Opus (in JUCE)", home: "https://opus-codec.org", file: `${JUCE_CODECS}/opus/opus/COPYING` },
  { name: "opusfile (in JUCE)", home: "https://opus-codec.org", file: `${JUCE_CODECS}/opus/opusfile/COPYING` },
  { name: "libopusenc (in JUCE)", home: "https://opus-codec.org", file: `${JUCE_CODECS}/opus/libopusenc/COPYING` },
  { name: "ASIO SDK (in JUCE)", home: "https://www.steinberg.net", file: `${JUCE}/juce_audio_devices/native/asio/LICENSE.txt` },
  { name: "VST3 SDK (in JUCE)", home: "https://github.com/steinbergmedia/vst3sdk", file: `${JUCE}/juce_audio_processors_headless/format_types/VST3_SDK/LICENSE.txt` },
  { name: "LV2 (in JUCE)", home: "https://lv2plug.in", file: `${JUCE_LV2}/lv2/COPYING` },
  { name: "lilv (in JUCE)", home: "https://drobilla.net/software/lilv", file: `${JUCE_LV2}/lilv/COPYING` },
  { name: "serd (in JUCE)", home: "https://drobilla.net/software/serd", file: `${JUCE_LV2}/serd/COPYING` },
  { name: "sord (in JUCE)", home: "https://drobilla.net/software/sord", file: `${JUCE_LV2}/sord/COPYING` },
  { name: "sratom (in JUCE)", home: "https://drobilla.net/software/sratom", file: `${JUCE_LV2}/sratom/COPYING` },
  { name: "AAX SDK (in JUCE; AAX plugins only)", home: "https://www.avid.com", file: `${JUCE}/juce_audio_plugin_client/AAX/SDK/LICENSE.txt` },
  { name: "AudioUnitSDK (in JUCE; macOS only)", home: "https://github.com/apple/AudioUnitSDK", file: `${JUCE}/juce_audio_plugin_client/AU/AudioUnitSDK/LICENSE.txt` },
  { name: "CHOC (in JUCE)", home: "https://github.com/Tracktion/choc", file: `${JUCE}/juce_javascript/choc/LICENSE.md` },
  { name: "clap-juce-extensions", home: "https://github.com/free-audio/clap-juce-extensions", file: `${CLAP}/LICENSE.md` },
  { name: "CLAP", home: "https://github.com/free-audio/clap", file: `${CLAP}/clap-libs/clap/LICENSE` },
  { name: "clap-helpers", home: "https://github.com/free-audio/clap-helpers", file: `${CLAP}/clap-libs/clap-helpers/LICENSE` },
  { name: "FST", home: "https://git.iem.at/zmoelnig/FST (GPLv3 or later; hosts legacy plugins)", file: `${DEPS}/fst-src/LICENSE` },
  { name: "Eigen", home: "https://eigen.tuxfamily.org", file: "Dependencies/eigen/COPYING.MPL2" },
  { name: "NeuralAmpModelerCore", home: "https://github.com/DLC86/NeuralAmpModelerCore", file: `${DEPS}/neuralampmodelercore-src/LICENSE` },
  { name: "AudioDSPTools", home: "https://github.com/DLC86/AudioDSPTools", file: `${DEPS}/nam_oversampler_audio_dsp_tools-src/LICENSE` },
  { name: "nlohmann/json", home: "https://github.com/nlohmann/json", file: `${DEPS}/nlohmann_json-src/LICENSE.MIT` },
  { name: "Signalsmith Stretch", home: "https://github.com/Signalsmith-Audio/signalsmith-stretch", file: `${DEPS}/signalsmith_stretch-src/LICENSE.txt` },
  { name: "Signalsmith Linear", home: "https://github.com/Signalsmith-Audio/linear", file: `${DEPS}/signalsmith_linear-src/LICENSE.txt` },
  { name: "stftPitchShift", home: "https://github.com/jurihock/stftPitchShift", file: `${DEPS}/stftpitchshift-src/LICENSE` },
  { name: "demucs.cpp", home: "https://github.com/sevagh/demucs.cpp", file: `${DEPS}/demucs_cpp-src/LICENSE` },
  { name: "Wasmtime", home: "https://github.com/bytecodealliance/wasmtime (the prebuilt C library)", file: `${DEPS}/guitarfx_wasmtime_src-src/LICENSE` },
  { name: "miniz", home: "https://github.com/richgel999/miniz", file: `${DEPS}/guitarfx_miniz_src-src/LICENSE` },
  { name: "minimp3", home: "https://github.com/lieff/minimp3", file: `${DEPS}/guitarfx_minimp3_src-src/LICENSE` },
  { name: "SQLite", home: "https://sqlite.org", text: "SQLite is in the public domain: https://sqlite.org/copyright.html" },
  { name: "Intel Integrated Performance Primitives (Windows and Linux on Intel and AMD)", home: "https://www.intel.com", file: `${DEPS}/intelipp_static_win_x64-src/license.txt` },
  { name: "Microsoft WebView2 loader (Windows only)", home: "https://www.nuget.org/packages/Microsoft.Web.WebView2", file: `${DEPS}/microsoft.web.webview2/1.0.3856.49/LICENSE.txt` },
  { name: "Cycfi Elements and Artist (the older native UI, Nano Q)", home: "https://github.com/cycfi/elements", text: mit("The MIT License\n\nCopyright (c) 2014-2026 Joel de Guzman. All rights reserved.") },
  { name: "Elements' icon font", home: "https://github.com/cycfi/elements (Font Awesome, Entypo, Elusive, Iconic)", file: `${DEPS}/cycfi_elements-src/resources/fontello/LICENSE.txt` },
  { name: "libunibreak (in Artist)", home: "https://github.com/adah1972/libunibreak", file: `${DEPS}/cycfi_elements-src/lib/artist/lib/external/libunibreak/LICENCE` },
  { name: "Quill (in Elements)", home: "https://github.com/odygrd/quill", file: `${DEPS}/quill-src/LICENSE` },
  { name: "Asio (in Elements)", home: "https://think-async.com/Asio. Copyright (c) 2003-2025 Christopher M. Kohlhoff", file: `${DEPS}/asio-src/asio/LICENSE_1_0.txt` },
  { name: "JSZip (in the web UI; used under the MIT licence)", home: "https://github.com/Stuk/jszip", file: `${NODE}/jszip/LICENSE.markdown` },
  { name: "pako (in JSZip)", home: "https://github.com/nodeca/pako", file: `${NODE}/pako/LICENSE` },
  { name: "lie (in JSZip)", home: "https://github.com/calvinmetcalf/lie", file: `${NODE}/lie/license.md` },
  { name: "immediate (in JSZip)", home: "https://github.com/calvinmetcalf/immediate", file: `${NODE}/immediate/LICENSE.txt` },
  { name: "setimmediate (in JSZip)", home: "https://github.com/YuzuJS/setImmediate", file: `${NODE}/setimmediate/LICENSE.txt` },
  { name: "Inter (font)", home: "https://github.com/rsms/inter", file: "core/nativeui/fonts/OFL.txt" },
];

function fail(message) {
  console.error(`[gen-third-party-licenses] ${message}`);
  process.exit(1);
}

const tidy = (text) =>
  text
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t]+$/gm, "")
    .replace(/^\n+|\n+$/g, "");

function cargoMetadata(target) {
  const env = { ...process.env };
  const pathName = Object.keys(env).find((name) => name.toUpperCase() === "PATH") ?? "PATH";
  env[pathName] =
    `${env[pathName] ?? ""}${path.delimiter}${path.join(env.CARGO_HOME ?? path.join(homedir(), ".cargo"), "bin")}`;
  // The features of tools/build-rune-ui.mjs's build.
  const args = ["metadata", "--format-version", "1", "--locked", "--no-default-features"];
  const result = spawnSync("cargo", [...args, "--filter-platform", target], {
    cwd: CRATE,
    env,
    encoding: "utf8",
    maxBuffer: 1 << 28,
  });
  if (result.status !== 0) {
    fail(`cargo metadata failed for ${target}: ${result.error?.message ?? result.stderr}`);
  }
  return JSON.parse(result.stdout);
}

/// The crates linked into the library on some platform: not what only builds or tests it.
function rustCrates() {
  const crates = new Map();
  for (const target of RUST_TARGETS) {
    const metadata = cargoMetadata(target);
    const packages = new Map(metadata.packages.map((p) => [p.id, p]));
    const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
    const waiting = [metadata.resolve.root];
    const seen = new Set(waiting);
    while (waiting.length > 0) {
      const node = nodes.get(waiting.pop());
      for (const dep of node.deps) {
        if (!seen.has(dep.pkg) && dep.dep_kinds.some((k) => k.kind === null)) {
          seen.add(dep.pkg);
          waiting.push(dep.pkg);
          crates.set(dep.pkg, packages.get(dep.pkg));
        }
      }
    }
  }
  const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  return [...crates.values()].sort((a, b) => order(a.name, b.name) || order(a.version, b.version));
}

const crateLine = (p) => `${p.name} ${p.version} (${p.license ?? "see its text"})`;

function licenceFiles(folder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f.name))
    .map((f) => path.join(folder, f.name))
    .sort();
}

function rustText(crates) {
  const texts = new Map();
  const add = (text, crate) => {
    const key = text.replace(/\s+/g, " ");
    const entry = texts.get(key) ?? { text, crates: [] };
    entry.crates.push(crate);
    texts.set(key, entry);
  };
  // For a crate that names one of these and leaves its text out.
  const known = crates
    .flatMap((p) => licenceFiles(path.dirname(p.manifest_path)))
    .map((file) => tidy(readFileSync(file, "utf8")));
  const apache = known.find(
    (text) => /^\s*Apache License\s+Version 2\.0/.test(text) && text.includes("END OF TERMS"),
  );
  const boost = known.find((text) => /^Boost Software License - Version 1\.0/.test(text));
  for (const p of crates) {
    const folder = path.dirname(p.manifest_path);
    let files = licenceFiles(folder);
    // Rune's crates share the licence at the top of its repository.
    if (files.length === 0 && p.source?.startsWith("git+")) {
      const top = path.resolve(folder, "../..");
      files = licenceFiles(top);
      const notices = path.join(top, "THIRD_PARTY_NOTICES.md");
      if (p.name === "rune" && existsSync(notices)) {
        files.push(notices);
      }
    }
    if (files.length > 0) {
      files.forEach((file) => add(tidy(readFileSync(file, "utf8")), p));
    } else if (/\bMIT\b/.test(p.license ?? "")) {
      const authors = p.authors.length > 0 ? p.authors.join(", ") : `the ${p.name} authors`;
      add(mit(`MIT License\n\nCopyright (c) ${authors}`), p);
    } else if (/Apache-2\.0/.test(p.license ?? "") && apache) {
      add(apache, p);
    } else if (/BSL-1\.0/.test(p.license ?? "") && boost) {
      add(boost, p);
    } else {
      fail(`${crateLine(p)} has no licence file; say here what it uses`);
    }
  }
  const sections = [...texts.values()].map(
    ({ text, crates: users }) =>
      `${RULE}\n${users.map((p) => `${p.name} ${p.version}`).join(", ")}\n${RULE}\n\n${text}\n`,
  );
  return `Rust libraries in the Native (Nano) UI

Generated by tools/gen-third-party-licenses.mjs. The crates compiled into the Rune UI library on
Windows, macOS or Linux, then the licence texts they come with, each once with the crates it is for.
Where a crate offers a choice of licences, its texts are all here.

${crates.map((p) => `- ${crateLine(p)}${p.repository ? `: ${p.repository}` : ""}`).join("\n")}

${sections.join("\n")}`;
}

function nativeText() {
  const sections = NATIVE.map(({ name, home, file, text }) => {
    if (file && !existsSync(path.join(REPO, file))) {
      fail(`${name}: ${file} is not there. Configure juce/Builds and run npm ci in core/ui first (BUILD.md), or correct NATIVE.`);
    }
    return `${RULE}\n${name}\n${home}\n${RULE}\n\n${file ? tidy(readFileSync(path.join(REPO, file), "utf8")) : text}\n`;
  });
  return `C, C++ and JavaScript libraries in Soundshed Guitar

Generated by tools/gen-third-party-licenses.mjs. Not every build has all of them: some are for one
platform or plugin format.

${NATIVE.map(({ name }) => `- ${name}`).join("\n")}

${sections.join("\n")}`;
}

const mode = process.argv[2] ?? "";
if (!["", "--check", "--rust", "--native"].includes(mode) || process.argv.length > 3) {
  fail("Usage: node tools/gen-third-party-licenses.mjs [--check | --rust | --native]");
}

if (mode === "--check") {
  // Only the list at the top: the licence texts below it have lists of their own.
  const listed = existsSync(RUST_OUT) ? tidy(readFileSync(RUST_OUT, "utf8")).split(RULE)[0].split("\n") : [];
  const have = new Set(listed.filter((l) => l.startsWith("- ")).map((l) => l.slice(2).replace(/\): .*$/, ")")));
  const want = new Set(rustCrates().map(crateLine));
  const wrong = [
    ...[...want].filter((l) => !have.has(l)).map((l) => `missing: ${l}`),
    ...[...have].filter((l) => !want.has(l)).map((l) => `no longer used: ${l}`),
  ];
  if (wrong.length > 0) {
    fail(`rust-crates.txt is out of date; run this tool with --rust.\n  ${wrong.join("\n  ")}`);
  }
  console.log(`[gen-third-party-licenses] rust-crates.txt lists all ${want.size} crates`);
} else {
  mkdirSync(OUT, { recursive: true });
  if (mode !== "--native") {
    const crates = rustCrates();
    writeFileSync(RUST_OUT, rustText(crates));
    console.log(`[gen-third-party-licenses] wrote rust-crates.txt (${crates.length} crates)`);
  }
  if (mode !== "--rust") {
    writeFileSync(NATIVE_OUT, nativeText());
    console.log(`[gen-third-party-licenses] wrote native-libraries.txt (${NATIVE.length} libraries)`);
  }
}
