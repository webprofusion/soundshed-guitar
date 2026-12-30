// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { uiState } from "../ts/state.js";
import {
  embedTone3000AudioWav,
  fetchTone3000ModelEmbedding,
  findSimilarTone3000Models,
  formatSimilarityPercent,
  mapGearFilterToApi,
} from "../ts/tone3000AudioSearch.js";
import { Tone3000AudioSearchPanel } from "../ts/tone3000AudioSearchPanel.js";
import { applyTone3000ModeUi } from "../ts/resourceBrowser/tone3000ToneList.js";
import {
  computePeakTrace,
  computeRms,
  encodeMono24BitWav,
  pickInitialSnippetRange,
  renderSnippetToMono48k,
  TONE2VEC_SAMPLE_RATE,
} from "../ts/tone3000WavEncoder.js";

function readAscii(view: DataView, offset: number, length: number): string {
  let out = "";
  for (let i = 0; i < length; i += 1) {
    out += String.fromCharCode(view.getUint8(offset + i));
  }
  return out;
}

function readInt24LE(bytes: Uint8Array, offset: number): number {
  const value = bytes[offset] | (bytes[offset + 1] << 8) | (bytes[offset + 2] << 16);
  return value & 0x800000 ? value | ~0xffffff : value;
}

describe("tone3000WavEncoder", () => {
  it("encodes mono 48 kHz 24-bit PCM WAV with valid RIFF header and clamped sample values", () => {
    const samples = new Float32Array([0, 1, -1, 0.5, -0.5, 2.5, -3.0, Number.NaN]);
    const wav = encodeMono24BitWav(samples, TONE2VEC_SAMPLE_RATE);
    expect(wav.byteLength).toBe(44 + samples.length * 3);

    const view = new DataView(wav);
    const bytes = new Uint8Array(wav);
    expect(readAscii(view, 0, 4)).toBe("RIFF");
    expect(view.getUint32(4, true)).toBe(36 + samples.length * 3);
    expect(readAscii(view, 8, 4)).toBe("WAVE");
    expect(readAscii(view, 12, 4)).toBe("fmt ");
    expect(view.getUint32(16, true)).toBe(16);
    expect(view.getUint16(20, true)).toBe(1); // PCM
    expect(view.getUint16(22, true)).toBe(1); // mono
    expect(view.getUint32(24, true)).toBe(48000);
    expect(view.getUint32(28, true)).toBe(48000 * 3);
    expect(view.getUint16(32, true)).toBe(3);
    expect(view.getUint16(34, true)).toBe(24);
    expect(readAscii(view, 36, 4)).toBe("data");
    expect(view.getUint32(40, true)).toBe(samples.length * 3);

    expect(readInt24LE(bytes, 44)).toBe(0);
    expect(readInt24LE(bytes, 47)).toBe(0x7fffff);
    expect(readInt24LE(bytes, 50)).toBe(-0x800000);
    expect(readInt24LE(bytes, 53)).toBe(Math.round(0.5 * 0x7fffff));
    expect(readInt24LE(bytes, 56)).toBe(Math.round(-0.5 * 0x800000));
    expect(readInt24LE(bytes, 59)).toBe(0x7fffff);
    expect(readInt24LE(bytes, 62)).toBe(-0x800000);
    expect(readInt24LE(bytes, 65)).toBe(0);
  });

  it("picks the most active snippet window, skipping silent intros", () => {
    const sampleRate = 1000;
    const totalSec = 20;
    const mono = new Float32Array(totalSec * sampleRate);
    // Silent 0..10s, active guitar signal 10..18s
    for (let i = 10 * sampleRate; i < 18 * sampleRate; i += 1) {
      mono[i] = 0.4;
    }
    const range = pickInitialSnippetRange(totalSec, mono, sampleRate);
    expect(range.startSec).toBeGreaterThanOrEqual(9.5);
    expect(range.endSec - range.startSec).toBeCloseTo(6, 1);
  });

  it("computes normalised peaks, RMS, and slices/resamples audio buffers to mono 48 kHz", async () => {
    const silent = new Float32Array(100);
    expect(computeRms(silent)).toBe(0);

    const tone = new Float32Array(100).fill(0.5);
    expect(computeRms(tone)).toBeCloseTo(0.5, 5);
    expect(computePeakTrace(tone, 10)).toEqual(Array(10).fill(1));

    const fakeBuffer = {
      sampleRate: 24000,
      numberOfChannels: 2,
      length: 24000 * 4,
      duration: 4,
      getChannelData: (ch: number) => new Float32Array(24000 * 4).fill(ch === 0 ? 0.6 : 0.2),
    } as unknown as AudioBuffer;

    const rendered = await renderSnippetToMono48k(fakeBuffer, 1, 3);
    expect(rendered.length).toBe(48000 * 2);
    expect(rendered[100]).toBeCloseTo(0.4, 3);
  });
});

