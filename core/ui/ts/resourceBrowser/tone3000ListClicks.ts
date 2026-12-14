/**
 * Clicks in the Tone3000 tab's tone list (tone3000Tab.ts): favourite, expand, the Models and
 * Details sections, Import All and Create Blend, Find similar, and a model row's preview and
 * Select. The tab passes what they act on as a `Tone3000ListClickContext`.
 */

import type { Tone3000Model, Tone3000SimilarModel, Tone3000Tone } from "../tone3000ApiTypes.js";
import { toggleTone3000ToneFavorite } from "../tone3000Favorites.js";
import { isDoubleClickExempt, isSecondClickOfDouble } from "./helpers.js";
import type { Tone3000TabHost } from "./tone3000Tab.js";

/** The model a click on a row's Select pointed at, and when: what a double click means. */
export interface Tone3000ModelClick {
  data: DOMStringMap;
  at: number;
}

export interface Tone3000ListClickContext {
  list: HTMLElement | null;
  tones: Tone3000Tone[];
  expandedToneId: string | null;
  toneModelsCache: Map<string, Tone3000Model[]>;
  similarMatchesByToneId: Map<string, Tone3000SimilarModel>;
  lastModelClick: Tone3000ModelClick | null;
  rememberModelClick(click: Tone3000ModelClick): void;
  /** Switch the expanded tone between its Models and Details sections. */
  showSection(section: "models" | "details"): void;
  toggleExpanded(toneId: string): Promise<void>;
  importAll(tone: Tone3000Tone, models: Tone3000Model[], createBlend: boolean): Promise<void>;
  /** Search by the model's sound; false when the tab has no audio search. */
  findSimilar(tone: Tone3000Tone, model: Tone3000Model): Promise<boolean>;
  host: Pick<Tone3000TabHost, "selectAndImportModel" | "getPreviewLoading" | "getPreviewState" | "cancelPreview" | "startPreview">;
}

