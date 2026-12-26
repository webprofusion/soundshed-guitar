/**
 * The page Nano Q and Rune show their tablature in: alphaTab, its cursor
 * following the backing track, and the sync editor.
 *
 * Neither native UI can draw a score, so each hosts a web view with nothing in
 * it but this. The rules are the web UI's own (syncPoints.ts, scoreNotes.ts), so
 * a score synced in one UI is edited the same way in the others.
 *
 * The host sends commands through `window.soundshedTab(command)` and hears back
 * through its web view's message channel; both are the unions below. It keeps the
 * sync points: it gives them with the score and stores them on each `points`.
 *
 * scripts/copy-vendor.js joins this file and the two it imports into one classic
 * script, dist/vendor/alphatab/tabViewer.js: a page opened from a file can load
 * no modules. So they may import only each other, and share one scope.
 */

import type { AlphaTabApi, model, synth } from "@coderline/alphatab";
import type { PracticeToolTabSyncPoint } from "../types.js";
import type { AlphaTabNamespace } from "./alphaTabLoader.js";
import { drawScoreWhenShown, drawSyncMarkers, notePositions, playbackOrder, targetAtCursor, targetForBeat } from "./scoreNotes.js";
import {
  describeTarget,
  findSyncPoint,
  formatSyncTime,
  nextBarTarget,
  removeSyncPoint,
  sanitizeSyncPoints,
  setSyncPoint,
  shiftSyncPoints,
  sortSyncPoints,
  stepTarget,
  type SyncTarget,
  targetAt,
} from "./syncPoints.js";

/** What the host asks of the page. */
export type TabViewerCommand =
  | {
      action: "load";
      /** Base64 of the score file. */
      data: string;
      trackIdx: number;
      staves: string;
      /** Named again in what is said about this score. */
      gen: number;
      syncPoints: unknown;
      /** The app's strings by key, with their {placeholders}. */
      texts: Record<string, string>;
    }
  | { action: "setTrack"; trackIdx: number }
  | { action: "setStaves"; staves: string }
  | { action: "setPoints"; syncPoints: unknown }
  | { action: "tick"; ms: number; playing: boolean; durationMs: number; rate?: number }
  | { action: "clear" };

/** What the page tells the host. */
export type TabViewerMessage =
  | { type: "ready" }
  | { type: "tracks"; tracks: string[]; gen: number }
  | { type: "seek"; ms: number }
  | { type: "playPause" }
  | { type: "points"; syncPoints: PracticeToolTabSyncPoint[]; gen: number }
  | { type: "error"; message: string; gen: number };

interface HostWindow {
  alphaTab: AlphaTabNamespace;
  soundshedTab?: (command: TabViewerCommand) => void;
  chrome?: { webview?: { postMessage(text: string): void } };
  webkit?: { messageHandlers?: { nanoq?: { postMessage(text: string): void } } };
}