describe("tone3000AudioSearch client", () => {
  const originalSettings = { ...uiState.appSettings };

  beforeEach(() => {
    uiState.appSettings = {};
  });

  afterEach(() => {
    uiState.appSettings = { ...originalSettings };
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("runs upload -> presigned PUT -> embed via proxy when signed out", async () => {
    const calls: Array<{ url: string; method: string; headers: Headers; body: unknown }> = [];
    const embedding = Array.from({ length: 128 }, (_, i) => i / 128);

    vi.stubGlobal("fetch", vi.fn(async (input: string, init?: RequestInit) => {
      const headers = new Headers(init?.headers ?? {});
      calls.push({ url: input, method: init?.method ?? "GET", headers, body: init?.body });
      if (input.endsWith("/uploads")) {
        return new Response(JSON.stringify({
          upload_id: "up-123",
          url: "https://uploads.tone3000.test/put-here?sig=abc",
          method: "PUT",
          headers: { "Content-Type": "audio/wav" },
        }), { status: 200 });
      }
      if (input.startsWith("https://uploads.tone3000.test/")) {
        return new Response(null, { status: 200 });
      }
      if (input.endsWith("/embeddings")) {
        return new Response(JSON.stringify({
          model: "tone2vec-128-v1",
          metric: "cosine",
          dimensions: 128,
          embedding,
          paired: false,
          seconds: 4.0,
        }), { status: 200 });
      }
      return new Response("unexpected", { status: 500 });
    }));

    const stages: string[] = [];
    const wav = encodeMono24BitWav(new Float32Array(4800).fill(0.25));
    const result = await embedTone3000AudioWav(wav, "My Solo.mp3", (stage) => stages.push(stage));

    expect(stages).toEqual(["uploading", "embedding"]);
    expect(result.embedding).toEqual(embedding);
    expect(calls).toHaveLength(3);
    expect(calls[0].url).toBe("https://api-guitar.soundshed.com/v1/resourcesearch/uploads");
    expect(JSON.parse(calls[0].body as string)).toEqual({
      kind: "audio",
      filename: "My-Solo.wav",
      size_bytes: wav.byteLength,
    });
    expect(calls[1].url).toBe("https://uploads.tone3000.test/put-here?sig=abc");
    expect(calls[1].method).toBe("PUT");
    expect(calls[1].headers.get("authorization")).toBeNull();
    expect(calls[2].url).toBe("https://api-guitar.soundshed.com/v1/resourcesearch/embeddings");
    expect(JSON.parse(calls[2].body as string)).toEqual({ audio: { upload_id: "up-123" } });
  });

  it("uses user OAuth directly against official Tone3000 API when signed in", async () => {
    uiState.appSettings = {
      "tone3000.oauthAccessToken": "user-oauth-token",
      "tone3000.oauthExpiresAt": Date.now() + 3600_000,
    };

    const calls: Array<{ url: string; auth: string | null }> = [];
    vi.stubGlobal("fetch", vi.fn(async (input: string, init?: RequestInit) => {
      const headers = new Headers(init?.headers ?? {});
      calls.push({ url: input, auth: headers.get("authorization") });
      return new Response(JSON.stringify({
        data: [
          {
            similarity: 0.912,
            model: { id: 42, name: "JCM800 Lead", model_url: "https://www.tone3000.com/api/v1/models/42/download", architecture_version: "2" },
            tone: { id: 7, title: "British Crunch", gear: "amp-cab", platform: "nam" },
          },
        ],
      }), { status: 200 });
    }));

    const matches = await findSimilarTone3000Models({ model_id: 99, limit: 10, gear: ["amp-cab"] });
    expect(matches).toHaveLength(1);
    expect(formatSimilarityPercent(matches[0].similarity)).toBe("91% match");
    expect(calls[0].url).toBe("https://www.tone3000.com/api/v1/models/similar");
    expect(calls[0].auth).toBe("Bearer user-oauth-token");
  });

  it("handles 422 silent audio, 404 model embedding, and gear mapping", async () => {
    expect(mapGearFilterToApi("full-rig")).toEqual(["amp-cab"]);
    expect(mapGearFilterToApi("preamp")).toEqual(["outboard"]);
    expect(mapGearFilterToApi("all")).toBeUndefined();

    vi.stubGlobal("fetch", vi.fn(async (input: string) => {
      if (input.endsWith("/embedding")) {
        return new Response(JSON.stringify({ reason: "unsupported" }), { status: 404 });
      }
      if (input.endsWith("/uploads")) {
        return new Response(JSON.stringify({ upload_id: "u1", url: "https://uploads.tone3000.test/x", method: "PUT", headers: {} }), { status: 200 });
      }
      if (input.startsWith("https://uploads.tone3000.test/")) {
        return new Response(null, { status: 200 });
      }
      return new Response(JSON.stringify({ detail: "silent" }), { status: 422 });
    }));

    expect(await fetchTone3000ModelEmbedding(123)).toBeNull();
    const wav = encodeMono24BitWav(new Float32Array(128));
    await expect(embedTone3000AudioWav(wav, "quiet.wav")).rejects.toThrow(/silent/i);
  });
});

describe("Tone3000AudioSearchPanel UI", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    document.body.innerHTML = "";
  });

  it("runs Find Similar for an A2 model and re-queries when the gear filter changes", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);

    const requestBodies: Array<Record<string, unknown>> = [];
    vi.stubGlobal("fetch", vi.fn(async (_url: string, init?: RequestInit) => {
      requestBodies.push(JSON.parse(String(init?.body ?? "{}")) as Record<string, unknown>);
      return new Response(JSON.stringify({
        data: [
          {
            similarity: 0.89,
            model: { id: 501, name: "Match 1", model_url: "https://www.tone3000.com/api/v1/models/501/download", architecture_version: "2" },
            tone: { id: 100, title: "Matched Amp", gear: "amp", platform: "nam" },
          },
        ],
      }), { status: 200 });
    }));

    const onResults = vi.fn();
    const panel = new Tone3000AudioSearchPanel(
      host,
      {
        onLoading: vi.fn(),
        onResults,
        onError: vi.fn(),
        onCleared: vi.fn(),
      },
      { idPrefix: "test-audio", defaultGear: "all" },
    );

    await panel.searchSimilarToModel(
      { id: 10, title: "Seed Amp", gear: "amp", platform: "nam" },
      { id: 77, name: "Seed Capture", model_url: "https://www.tone3000.com/api/v1/models/77/download", architecture_version: "2" },
    );

    expect(onResults).toHaveBeenCalledTimes(1);
    expect(requestBodies[0]).toMatchObject({ model_id: 77, limit: 20 });

    const gearSelect = host.querySelector<HTMLSelectElement>("#test-audio-gear")!;
    gearSelect.value = "amp-cab";
    gearSelect.dispatchEvent(new Event("change"));
    await vi.waitFor(() => expect(requestBodies).toHaveLength(2));
    expect(requestBodies[1]).toMatchObject({ model_id: 77, gear: ["amp-cab"] });

    panel.destroy();
  });

  it.each([
    ["Android", "Mozilla/5.0 (Linux; Android 15; SM-G991B) AppleWebKit/537.36", 5, false],
    ["an iPhone", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)", 5, false],
    ["an iPad, which says it is a Mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", 5, false],
    ["a Mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", 0, true],
    ["Windows with a touch screen", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", 10, true],
  ])("offers a search by file or not on %s", async (_name, userAgent, maxTouchPoints, offered) => {
    vi.stubGlobal("navigator", { userAgent, maxTouchPoints });
    vi.stubGlobal("fetch", vi.fn(async () => new Response(JSON.stringify({ data: [] }), { status: 200 })));
    const audioTab = document.createElement("button");
    const sync = (audioActive: boolean, isIr = false): boolean => {
      applyTone3000ModeUi(
        { audioTab, favoritesTab: null, searchTab: null, searchControls: null, audioPanel: null, pagination: null },
        { isIr, audioActive, favActive: false, favoritesEnabled: false },
      );
      return !audioTab.hidden;
    };
    expect(sync(false)).toBe(offered);
    // Find Similar needs no file, so its view keeps a button while it is open.
    expect(sync(true)).toBe(true);
    expect(sync(false, true)).toBe(false);

    const host = document.createElement("div");
    const callbacks = { onLoading: vi.fn(), onResults: vi.fn(), onError: vi.fn(), onCleared: vi.fn() };
    const panel = new Tone3000AudioSearchPanel(host, callbacks, { idPrefix: "mobile-audio" });
    await panel.searchSimilarToModel({ id: 10, title: "Seed Amp" }, { id: 77, name: "Seed Capture", model_url: "" });
    expect(callbacks.onResults).toHaveBeenCalledTimes(1);
    expect(host.querySelector("[data-t3k-audio-clear-model]") !== null).toBe(offered);
    panel.destroy();
  });
});