export async function handleTone3000ListClick(event: Event, ctx: Tone3000ListClickContext): Promise<void> {
  const target = event.target as HTMLElement | null;
  if (!target) {
    return;
  }

  // Handle favourite toggle button (before header click so it does not expand/collapse)
  const favBtn = target.closest(".resource-browser-tone-fav-toggle") as HTMLButtonElement | null;
  if (favBtn) {
    const toneId = favBtn.dataset.toneId;
    const tone = ctx.tones.find((t) => String(t.id) === toneId);
    if (tone) {
      await toggleTone3000ToneFavorite(tone);
    }
    return;
  }

  // Handle expand button
  const expandBtn = target.closest(".resource-browser-tone-expand") as HTMLButtonElement | null;
  if (expandBtn) {
    const toneId = expandBtn.dataset.toneId;
    if (toneId) {
      await ctx.toggleExpanded(toneId);
    }
    return;
  }

  const sectionTabBtn = target.closest(".resource-browser-tone-section-tab") as HTMLButtonElement | null;
  if (sectionTabBtn) {
    const toneId = sectionTabBtn.dataset.toneId;
    const section = sectionTabBtn.dataset.toneSection;
    if (!toneId || ctx.expandedToneId !== toneId) {
      return;
    }
    if (section === "models" || section === "details") {
      ctx.showSection(section);
    }
    return;
  }

  // Expand/collapse when the user clicks anywhere on the tone row header.
  const toneHeader = target.closest(".resource-browser-tone-header") as HTMLElement | null;
  if (toneHeader) {
    const toneContainer = toneHeader.closest(".resource-browser-tone") as HTMLElement | null;
    const toneId = toneContainer?.dataset.toneId;
    if (toneId) {
      await ctx.toggleExpanded(toneId);
    }
    return;
  }

  const importAllBtn = target.closest(".resource-browser-tone-import-all, .resource-browser-tone-create-blend") as HTMLButtonElement | null;
  if (importAllBtn) {
    const toneId = importAllBtn.dataset.toneId ?? "";
    const tone = ctx.tones.find((t) => String(t.id) === toneId);
    const models = ctx.toneModelsCache.get(toneId);
    if (tone && models) {
      await ctx.importAll(tone, models, importAllBtn.classList.contains("resource-browser-tone-create-blend"));
    }
    return;
  }

  // Handle "Find similar" on an A2 model row before preview/select
  const similarBtn = target.closest(".resource-browser-model-similar") as HTMLButtonElement | null;
  if (similarBtn) {
    const toneId = similarBtn.dataset.toneId ?? "";
    const modelId = similarBtn.dataset.modelId ?? "";
    const tone = ctx.tones.find((t) => String(t.id) === toneId);
    const model = ctx.toneModelsCache.get(toneId)?.find((m) => String(m.id) === modelId)
      ?? ctx.similarMatchesByToneId.get(toneId)?.model;
    if (tone && model) {
      await ctx.findSimilar(tone, model);
    }
    return;
  }

  // What is left is a model row: its preview or Select button, or the row itself.
  const modelRow = target.closest(".resource-browser-model") as HTMLElement | null;
  const rowSelectBtn = modelRow?.querySelector<HTMLButtonElement>(".resource-browser-model-select");
  if (!modelRow || !rowSelectBtn) {
    return;
  }
  ctx.rememberModelClick({ data: { ...rowSelectBtn.dataset }, at: Date.now() });
  if (isSecondClickOfDouble(event)) {
    return;
  }

  if (target.closest(".resource-browser-model-select")) {
    const { toneId = "", modelId = "", modelUrl = "", modelName = "" } = rowSelectBtn.dataset;
    await ctx.host.selectAndImportModel(toneId, modelId, modelUrl, modelName);
    return;
  }

  // A click on the row previews it, as a click on a row does in the library and
  // folder tabs. The preview button does the same, and stops the one playing.
  const previewBtn = modelRow.querySelector<HTMLButtonElement>(".resource-browser-model-preview");
  if (!previewBtn || previewBtn.hidden) {
    return;
  }
  const toneId = previewBtn.dataset.toneId ?? "";
  const modelId = previewBtn.dataset.modelId ?? "";
  const loading = ctx.host.getPreviewLoading();
  if (loading?.toneId === toneId && loading.modelId === modelId) {
    return;
  }
  const previewState = ctx.host.getPreviewState();
  if (previewState?.toneId === toneId && previewState.modelId === modelId) {
    if (target.closest(".resource-browser-model-preview")) {
      ctx.host.cancelPreview();
    }
    return;
  }
  await ctx.host.startPreview(toneId, modelId, previewBtn.dataset.modelUrl ?? "");
}

/// A double click on a model row takes it, the same as Select. The first click
/// of the pair started a preview, which repaints the list, so the second click
/// may land on a fresh row or on the list itself: what the first click hit is
/// the model the user meant.
export async function handleTone3000ListDoubleClick(event: Event, ctx: Tone3000ListClickContext): Promise<void> {
  const target = event.target as HTMLElement | null;
  if (!target || isDoubleClickExempt(target) || target.closest(".resource-browser-tone-header, .resource-browser-tone-section-tabs")) {
    return;
  }
  const rowSelectBtn = target.closest(".resource-browser-model")?.querySelector<HTMLButtonElement>(".resource-browser-model-select");
  const recent = ctx.lastModelClick && Date.now() - ctx.lastModelClick.at < 1000
    ? ctx.lastModelClick.data
    : null;
  // Only a row, or the bare list a repaint left under the pointer, means "this model".
  const selection = rowSelectBtn ? { ...rowSelectBtn.dataset } : target === ctx.list ? recent : null;
  if (!selection?.toneId || !selection.modelId) {
    return;
  }
  await ctx.host.selectAndImportModel(selection.toneId, selection.modelId, selection.modelUrl ?? "", selection.modelName ?? "");
}
