/**
 * Full-detail modal dialog for both local presets and community (Tone Sharing) presets.
 *
 * Shows title, badges, category, full description, tags, creator info, metadata
 * (stats/folder/rating/input level/scenes), a live-styled read-only render of the
 * signal chain (reusing signalPath/graphRender.ts, with scene switching when a
 * preset has multiple scenes), and a summary of referenced models/IRs/blends.
 */

import {
  hasDemoAudioSources,
  isDemoAudioPlaying,
  previewSelectedDemoAudio,
  renderDemoAudioOptionsHtml,
  selectDemoAudioSource,
  setDemoAudioRepeat,
  stopDemoAudio,
} from "../demoAudio.js";
import { EffectGuids } from "../effectGuids.js";
import { getPlaySvg, getStopSvg } from "../iconAssets.js";
import { getNodeEffectInfo } from "../presetV2.js";
import { getLibraryResource } from "../resourceLibrary.js";
import { renderSignalGraphHtml, type SignalGraphRenderOptions } from "../signalPath/graphRender.js";
import { getNodeResourceDisplayName } from "../signalPath/nodeLabels.js";
import { getNodeResourceAtIndex, isPreviewResource } from "../signalPath/nodeResources.js";
import { uiState } from "../state.js";
import type { GraphNode, Preset, PresetScene, SignalGraph } from "../types.js";
import { escapeHtml, idAccentColor } from "../utils.js";
import { uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

export type PresetDetailsBadge = {
  label: string;
  variant?: "default" | "category" | "installed" | "featured";
};

export type PresetDetailsMetaItem = {
  label: string;
  value: string;
  /** Drawn as five stars to press, in place of the value: the rating, and what to do with a new one. */
  stars?: { rating: number | null; onRate: (rating: number | null) => void };
};

export type PresetDetailsCreator = {
  displayName?: string | null;
  handle?: string | null;
  avatarUrl?: string | null;
  bio?: string | null;
};

export type PresetDetailsFooterAction = {
  id: string;
  label: string;
  title?: string;
  primary?: boolean;
  active?: boolean;
  disabled?: boolean;
  onClick: (button: HTMLButtonElement) => void | Promise<void>;
};

export type PresetDetailsLoadedGraph = {
  preset: Preset;
  resolveResourceName?: (resourceType: string | undefined, resourceId: string) => string | undefined;
  resolveBlendName?: (blendId: string) => string | undefined;
  bundledResourceIds?: ReadonlySet<string>;
  remoteResourceNames?: ReadonlyMap<string, string>;
};

export type PresetDetailsView = {
  accentKey: string;
  title: string;
  badges?: PresetDetailsBadge[];
  description?: string | null;
  tags?: string[];
  creator?: PresetDetailsCreator | null;
  moderationNote?: string | null;
  metaItems?: PresetDetailsMetaItem[];
  /** Present when the preset graph is already available synchronously. */
  preset?: Preset | null;
  /** Optional async loader when the preset graph must be fetched (e.g. community download or uncached local preset). */
  loadPreset?: () => Promise<PresetDetailsLoadedGraph>;
  showMissingBadges?: boolean;
  presetIdForLayouts?: string | null;
  resolveResourceName?: (resourceType: string | undefined, resourceId: string) => string | undefined;
  resolveBlendName?: (blendId: string) => string | undefined;
  bundledResourceIds?: ReadonlySet<string>;
  remoteResourceNames?: ReadonlyMap<string, string>;
  footerLeftText?: string;
  /**
   * Called before starting demo audio playback from the details modal so the
   * engine auditions the viewed preset (and selected scene, when applicable).
   */
  ensurePresetActiveForAudition?: (sceneId: string | null) => Promise<boolean | void>;
  /**
   * Called when the user selects a scene tab in the details modal so an active
   * preview or loaded preset switches to that scene immediately.
   */
  onSceneSelected?: (sceneId: string) => void;
  /** Optional scene id to highlight initially (e.g. the currently playing scene). */
  initialSceneId?: string | null;
  headerActions?: PresetDetailsFooterAction[];
  actions?: PresetDetailsFooterAction[];
};

let modalBound = false;
let activeRequestVersion = 0;
let activeScenes: PresetScene[] = [];
let activeSceneIndex = 0;
let activeGraphRenderOptions: SignalGraphRenderOptions = { interactive: false };
let activeOnSceneSelected: ((sceneId: string) => void) | null = null;

export function getActiveDetailsSceneId(): string | null {
  return activeScenes[activeSceneIndex]?.id ?? null;
}

export function getActiveDetailsRequestVersion(): number {
  return activeRequestVersion;
}

function byId<T extends HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

function bindModalChromeOnce(): void {
  if (modalBound) {
    return;
  }
  modalBound = true;

  byId("preset-details-close")?.addEventListener("click", () => {
    closePresetDetailsModal();
  });

  byId("preset-details-modal")?.addEventListener("click", (event) => {
    if (event.target === event.currentTarget) {
      closePresetDetailsModal();
    }
  });
}

export function closePresetDetailsModal(): void {
  activeRequestVersion += 1;
  activeScenes = [];
  activeSceneIndex = 0;
  activeOnSceneSelected = null;
  const modal = byId("preset-details-modal");
  if (modal) {
    modal.style.display = "none";
  }
}

function extractPresetScenes(preset: Preset): PresetScene[] {
  if (Array.isArray(preset.scenes) && preset.scenes.length > 0) {
    const valid = preset.scenes.filter((scene) => scene?.graph);
    if (valid.length > 0) {
      return valid.map((scene, index) => ({
        id: scene.id || `scene-${index + 1}`,
        title: scene.title?.trim() || tr("common.scene", { index: index + 1 }),
        graph: scene.graph,
      }));
    }
  }
  if (preset.graph) {
    return [{ id: "scene-1", title: tr("presets.scene1"), graph: preset.graph }];
  }
  return [];
}

function countGraphEffects(graph: SignalGraph | null | undefined): number {
  if (!graph?.nodes?.length) {
    return 0;
  }
  return graph.nodes.filter(
    (node) => node.type !== EffectGuids.kSplitter && node.type !== EffectGuids.kMixer,
  ).length;
}

function renderBadges(badges: PresetDetailsBadge[]): void {
  const container = byId("preset-details-badges");
  if (!container) {
    return;
  }
  container.innerHTML = badges
    .filter((badge) => badge.label.trim().length > 0)
    .map((badge) => {
      const variantClass = badge.variant && badge.variant !== "default"
        ? ` preset-details-badge--${escapeHtml(badge.variant)}`
        : "";
      return `<span class="preset-details-badge${escapeHtml(variantClass)}">${escapeHtml(badge.label.trim())}</span>`;
    })
    .join("");
}

function renderCreator(creator: PresetDetailsCreator | null | undefined): void {
  const el = byId("preset-details-creator");
  if (!el) {
    return;
  }
  const displayName = creator?.displayName?.trim() || "";
  const handle = creator?.handle?.trim() || "";
  const bio = creator?.bio?.trim() || "";
  const avatarUrl = creator?.avatarUrl?.trim() || "";

  if (!displayName && !handle && !bio && !avatarUrl) {
    el.hidden = true;
    el.innerHTML = "";
    return;
  }

  const avatarMarkup = avatarUrl
    ? `<img class="preset-details-creator-avatar" src="${escapeHtml(avatarUrl)}" alt="${trHtml("common.creatorAvatar")}" loading="lazy" />`
    : "";
  const primaryName = displayName || handle || tr("common.creator");
  const secondaryHandle = displayName && handle && displayName !== handle ? handle : "";

  el.innerHTML = [
    avatarMarkup,
    `<div class="preset-details-creator-info">`,
    `<div class="preset-details-creator-name">${escapeHtml(primaryName)}</div>`,
    secondaryHandle ? `<div class="preset-details-creator-handle">${escapeHtml(secondaryHandle)}</div>` : "",
    bio ? `<div class="preset-details-creator-bio">${escapeHtml(bio)}</div>` : "",
    `</div>`,
  ].join("");
  el.hidden = false;
}

function renderMetaGrid(items: PresetDetailsMetaItem[]): void {
  const grid = byId("preset-details-meta-grid");
  if (!grid) {
    return;
  }
  const valid = items.filter((item) => item.label.trim() && (item.value.trim() || item.stars));
  grid.innerHTML = valid
    .map((item) => [
      `<div class="preset-details-meta-item">`,
      `<span class="preset-details-meta-label">${escapeHtml(item.label)}</span>`,
      item.stars
        ? `<span class="preset-rating-stars" role="group" aria-label="${escapeHtml(item.label)}">${renderStars(item.stars.rating)}</span>`
        : `<span class="preset-details-meta-value" title="${escapeHtml(item.value)}">${escapeHtml(item.value)}</span>`,
      `</div>`,
    ].join(""))
    .join("");

  const rated = valid.find((item) => item.stars)?.stars;
  const stars = Array.from(grid.querySelectorAll<HTMLButtonElement>(".preset-rating-star"));
  stars.forEach((star, index) => star.addEventListener("click", () => {
    if (!rated) return;
    // Pressing the present rating clears it.
    rated.rating = rated.rating === index + 1 ? null : index + 1;
    rated.onRate(rated.rating);
    stars.forEach((other, at) => {
      const lit = rated.rating !== null && at < rated.rating;
      other.classList.toggle("active", lit);
      other.setAttribute("aria-pressed", String(lit));
    });
  }));
}

function renderStars(rating: number | null): string {
  return Array.from({ length: 5 }, (_, index) => {
    const lit = rating !== null && index < rating;
    return `<button class="preset-rating-star${lit ? " active" : ""}" type="button" aria-label="${trHtml("presets.rateOf5", { value: index + 1 })}" aria-pressed="${lit}">★</button>`;
  }).join("");
}

function renderActiveSceneChain(): void {
  const nodesEl = byId("preset-details-chain-nodes");
  if (!nodesEl) {
    return;
  }
  const scene = activeScenes[activeSceneIndex] ?? activeScenes[0] ?? null;
  nodesEl.innerHTML = renderSignalGraphHtml(scene?.graph ?? null, activeGraphRenderOptions);
}

function renderSceneTabs(): void {
  const tabsEl = byId("preset-details-scene-tabs");
  if (!tabsEl) {
    return;
  }
  if (activeScenes.length <= 1) {
    tabsEl.hidden = true;
    tabsEl.innerHTML = "";
    return;
  }

  tabsEl.innerHTML = activeScenes
    .map((scene, index) => {
      const active = index === activeSceneIndex;
      return `<button type="button" role="tab" class="preset-details-scene-tab${active ? " active" : ""}" data-scene-index="${index}" aria-selected="${active ? "true" : "false"}">${escapeHtml(scene.title)}</button>`;
    })
    .join("");
  tabsEl.hidden = false;

  tabsEl.querySelectorAll<HTMLButtonElement>(".preset-details-scene-tab").forEach((btn) => {
    btn.addEventListener("click", () => {
      const next = Number(btn.dataset.sceneIndex ?? 0);
      if (Number.isInteger(next) && next >= 0 && next < activeScenes.length && next !== activeSceneIndex) {
        activeSceneIndex = next;
        renderSceneTabs();
        renderActiveSceneChain();
        const sceneId = activeScenes[activeSceneIndex]?.id;
        if (sceneId) {
          activeOnSceneSelected?.(sceneId);
        }
      }
    });
  });
}

type ResourceSummaryEntry = {
  key: string;
  kind: string;
  name: string;
  status?: string;
  missing?: boolean;
};

function resourceKindLabel(resourceType: string | undefined): string {
  switch ((resourceType ?? "").toLowerCase()) {
    case "nam":
      return "NAM";
    case "ir":
      return tr("common.ir");
    case "wasm":
      return tr("presets.wasm");
    case "plugin":
      return tr("common.plugin");
    default:
      return resourceType ? resourceType.toUpperCase() : tr("common.resource");
  }
}

function collectResourceSummary(
  scenes: PresetScene[],
  options: {
    showMissingBadges: boolean;
    resolveResourceName?: (resourceType: string | undefined, resourceId: string) => string | undefined;
    resolveBlendName?: (blendId: string) => string | undefined;
    bundledResourceIds?: ReadonlySet<string>;
    remoteResourceNames?: ReadonlyMap<string, string>;
  },
): ResourceSummaryEntry[] {
  const seen = new Map<string, ResourceSummaryEntry>();

  const visitNode = (node: GraphNode): void => {
    const blendId = node.config?.blendId?.trim();
    if (blendId) {
      const key = `blend:${blendId}`;
      if (!seen.has(key)) {
        const localBlend = uiState.blendLibrary?.find((entry) => entry.id === blendId);
        const name = localBlend?.name || options.resolveBlendName?.(blendId) || blendId;
        seen.set(key, {
          key,
          kind: tr("common.blend"),
          name,
          status: localBlend ? undefined : (options.showMissingBadges ? tr("common.missing") : tr("presets.included")),
          missing: options.showMissingBadges && !localBlend,
        });
      }
    }

    const typeInfo = getNodeEffectInfo(node);
    const rawResources = Array.isArray(node.resources) ? node.resources : [];
    const slotCount = Math.max(rawResources.length, typeInfo?.requiresResource ? 1 : 0);

    for (let index = 0; index < slotCount; index += 1) {
      const ref = getNodeResourceAtIndex(node, index);
      if (!ref.id && !ref.filePath) {
        continue;
      }
      const rType = rawResources[index]?.resourceType || typeInfo?.resourceType || "resource";
      const id = ref.id || ref.filePath || "";
      const key = `${rType}:${id}`;
      if (seen.has(key)) {
        continue;
      }

      const libraryEntry = ref.id ? getLibraryResource(rType, ref.id) : null;
      const localName = getNodeResourceDisplayName(node, index, rType);
      const resolvedName = (localName && localName !== id ? localName : "")
        || options.resolveResourceName?.(rType, id)
        || options.remoteResourceNames?.get(id)
        || localName
        || id;

      let status: string | undefined;
      let missing = false;
      if (options.showMissingBadges) {
        if (ref.id && !isPreviewResource(ref) && (!libraryEntry || libraryEntry.fileMissing)) {
          status = tr("common.missing");
          missing = true;
        }
      } else if (options.remoteResourceNames?.has(id)) {
        status = libraryEntry && !libraryEntry.fileMissing ? tr("presets.inLibrary") : "TONE3000";
      } else if (options.bundledResourceIds?.has(id)) {
        status = tr("presets.bundled");
      }

      seen.set(key, {
        key,
        kind: resourceKindLabel(rType),
        name: resolvedName,
        status,
        missing,
      });
    }
  };

  scenes.forEach((scene) => {
    scene.graph?.nodes?.forEach(visitNode);
  });

  return Array.from(seen.values());
}

function renderResourcesSummary(entries: ResourceSummaryEntry[]): void {
  const section = byId("preset-details-resources-section");
  const list = byId("preset-details-resources-list");
  if (!section || !list) {
    return;
  }

  if (entries.length === 0) {
    section.hidden = true;
    list.innerHTML = "";
    return;
  }

  list.innerHTML = entries
    .map((entry) => {
      const chipClass = entry.missing
        ? "preset-details-resource-chip preset-details-resource-chip--missing"
        : "preset-details-resource-chip";
      const statusBadge = entry.status
        ? `<span class="preset-details-resource-status${entry.missing ? " preset-details-resource-status--missing" : ""}">${escapeHtml(entry.status)}</span>`
        : "";
      return [
        `<div class="${chipClass}" title="${escapeHtml(entry.name)}">`,
        `<span class="preset-details-resource-kind">${escapeHtml(entry.kind)}</span>`,
        `<span class="preset-details-resource-name">${escapeHtml(entry.name)}</span>`,
        statusBadge,
        `</div>`,
      ].join("");
    })
    .join("");
  section.hidden = false;
}

const REPEAT_ICON_SVG = uiIcon("ui-repeat");

function renderCompactDemoAudio(
  container: HTMLElement,
  requestVersion: number,
  ensurePresetActive?: (sceneId: string | null) => Promise<boolean | void>,
): void {
  if (!hasDemoAudioSources()) {
    container.innerHTML = "";
    return;
  }

  const playing = isDemoAudioPlaying();
  const repeat = Boolean(uiState.demoAudioRepeat);
  const playTitle = playing ? tr("common.stopDemoAudio") : tr("presets.playDemoAudioThroughThis");

  container.innerHTML = [
    `<div class="preset-details-demo-controls" aria-label="${trHtml("common.demoAudio")}">`,
    `<span class="preset-details-demo-label">${trHtml("common.demoAudio2")}</span>`,
    `<select id="preset-details-demo-select" class="preset-details-demo-select themed-select" aria-label="${trHtml("presets.selectDemoAudio")}" title="${trHtml("presets.selectDemoAudio")}">`,
    renderDemoAudioOptionsHtml(),
    `</select>`,
    `<button id="preset-details-demo-play" class="preset-details-demo-btn${playing ? " is-playing" : ""}" type="button" title="${escapeHtml(playTitle)}" aria-label="${escapeHtml(playTitle)}">${playing ? getStopSvg() : getPlaySvg()}</button>`,
    `<button id="preset-details-demo-repeat" class="preset-details-demo-btn${repeat ? " is-active" : ""}" type="button" title="${trHtml("common.repeatDemoAudio")}" aria-label="${trHtml("common.repeatDemoAudio")}" aria-pressed="${repeat ? "true" : "false"}">${REPEAT_ICON_SVG}</button>`,
    `</div>`,
  ].join("");

  const selectEl = container.querySelector<HTMLSelectElement>("#preset-details-demo-select");
  const playBtn = container.querySelector<HTMLButtonElement>("#preset-details-demo-play");
  const repeatBtn = container.querySelector<HTMLButtonElement>("#preset-details-demo-repeat");

  const startAudition = async (): Promise<void> => {
    if (!playBtn) {
      return;
    }
    const sceneId = activeScenes[activeSceneIndex]?.id ?? null;
    playBtn.disabled = true;
    playBtn.classList.add("is-busy");
    playBtn.innerHTML = `<span class="tone-sharing-btn-busy-spinner" aria-hidden="true"></span>`;
    try {
      if (ensurePresetActive) {
        const ready = await ensurePresetActive(sceneId);
        if (ready === false) {
          return;
        }
      }
      if (requestVersion !== activeRequestVersion) {
        return;
      }
      await previewSelectedDemoAudio();
    } finally {
      playBtn.disabled = false;
      playBtn.classList.remove("is-busy");
      const nowPlaying = isDemoAudioPlaying();
      const nextTitle = nowPlaying ? tr("common.stopDemoAudio") : tr("presets.playDemoAudioThroughThis");
      playBtn.innerHTML = nowPlaying ? getStopSvg() : getPlaySvg();
      playBtn.title = nextTitle;
      playBtn.setAttribute("aria-label", nextTitle);
      playBtn.classList.toggle("is-playing", nowPlaying);
    }
  };

  selectEl?.addEventListener("change", () => {
    selectDemoAudioSource(selectEl.value);
    if (isDemoAudioPlaying()) {
      stopDemoAudio();
      void startAudition();
    }
  });

  playBtn?.addEventListener("click", () => {
    if (isDemoAudioPlaying()) {
      stopDemoAudio();
    } else {
      void startAudition();
    }
  });

  repeatBtn?.addEventListener("click", () => {
    setDemoAudioRepeat(!uiState.demoAudioRepeat);
  });
}

function renderHeaderActions(actions: PresetDetailsFooterAction[]): void {
  const container = byId("preset-details-header-actions");
  if (!container) {
    return;
  }
  container.innerHTML = "";
  actions.forEach((action) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "preset-details-header-btn";
    button.dataset.detailsAction = action.id;
    button.textContent = action.label;
    if (action.title) {
      button.title = action.title;
    }
    button.disabled = Boolean(action.disabled);
    button.addEventListener("click", () => {
      void action.onClick(button);
    });
    container.appendChild(button);
  });
}

