/**
 * Pure audio utilities for Tone3000 Tone2Vec Search by Audio:
 * slicing a decoded clip, resampling/downmixing to mono 48 kHz, encoding 24-bit PCM WAV,
 * computing waveform peaks and silence checks, and picking a smart default snippet window.
 */

export const TONE2VEC_SAMPLE_RATE = 48000;
export const TONE2VEC_MIN_SECONDS = 2;
export const TONE2VEC_MAX_SECONDS = 60;
export const TONE2VEC_DEFAULT_SNIPPET_SECONDS = 6;
export const TONE2VEC_SILENCE_RMS_THRESHOLD = 0.0005;

/**
 * Mixes all channels of an AudioBuffer down to a single mono Float32Array at its original sample rate.
 */
export function downmixToMono(audioBuffer: AudioBuffer): Float32Array {
  const length = audioBuffer.length;
  const channels = Math.max(1, audioBuffer.numberOfChannels);
  const mono = new Float32Array(length);
  const scale = 1 / channels;
  for (let ch = 0; ch < channels; ch += 1) {
    const data = audioBuffer.getChannelData(ch);
    for (let i = 0; i < length; i += 1) {
      mono[i] += data[i] * scale;
    }
  }
  return mono;
}

/**
 * Computes normalised peak amplitudes in [0, 1] for `drawWaveform`.
 */
export function computePeakTrace(samples: Float32Array, bins: number): number[] {
  if (!samples.length || bins <= 0) {
    return [];
  }
  const count = Math.min(bins, samples.length);
  const peaks: number[] = new Array(count);
  const step = samples.length / count;
  let globalMax = 0;

  for (let i = 0; i < count; i += 1) {
    const start = Math.floor(i * step);
    const end = Math.max(start + 1, Math.min(samples.length, Math.floor((i + 1) * step)));
    let maxAbs = 0;
    for (let j = start; j < end; j += 1) {
      const abs = Math.abs(samples[j]);
      if (abs > maxAbs) {
        maxAbs = abs;
      }
    }
    peaks[i] = maxAbs;
    if (maxAbs > globalMax) {
      globalMax = maxAbs;
    }
  }

  if (globalMax > 0) {
    const inv = 1 / globalMax;
    for (let i = 0; i < count; i += 1) {
      peaks[i] = Math.min(1, peaks[i] * inv);
    }
  }
  return peaks;
}

/**
 * Root-mean-square amplitude of a mono buffer (used to catch silent snippets before uploading).
 */
export function computeRms(samples: Float32Array): number {
  if (!samples.length) {
    return 0;
  }
  let sumSq = 0;
  for (let i = 0; i < samples.length; i += 1) {
    const v = samples[i];
    sumSq += v * v;
  }
  return Math.sqrt(sumSq / samples.length);
}

/**
 * Picks a sensible initial [startSec, endSec] selection within [2s, 60s].
 * For tracks longer than the default window, scans 0.5 s blocks and centres the window
 * around the most active guitar energy so silent intros are skipped automatically.
 */
export function pickInitialSnippetRange(
  durationSec: number,
  monoSamples?: Float32Array,
  sampleRate?: number,
): { startSec: number; endSec: number } {
  if (!Number.isFinite(durationSec) || durationSec <= 0) {
    return { startSec: 0, endSec: 0 };
  }
  const targetLen = Math.min(durationSec, TONE2VEC_DEFAULT_SNIPPET_SECONDS);
  if (durationSec <= TONE2VEC_DEFAULT_SNIPPET_SECONDS + 0.5 || !monoSamples?.length || !sampleRate || sampleRate <= 0) {
    return { startSec: 0, endSec: Math.min(durationSec, TONE2VEC_MAX_SECONDS) };
  }

  const blockSamples = Math.max(1, Math.floor(sampleRate * 0.5));
  const blockCount = Math.floor(monoSamples.length / blockSamples);
  if (blockCount <= 1) {
    return { startSec: 0, endSec: targetLen };
  }

  const windowBlocks = Math.max(1, Math.round(targetLen / 0.5));
  const blockEnergy = new Float64Array(blockCount);
  for (let b = 0; b < blockCount; b += 1) {
    const offset = b * blockSamples;
    let sumSq = 0;
    for (let i = 0; i < blockSamples; i += 1) {
      const s = monoSamples[offset + i];
      sumSq += s * s;
    }
    blockEnergy[b] = sumSq / blockSamples;
  }

  let bestStartBlock = 0;
  let bestSum = -1;
  let running = 0;
  for (let b = 0; b < blockCount; b += 1) {
    running += blockEnergy[b];
    if (b >= windowBlocks) {
      running -= blockEnergy[b - windowBlocks];
    }
    if (b >= windowBlocks - 1 && running > bestSum) {
      bestSum = running;
      bestStartBlock = b - windowBlocks + 1;
    }
  }

  const startSec = Math.max(0, Math.min(durationSec - targetLen, bestStartBlock * 0.5));
  return { startSec, endSec: Math.min(durationSec, startSec + targetLen) };
}