const VIEWER_STYLE = `
  html, body { margin: 0; height: 100%; overflow: hidden; background: #fdfdfb; color: #1b2230; font: 12px system-ui, -apple-system, sans-serif; }
  [hidden] { display: none !important; }
  body { display: flex; flex-direction: column; }
  #bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 6px 8px; border-bottom: 1px solid #e2ded2; background: #f6f3ea; }
  #bar.is-editing { background: #fdf0d2; border-bottom-color: #d68c00; }
  #edit { display: none; }
  .is-editing #edit { display: contents; }
  #hint { flex: 1 1 220px; color: #566074; }
  .is-editing #hint { flex-basis: 100%; }
  #time { font-variant-numeric: tabular-nums; color: #6b4a00; }
  .label { color: #566074; margin-left: 6px; }
  button { padding: 5px 9px; border: 1px solid #c9c3b2; border-radius: 6px; background: #fff; color: #1b2230; font: inherit; cursor: pointer; }
  button:hover:not(:disabled) { border-color: #d68c00; }
  button:focus-visible { outline: 2px solid #4078dc; outline-offset: 1px; }
  button:disabled { opacity: 0.45; cursor: default; }
  #toggle[aria-pressed="true"] { background: #d68c00; border-color: #d68c00; color: #fff; }
  #set { font-weight: 600; border-color: #d68c00; }
  #viewport { position: relative; flex: 1; min-height: 0; overflow: hidden auto; }
  #surface { position: relative; min-height: 100%; }
  #status { padding: 18px; text-align: center; color: #566074; }
  .at-cursor-bar { background: rgba(255, 196, 64, 0.22); }
  .at-cursor-beat { width: 3px; background: rgba(64, 120, 220, 0.75); }
  .at-highlight * { fill: #2a62c9; stroke: #2a62c9; }
  .practice-tool-tab-sync-layer { position: absolute; inset: 0; pointer-events: none; z-index: 2; }
  .practice-tool-tab-sync-flag { position: absolute; width: 3px; margin-left: -1px; background: rgba(214, 140, 0, 0.9); }
  .practice-tool-tab-sync-flag::before { content: ""; position: absolute; top: -6px; left: -3px; width: 9px; height: 6px; border-radius: 2px 2px 0 0; background: rgba(214, 140, 0, 0.9); }
  .practice-tool-tab-sync-flag[data-pass]::after { content: "×" attr(data-pass); position: absolute; top: -18px; left: 4px; font-size: 9px; color: #8a5a00; }
  .practice-tool-tab-sync-target { position: absolute; box-sizing: border-box; border: 2px solid rgba(214, 140, 0, 0.85); border-radius: 3px; background: rgba(255, 204, 102, 0.12); }
`;

/** How long after a press on the score alphaTab's seeks are taken as the user's. */
const PRESS_WINDOW_MS = 1500;
const ALL_POINTS_STEP_MS = 10;
const AUDIO_NUDGE_MS = 20;