function renderFooterActions(
  actions: PresetDetailsFooterAction[],
  requestVersion: number,
  options: {
    leftText?: string;
    ensurePresetActiveForAudition?: (sceneId: string | null) => Promise<boolean | void>;
  } = {},
): void {
  const leftEl = byId("preset-details-footer-left");
  const actionsEl = byId("preset-details-footer-actions");
  if (leftEl) {
    if (options.ensurePresetActiveForAudition && hasDemoAudioSources()) {
      renderCompactDemoAudio(leftEl, requestVersion, options.ensurePresetActiveForAudition);
    } else {
      leftEl.textContent = options.leftText ?? "";
    }
  }
  if (!actionsEl) {
    return;
  }

  actionsEl.innerHTML = "";
  actions.forEach((action) => {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.detailsAction = action.id;
    button.textContent = action.label;
    if (action.title) {
      button.title = action.title;
    }
    if (!action.primary) {
      button.className = "secondary";
    }
    if (action.active) {
      button.classList.add("is-active");
      button.setAttribute("aria-pressed", "true");
    }
    button.disabled = Boolean(action.disabled);
    button.addEventListener("click", () => {
      void action.onClick(button);
    });
    actionsEl.appendChild(button);
  });

  const closeBtn = document.createElement("button");
  closeBtn.type = "button";
  closeBtn.className = "secondary preset-details-close";
  closeBtn.textContent = tr("common.close");
  closeBtn.addEventListener("click", () => closePresetDetailsModal());
  actionsEl.appendChild(closeBtn);
}