/**
 * Resamples a mono Float32Array with linear interpolation (fallback when OfflineAudioContext is unavailable).
 */
export function resampleLinearMono(samples: Float32Array, fromRate: number, toRate: number): Float32Array {
  if (fromRate === toRate || !samples.length) {
    return new Float32Array(samples);
  }
  const outLength = Math.max(1, Math.round((samples.length * toRate) / fromRate));
  const out = new Float32Array(outLength);
  const ratio = fromRate / toRate;
  const lastIndex = samples.length - 1;
  for (let i = 0; i < outLength; i += 1) {
    const pos = i * ratio;
    const idx = Math.floor(pos);
    const frac = pos - idx;
    const a = samples[Math.min(idx, lastIndex)];
    const b = samples[Math.min(idx + 1, lastIndex)];
    out[i] = a + (b - a) * frac;
  }
  return out;
}

/**
 * Renders the [startSec, endSec] slice of an AudioBuffer to mono 48 kHz Float32Array.
 * Prefers Web Audio's OfflineAudioContext (high-quality anti-aliased resampling) and
 * falls back to linear resampling in headless test environments.
 */
export async function renderSnippetToMono48k(
  audioBuffer: AudioBuffer,
  startSec: number,
  endSec: number,
): Promise<Float32Array> {
  const clampedStart = Math.max(0, Math.min(audioBuffer.duration, startSec));
  const clampedEnd = Math.max(clampedStart, Math.min(audioBuffer.duration, endSec));
  const durationSec = clampedEnd - clampedStart;
  const targetFrames = Math.max(1, Math.round(durationSec * TONE2VEC_SAMPLE_RATE));

  const OfflineCtor = globalThis.OfflineAudioContext
    ?? (globalThis as unknown as { webkitOfflineAudioContext?: typeof OfflineAudioContext }).webkitOfflineAudioContext;

  if (typeof OfflineCtor === "function" && typeof audioBuffer.getChannelData === "function") {
    try {
      const offline = new OfflineCtor(1, targetFrames, TONE2VEC_SAMPLE_RATE);
      const source = offline.createBufferSource();
      source.buffer = audioBuffer;
      source.connect(offline.destination);
      source.start(0, clampedStart, durationSec);
      const rendered = await offline.startRendering();
      return new Float32Array(rendered.getChannelData(0));
    } catch {
      // Fall back to direct slice + linear resample below.
    }
  }

  const mono = downmixToMono(audioBuffer);
  const startSample = Math.max(0, Math.min(mono.length, Math.floor(clampedStart * audioBuffer.sampleRate)));
  const endSample = Math.max(startSample, Math.min(mono.length, Math.ceil(clampedEnd * audioBuffer.sampleRate)));
  const slice = mono.subarray(startSample, endSample);
  return resampleLinearMono(slice, audioBuffer.sampleRate, TONE2VEC_SAMPLE_RATE);
}

/**
 * Encodes a mono Float32Array as a 24-bit signed little-endian PCM WAV file (48 kHz by default),
 * matching Tone3000's `POST /api/v1/embeddings` requirement.
 */
export function encodeMono24BitWav(samples: Float32Array, sampleRate = TONE2VEC_SAMPLE_RATE): ArrayBuffer {
  const numChannels = 1;
  const bitsPerSample = 24;
  const bytesPerSample = bitsPerSample / 8;
  const blockAlign = numChannels * bytesPerSample;
  const byteRate = sampleRate * blockAlign;
  const dataSize = samples.length * bytesPerSample;
  const buffer = new ArrayBuffer(44 + dataSize);
  const view = new DataView(buffer);
  const bytes = new Uint8Array(buffer);

  writeAscii(bytes, 0, "RIFF");
  view.setUint32(4, 36 + dataSize, true);
  writeAscii(bytes, 8, "WAVE");

  writeAscii(bytes, 12, "fmt ");
  view.setUint32(16, 16, true); // PCM chunk size
  view.setUint16(20, 1, true); // PCM format
  view.setUint16(22, numChannels, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, bitsPerSample, true);

  writeAscii(bytes, 36, "data");
  view.setUint32(40, dataSize, true);

  let offset = 44;
  for (let i = 0; i < samples.length; i += 1) {
    const raw = samples[i];
    const clamped = Number.isFinite(raw) ? Math.max(-1, Math.min(1, raw)) : 0;
    const scaled = clamped < 0 ? Math.round(clamped * 0x800000) : Math.round(clamped * 0x7fffff);
    const int24 = Math.max(-0x800000, Math.min(0x7fffff, scaled));
    bytes[offset] = int24 & 0xff;
    bytes[offset + 1] = (int24 >> 8) & 0xff;
    bytes[offset + 2] = (int24 >> 16) & 0xff;
    offset += 3;
  }

  return buffer;
}

function writeAscii(target: Uint8Array, offset: number, text: string): void {
  for (let i = 0; i < text.length; i += 1) {
    target[offset + i] = text.charCodeAt(i);
  }
}