function startTabViewer(host: HostWindow, assetBase: string): void {
  const at = host.alphaTab;
  let texts: Record<string, string> = {};
  let api: AlphaTabApi | null = null;
  let layer: HTMLElement | null = null;
  let gen = 0;
  let points: PracticeToolTabSyncPoint[] = [];
  let target: SyncTarget | null = null;
  let editing = false;
  /** The score's timing is built: bars and notes can be asked for. */
  let timed = false;
  let pressedUntil = 0;
  /** Where the track was at the last tick, and when that was. */
  let clock = { ms: 0, at: 0, playing: false, durationMs: 0, rate: 1 };

  function post(message: TabViewerMessage): void {
    const text = JSON.stringify(message);
    if (host.chrome?.webview) {
      host.chrome.webview.postMessage(text);
    } else {
      host.webkit?.messageHandlers?.nanoq?.postMessage(text);
    }
  }

  function say(key: string, args: Record<string, string | number> = {}): string {
    return (texts[key] ?? "").replace(/\{(\w+)\}/g, (whole, name: string) => (name in args ? String(args[name]) : whole));
  }

  function add<K extends keyof HTMLElementTagNameMap>(parent: HTMLElement, tag: K, id: string): HTMLElementTagNameMap[K] {
    const element = document.createElement(tag);
    element.id = id;
    parent.appendChild(element);
    return element;
  }

  const labels: [HTMLElement, string, string?][] = [];

  function addButton(parent: HTMLElement, id: string, key: string, tip: string | undefined, press: () => void): HTMLButtonElement {
    const button = add(parent, "button", id);
    button.type = "button";
    button.addEventListener("click", press);
    labels.push([button, key, tip]);
    return button;
  }

  function addLabel(parent: HTMLElement, key: string): void {
    const label = document.createElement("span");
    label.className = "label";
    parent.appendChild(label);
    labels.push([label, key]);
  }

  const style = document.createElement("style");
  style.textContent = VIEWER_STYLE;
  document.head.appendChild(style);
  const bar = add(document.body, "div", "bar");
  bar.hidden = true;
  const toggle = addButton(bar, "toggle", "jam.editSync", "jam.markWhereBarsStartIn", () => setEditing(!editing));
  const edit = add(bar, "div", "edit");
  const previous = addButton(edit, "previous", "", "practice.previousNote", () => step(-1));
  const next = addButton(edit, "next", "", "practice.nextNote", () => step(1));
  previous.textContent = "◀";
  next.textContent = "▶";
  const set = addButton(edit, "set", "", "jam.shortcutT", () => syncHere());
  const remove = addButton(edit, "remove", "common.remove", "jam.removeTheSyncPointOn", () => {
    if (target) {
      changePoints(removeSyncPoint(points, target));
    }
  });
  addLabel(edit, "practice.audio");
  const audioSteps = [
    addButton(edit, "audio-back", "practice.audioBack", "practice.moveTheAudioBack", () => nudgeAudio(-AUDIO_NUDGE_MS)),
    addButton(edit, "audio-on", "practice.audioOn", "practice.moveTheAudioOn", () => nudgeAudio(AUDIO_NUDGE_MS)),
  ];
  addLabel(edit, "jam.shiftAll");
  const pointButtons = [
    addButton(edit, "earlier", "jam.10Ms", "jam.moveEverySyncPoint10", () => changePoints(shiftSyncPoints(points, -ALL_POINTS_STEP_MS))),
    addButton(edit, "later", "jam.10Ms2", "jam.moveEverySyncPoint10Ms", () => changePoints(shiftSyncPoints(points, ALL_POINTS_STEP_MS))),
    addButton(edit, "clear", "jam.clearAll", undefined, () => changePoints([])),
  ];
  const time = add(edit, "span", "time");
  const hint = add(bar, "span", "hint");
  const viewport = add(document.body, "div", "viewport");
  const status = add(viewport, "div", "status");
  const surface = add(viewport, "div", "surface");

  function showStatus(text: string): void {
    status.textContent = text;
    status.hidden = !text;
  }

  /** The track's time now: the host's ticks are tens of milliseconds apart. */
  function positionMs(): number {
    const run = clock.playing ? Math.min(500, performance.now() - clock.at) * clock.rate : 0;
    return Math.min(clock.durationMs, clock.ms + run);
  }

  function pushPosition(): void {
    const output = api?.player?.output as synth.IExternalMediaSynthOutput | undefined;
    if (output && timed && clock.durationMs > 0) {
      output.updatePosition(positionMs());
    }
  }

  function render(): void {
    bar.hidden = !timed;
    bar.classList.toggle("is-editing", editing);
    toggle.setAttribute("aria-pressed", String(editing));
    const referenceName = say("practice.theBackingTrack");
    const named = target ? describeTarget(target, say) : "";
    const point = target ? findSyncPoint(points, target) : null;
    const available = clock.durationMs > 0;
    set.textContent = target ? say("practice.syncTargetHere", { target: named }) : say("practice.syncHere");
    set.disabled = !target || !available;
    remove.disabled = !point;
    previous.disabled = next.disabled = !target;
    for (const button of audioSteps) {
      button.disabled = !available;
    }
    for (const button of pointButtons) {
      button.disabled = points.length === 0;
    }
    time.textContent = say("practice.syncPointsSet", {
      count: points.length,
      onTargetPoint: point ? say("practice.at", { target: named, millisecondOffset: formatSyncTime(point.millisecondOffset) }) : "",
    });
    hint.textContent = !available
      ? say("practice.loadABackingTrackToPlay")
      : editing
        ? target
          ? say("practice.playAndPressTOr", { referenceName, target: named })
          : say("practice.clickTheBarToSync")
        : say(points.length > 0 ? "practice.theCursorFollowsClickA" : "practice.notSyncedYetTheCursor", { referenceName });
    if (layer) {
      drawSyncMarkers(layer, api, points, editing ? target : null);
    }
  }

  function applyPoints(): void {
    if (api?.score && timed) {
      api.score.applyFlatSyncPoints(points);
      api.updateSyncPoints();
      pushPosition();
    }
    render();
  }

  function changePoints(changed: PracticeToolTabSyncPoint[]): void {
    points = changed;
    applyPoints();
    post({ type: "points", syncPoints: points, gen });
  }

  function setEditing(on: boolean): void {
    editing = on && timed;
    if (api) {
      api.settings.player.enableSeekToClick = !editing;
    }
    // As in the web UI: the score's first note until something is synced, then the one under the cursor.
    const start = playbackOrder(api)[0];
    target = !editing ? null : points.length > 0 || !start ? targetAtCursor(api) : targetAt(start, 0, notePositions(api));
    render();
  }

  function step(direction: -1 | 1): void {
    if (target) {
      target = stepTarget(playbackOrder(api), target, direction, notePositions(api));
      render();
    }
  }

  function nudgeAudio(deltaMs: number): void {
    const ms = Math.min(clock.durationMs, Math.max(0, positionMs() + deltaMs));
    clock = { ...clock, ms, at: performance.now() };
    pushPosition();
    post({ type: "seek", ms });
  }

  /** The target at the track's time now. Playing, that is tapping along, so on to the next bar. */
  function syncHere(pressedAt = performance.now()): void {
    if (!target || clock.durationMs <= 0) {
      return;
    }
    const late = clock.playing ? Math.min(250, Math.max(0, performance.now() - pressedAt)) * clock.rate : 0;
    const synced = target;
    const order = playbackOrder(api);
    if (clock.playing) {
      target = nextBarTarget(order, synced, notePositions(api));
    }
    changePoints(setSyncPoint(order, points, synced, positionMs() - late));
  }

  function staveProfile(staves: string): number {
    return staves === "score" ? at.StaveProfile.Score : staves === "scoretab" ? at.StaveProfile.ScoreTab : at.StaveProfile.Tab;
  }

  function followTransport(): void {
    if (!api || !timed) {
      return;
    }
    const isPlaying = api.playerState === at.synth.PlayerState.Playing;
    if (clock.playing && !isPlaying) {
      api.play();
    } else if (!clock.playing && isPlaying) {
      api.pause();
    }
    pushPosition();
  }

  const media: synth.IExternalMediaHandler = {
    get backingTrackDuration() {
      return clock.durationMs;
    },
    get playbackRate() {
      return 1;
    },
    set playbackRate(_value: number) {},
    get masterVolume() {
      return 1;
    },
    set masterVolume(_value: number) {},
    // alphaTab seeks by itself too (it rewinds at the end of the score); only a press counts.
    seekTo(ms: number) {
      if (!editing && performance.now() < pressedUntil && Number.isFinite(ms)) {
        post({ type: "seek", ms });
      }
    },
    play() {},
    pause() {},
  };

  function fail(message: string): void {
    timed = false;
    render();
    showStatus(message);
    post({ type: "error", message, gen });
  }

  function createApi(staves: string): AlphaTabApi {
    const created = new at.AlphaTabApi(surface, {
      core: {
        useWorkers: false,
        smuflFontSources: new Map([
          [at.FontFileFormat.Woff2, `${assetBase}font/Bravura.woff2`],
          [at.FontFileFormat.Woff, `${assetBase}font/Bravura.woff`],
        ]),
        logLevel: at.LogLevel.Warning,
        includeNoteBounds: false,
      },
      display: { layoutMode: at.LayoutMode.Page, staveProfile: staveProfile(staves), scale: 0.9 },
      player: {
        playerMode: at.PlayerMode.EnabledExternalMedia,
        enableCursor: true,
        enableAnimatedBeatCursor: true,
        enableUserInteraction: true,
        enablePlaybackRangeSelection: false,
        scrollElement: viewport,
        scrollMode: at.ScrollMode.Continuous,
      },
    });
    created.scoreLoaded.on((score) => {
      showStatus("");
      post({ type: "tracks", tracks: score.tracks.map((track) => track.name || say("practice.track", { index: track.index + 1 })), gen });
      if (!score.tracks[created.tracks[0]?.index ?? 0] && score.tracks[0]) {
        created.renderTracks([score.tracks[0]]);
      }
    });
    created.midiLoaded.on(() => {
      // After alphaTab has given its player the points the score had before (tabView.ts).
      queueMicrotask(() => {
        if (api !== created) {
          return;
        }
        timed = true;
        points = sortSyncPoints(playbackOrder(created), points);
        applyPoints();
        followTransport();
      });
    });
    created.postRenderFinished.on(render);
    created.playerReady.on(() => {
      const output = created.player?.output as synth.IExternalMediaSynthOutput | undefined;
      if (output) {
        output.handler = media;
      }
      followTransport();
    });
    created.beatMouseDown.on((beat: model.Beat) => {
      const picked = editing ? targetForBeat(created, beat) : null;
      if (picked) {
        target = picked;
        render();
      }
    });
    created.error.on((error) => fail(error?.message || say("practice.theFileCouldNotBe")));
    layer = document.createElement("div");
    layer.className = "practice-tool-tab-sync-layer";
    surface.appendChild(layer);
    return created;
  }

  function clear(): void {
    timed = false;
    editing = false;
    target = null;
    points = [];
    api?.destroy();
    api = null;
    layer = null;
    surface.replaceChildren();
    showStatus("");
    render();
  }

  function load(command: Extract<TabViewerCommand, { action: "load" }>): void {
    clear();
    texts = command.texts;
    gen = command.gen;
    points = sanitizeSyncPoints(command.syncPoints);
    for (const [element, key, tip] of labels) {
      if (key) {
        element.textContent = say(key);
      }
      if (tip) {
        element.title = say(tip);
        if (!key) {
          element.setAttribute("aria-label", say(tip));
        }
      }
    }
    set.removeAttribute("aria-label"); // it says which note it syncs
    try {
      const bytes = Uint8Array.from(atob(command.data), (char) => char.charCodeAt(0));
      api = createApi(command.staves);
      if (!api.load(bytes, [command.trackIdx])) {
        fail(say("practice.theFileCouldNotBe"));
      }
    } catch (error) {
      fail(error instanceof Error ? error.message : String(error));
    }
  }

  host.soundshedTab = (command) => {
    switch (command.action) {
      case "load":
        load(command);
        break;
      case "clear":
        clear();
        break;
      case "setTrack": {
        const track = api?.score?.tracks[command.trackIdx];
        if (api && track) {
          api.renderTracks([track]);
        }
        break;
      }
      case "setStaves":
        if (api) {
          api.settings.display.staveProfile = staveProfile(command.staves);
          api.updateSettings();
          api.render();
        }
        break;
      case "setPoints":
        points = sanitizeSyncPoints(command.syncPoints);
        if (timed) {
          points = sortSyncPoints(playbackOrder(api), points);
        }
        applyPoints();
        break;
      case "tick": {
        const changed = clock.durationMs > 0 !== command.durationMs > 0;
        clock = {
          ms: command.ms,
          at: performance.now(),
          playing: command.playing,
          durationMs: command.durationMs,
          rate: command.rate ?? 1,
        };
        followTransport();
        if (changed) {
          render();
        }
        break;
      }
    }
  };

  surface.addEventListener("pointerdown", () => {
    pressedUntil = performance.now() + PRESS_WINDOW_MS;
  }, { capture: true });
  drawScoreWhenShown(surface, () => api);
  document.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) {
      return;
    }
    if (editing && event.key.toLowerCase() === "t") {
      event.preventDefault();
      syncHere(event.timeStamp);
    } else if (event.key === " " && !(event.target instanceof HTMLButtonElement)) {
      // The app's own Space, which this page has the keyboard instead of.
      event.preventDefault();
      post({ type: "playPause" });
    }
  });
  post({ type: "ready" });
}

const viewerScript = document.currentScript;

// Only as the script of its own page; a test imports the module and starts it itself.
if (viewerScript instanceof HTMLScriptElement) {
  startTabViewer(window as unknown as HostWindow, new URL("./", viewerScript.src).href);
}

export { startTabViewer };