function appendPresetDerivedMeta(baseMeta: PresetDetailsMetaItem[], preset: Preset, scenes: PresetScene[]): PresetDetailsMetaItem[] {
  const result = [...baseMeta];
  const effectCount = countGraphEffects(scenes[0]?.graph ?? preset.graph);
  result.push({ label: tr("common.effects"), value: `${effectCount}` });
  if (scenes.length > 1) {
    result.push({ label: tr("common.scenes"), value: `${scenes.length}` });
  }
  if (typeof preset.designedPeakInputDbfs === "number" && Number.isFinite(preset.designedPeakInputDbfs)) {
    result.push({ label: tr("presets.inputTarget"), value: `${preset.designedPeakInputDbfs.toFixed(1)} dBFS` });
  }
  if (preset.globals) {
    const { inputTrim, outputTrim } = preset.globals;
    if (typeof inputTrim === "number" && Math.abs(inputTrim) >= 0.05) {
      result.push({ label: tr("presets.inputTrim"), value: `${inputTrim > 0 ? "+" : ""}${inputTrim.toFixed(1)} dB` });
    }
    if (typeof outputTrim === "number" && Math.abs(outputTrim) >= 0.05) {
      result.push({ label: tr("presets.outputTrim"), value: `${outputTrim > 0 ? "+" : ""}${outputTrim.toFixed(1)} dB` });
    }
  }
  return result;
}

/**
 * Opens the Preset Details modal with the supplied view data. If `loadPreset` is
 * provided, metadata displays immediately while the signal chain loads asynchronously.
 */
export function openPresetDetailsView(view: PresetDetailsView): void {
  bindModalChromeOnce();

  const modal = byId("preset-details-modal");
  const content = modal?.querySelector<HTMLElement>(".preset-details-content") ?? null;
  if (!modal || !content) {
    return;
  }

  const requestVersion = ++activeRequestVersion;
  content.style.setProperty("--preset-details-accent", idAccentColor(view.accentKey));

  const titleEl = byId("preset-details-title");
  if (titleEl) {
    titleEl.textContent = view.title.trim() || tr("common.untitledPreset");
  }

  renderBadges(view.badges ?? []);

  const descEl = byId("preset-details-description");
  if (descEl) {
    descEl.textContent = view.description?.trim() ?? "";
  }

  const tagsEl = byId("preset-details-tags");
  if (tagsEl) {
    const tags = (view.tags ?? []).map((t) => t.trim()).filter(Boolean);
    tagsEl.innerHTML = tags
      .map((tag) => `<span class="preset-details-tag">${escapeHtml(tag)}</span>`)
      .join("");
  }

  renderCreator(view.creator);

  const noteEl = byId("preset-details-moderation-note");
  if (noteEl) {
    const note = view.moderationNote?.trim() ?? "";
    noteEl.textContent = note ? tr("presets.moderatorNote", { note }) : "";
    noteEl.hidden = !note;
  }

  const baseMeta = view.metaItems ?? [];
  const showMissingBadges = view.showMissingBadges !== false;
  activeOnSceneSelected = view.onSceneSelected ?? null;

  const applyLoadedPreset = (loaded: PresetDetailsLoadedGraph): void => {
    const scenes = extractPresetScenes(loaded.preset);
    activeScenes = scenes;
    const initialIdx = view.initialSceneId
      ? scenes.findIndex((scene) => scene.id === view.initialSceneId)
      : -1;
    activeSceneIndex = initialIdx >= 0 ? initialIdx : 0;
    activeGraphRenderOptions = {
      interactive: false,
      presetId: view.presetIdForLayouts ?? null,
      showMissingBadges,
      resolveResourceName: loaded.resolveResourceName ?? view.resolveResourceName,
      resolveBlendName: loaded.resolveBlendName ?? view.resolveBlendName,
    };

    if (descEl && !descEl.textContent?.trim() && loaded.preset.description?.trim()) {
      descEl.textContent = loaded.preset.description.trim();
    }

    renderMetaGrid(appendPresetDerivedMeta(baseMeta, loaded.preset, scenes));
    renderSceneTabs();
    renderActiveSceneChain();
    renderResourcesSummary(
      collectResourceSummary(scenes, {
        showMissingBadges,
        resolveResourceName: activeGraphRenderOptions.resolveResourceName,
        resolveBlendName: activeGraphRenderOptions.resolveBlendName,
        bundledResourceIds: loaded.bundledResourceIds ?? view.bundledResourceIds,
        remoteResourceNames: loaded.remoteResourceNames ?? view.remoteResourceNames,
      }),
    );
  };

  renderHeaderActions(view.headerActions ?? []);
  renderFooterActions(view.actions ?? [], requestVersion, {
    leftText: view.footerLeftText,
    ensurePresetActiveForAudition: view.ensurePresetActiveForAudition,
  });
  modal.style.display = "flex";

  if (view.preset && (view.preset.graph?.nodes || view.preset.scenes?.length)) {
    applyLoadedPreset({ preset: view.preset });
    return;
  }

  renderMetaGrid(baseMeta);
  const tabsEl = byId("preset-details-scene-tabs");
  if (tabsEl) {
    tabsEl.hidden = true;
    tabsEl.innerHTML = "";
  }
  const resourcesSection = byId("preset-details-resources-section");
  if (resourcesSection) {
    resourcesSection.hidden = true;
  }

  const nodesEl = byId("preset-details-chain-nodes");
  if (!view.loadPreset) {
    if (nodesEl) {
      nodesEl.innerHTML = `<div class="preset-details-chain-status">${trHtml("presets.signalChainDataUnavailable")}</div>`;
    }
    return;
  }

  if (nodesEl) {
    nodesEl.innerHTML = `<div class="preset-details-chain-status"><span class="tone-sharing-btn-busy-spinner" aria-hidden="true"></span>${trHtml("presets.loadingSignalChain")}</div>`;
  }

  void view.loadPreset()
    .then((loaded) => {
      if (requestVersion !== activeRequestVersion) {
        return;
      }
      applyLoadedPreset(loaded);
    })
    .catch((error: unknown) => {
      if (requestVersion !== activeRequestVersion) {
        return;
      }
      if (nodesEl) {
        const message = error instanceof Error ? error.message : String(error);
        nodesEl.innerHTML = `<div class="preset-details-chain-status preset-details-chain-status--error">${trHtml("presets.couldNotLoadSignalChain", { message: escapeHtml(message) })}</div>`;
      }
    });
}
