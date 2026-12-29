/**
 * Draws the layout on the designer's surface: backgrounds, rectangles, the controls as the effect
 * panel draws them, and text, each marked with the element it stands for so that a press can find
 * it. In preview the controls are the real effect's (livePreview.ts).
 */

import { overlayImageStyle } from "../layoutControlImages.js";
import { colorWithAlpha, imageResolverFor, safeCssValue } from "../layoutRenderer.js";
import { layoutGridSize } from "../layoutTypes.js";
import type { EffectLayout, LayoutBackground, LayoutControl, LayoutRectangleOverlay, LayoutTextLabel } from "../layoutTypes.js";
import type { ParameterDef } from "../presetV2.js";
import { tr } from "../i18n.js";
import { bindPreviewKnobs, controlPreviewElement, defaultControlsBox, designerPreviewNode, designerResourceDefs, renderDefaultControlsPreview } from "./controlPreview.js";
import { appendWidthHandle } from "./controlWidth.js";
import { elementKey, isResourceControl, type LayoutElement } from "./elements.js";
import type { Box, Corner, GuideLines, Point } from "./geometry.js";
import { getLayoutImageUrl } from "./images.js";
import { renderLivePreview, type LiveEffect } from "./livePreview.js";
import type { LayoutResourceCandidate, SelectedElement } from "./types.js";

const CORNERS: Corner[] = ["top-left", "top-right", "bottom-left", "bottom-right"];
/** Grid lines nearer than this on screen are thinned out. */
const MIN_GRID_LINE_GAP = 6;

export interface LayoutCanvasHost {
  getLayout(): EffectLayout | null;
  getEffectType(): string;
  getParamDefs(): ParameterDef[];
  getResourceCandidates(): LayoutResourceCandidate[];
  getSelected(): SelectedElement;
  isPreviewing(): boolean;
  /** The effect in the active chain that preview plays, or null when it is not there. */
  getLiveEffect(): LiveEffect | null;
}

/** A background layer's CSS, as the effect panel draws it. */
export function backgroundStyle(bg: LayoutBackground): Partial<CSSStyleDeclaration> {
  const style: Partial<CSSStyleDeclaration> = {};
  // Filtered as the panel filters them: an imported gradient could otherwise carry
  // url(https://…) and fetch it the moment the designer draws.
  if (bg.type === "color") style.backgroundColor = safeCssValue(bg.value, "transparent");
  else if (bg.type === "gradient") style.background = safeCssValue(bg.value, "transparent");
  else {
    const url = bg.value ? getLayoutImageUrl(bg.value) : null;
    if (url) {
      style.backgroundImage = `url(${url})`;
      style.backgroundSize = bg.size === "custom" ? `${(bg.scale ?? 1) * 100}%`
        : bg.size === "stretch" ? "100% 100%"
          : bg.size === "tile" ? "auto" : bg.size || "contain";
      style.backgroundRepeat = bg.size === "tile" ? "repeat" : "no-repeat";
      style.backgroundPosition = `${bg.offsetX || 0}px ${bg.offsetY || 0}px`;
    }
  }
  if (bg.opacity !== undefined && bg.opacity < 1) style.opacity = String(bg.opacity);
  return style;
}

/** Whether a rectangle's Visible setting hides it with the effect on or off as given. */
export function isOverlayHidden(overlay: LayoutRectangleOverlay, bypassed: boolean): boolean {
  const mode = overlay.style?.visibilityMode ?? "always";
  return mode === "enabled" ? bypassed : mode === "bypassed" ? !bypassed : false;
}

export class LayoutCanvas {
  constructor(
    private readonly canvas: HTMLElement,
    private readonly grid: HTMLElement,
    private readonly controlsLayer: HTMLElement,
    private readonly host: LayoutCanvasHost,
  ) {}

  render(): void {
    const layout = this.host.getLayout();
    if (!layout) return;
    const previewing = this.host.isPreviewing();
    this.canvas.classList.toggle("preview-mode", previewing);
    this.canvas.classList.remove("theme-light", "theme-dark", "theme-classic");
    if (layout.containerTheme) this.canvas.classList.add(`theme-${layout.containerTheme}`);
    this.canvas.querySelectorAll(":scope > [data-element]").forEach((node) => node.remove());
    this.controlsLayer.replaceChildren();

    const live = previewing ? this.host.getLiveEffect() : null;
    const bypassed = this.host.getLiveEffect()?.isBypassed() ?? false;
    [...layout.backgrounds].sort((a, b) => a.layerIndex - b.layerIndex).forEach((bg) => this.canvas.insertBefore(this.backgroundNode(bg), this.grid));

    if (previewing) {
      this.drawOverlays(layout, bypassed, true);
      renderLivePreview(this.controlsLayer, layout, {
        effectType: this.host.getEffectType(),
        paramDefs: this.host.getParamDefs(),
        resources: this.host.getResourceCandidates(),
      }, live);
      return;
    }

    if (layout.useDefaultControls) {
      renderDefaultControlsPreview(this.controlsLayer, layout, this.host.getParamDefs());
      bindPreviewKnobs(this.controlsLayer);
      this.canvas.append(this.defaultControlsFrame(layout));
      this.drawOverlays(layout, bypassed, false);
    } else {
      this.drawOverlays(layout, bypassed, false);
      layout.controls.forEach((control) => this.controlsLayer.append(this.controlNode(layout, control)));
    }
    layout.textLabels.forEach((label) => this.controlsLayer.append(this.labelNode(label)));
    this.markSelection();
  }

  /** The grid's lines, or none; fewer of them when they would be too close to tell apart. */
  drawGrid(visible: boolean, zoom: number): void {
    const step = layoutGridSize(this.host.getLayout());
    const gap = step * Math.max(1, Math.ceil(MIN_GRID_LINE_GAP / (step * zoom)));
    this.grid.classList.toggle("grid-visible", visible);
    this.grid.style.backgroundSize = `${gap}px ${gap}px`;
  }

  /** Puts the outline and the handles on the selected element, without drawing anything again. */
  markSelection(): void {
    this.canvas.querySelectorAll(".layout-resize-handle").forEach((handle) => handle.remove());
    this.canvas.querySelectorAll("[data-element].selected").forEach((node) => node.classList.remove("selected"));
    if (this.host.isPreviewing()) return;
    const selected = this.host.getSelected();
    const node = this.nodeOf(selected);
    if (!selected || !node) return;
    node.classList.add("selected");
    if (selected.type === "overlay" || selected.type === "defaultControls") {
      node.append(...CORNERS.map((corner) => {
        const handle = document.createElement("div");
        handle.className = `layout-resize-handle ${corner}`;
        handle.dataset.corner = corner;
        return handle;
      }));
    } else if (selected.type === "control") {
      const control = this.host.getLayout()?.controls.find((candidate) => candidate.paramKey === selected.paramKey);
      if (control && isResourceControl(control)) appendWidthHandle(node);
    }
  }

  nodeOf(element: SelectedElement): HTMLElement | null {
    if (!element) return null;
    const key = elementKey(element);
    return Array.from(this.canvas.querySelectorAll<HTMLElement>("[data-element]")).find((node) => node.dataset.element === key) ?? null;
  }

  /** The element drawn under `target`, or null for bare surface. */
  elementAt(target: EventTarget | null): LayoutElement | null {
    const node = target instanceof Element ? target.closest<HTMLElement>("[data-element]") : null;
    return (node && drawnElements.get(node)) ?? null;
  }

  /** Where the element is drawn and how large, in the layout's own pixels. */
  boxOf(element: SelectedElement): Box | null {
    const node = this.nodeOf(element);
    return node ? { x: node.offsetLeft, y: node.offsetTop, width: node.offsetWidth, height: node.offsetHeight } : null;
  }

  /** The boxes of everything with a place of its own but `except`: what a moved element lines up with. */
  otherBoxes(except: SelectedElement): Box[] {
    const own = elementKey(except);
    return Array.from(this.canvas.querySelectorAll<HTMLElement>("[data-element]"))
      .filter((node) => node.dataset.element !== own && !node.classList.contains("layout-designer-background"))
      .map((node) => ({ x: node.offsetLeft, y: node.offsetTop, width: node.offsetWidth, height: node.offsetHeight }));
  }

  /** Moves the drawn element while it is dragged. */
  moveNode(element: SelectedElement, point: Point): void {
    const node = this.nodeOf(element);
    if (!node) return;
    const drawn = [node];
    // The standard controls are drawn apart from the frame that is dragged.
    if (element?.type === "defaultControls") drawn.push(...Array.from(this.controlsLayer.querySelectorAll<HTMLElement>(".layout-default-controls-preview")));
    drawn.forEach(({ style }) => {
      style.left = `${point.x}px`;
      style.top = `${point.y}px`;
    });
  }

  showGuides(guides: GuideLines): void {
    this.canvas.querySelectorAll(".layout-guide-line").forEach((line) => line.remove());
    const add = (className: string, property: "left" | "top", at: number) => {
      const line = document.createElement("div");
      line.className = `layout-guide-line ${className}`;
      line.style[property] = `${at}px`;
      this.canvas.append(line);
    };
    guides.vertical.forEach((x) => add("is-vertical", "left", x));
    guides.horizontal.forEach((y) => add("is-horizontal", "top", y));
  }

  private mark(node: HTMLElement, element: LayoutElement): HTMLElement {
    node.dataset.element = elementKey(element);
    drawnElements.set(node, element);
    return node;
  }

  private backgroundNode(bg: LayoutBackground): HTMLElement {
    const layer = document.createElement("div");
    layer.className = `layout-designer-background layer-${bg.layerIndex}`;
    layer.dataset.layerIndex = String(bg.layerIndex);
    Object.assign(layer.style, backgroundStyle(bg));
    return this.mark(layer, { type: "background", layerIndex: bg.layerIndex });
  }

  private drawOverlays(layout: EffectLayout, bypassed: boolean, previewing: boolean): void {
    for (const overlay of layout.overlays ?? []) {
      const hidden = isOverlayHidden(overlay, bypassed);
      if (previewing && hidden) continue;
      this.canvas.append(this.overlayNode(layout, overlay, hidden, previewing));
    }
  }

  private overlayNode(layout: EffectLayout, overlay: LayoutRectangleOverlay, hidden: boolean, previewing: boolean): HTMLElement {
    const style = overlay.style ?? {};
    const toggles = style.toggleBypassOnClick === true;
    const node = document.createElement("div");
    node.className = `layout-rectangle-overlay${toggles ? " is-bypass-toggle" : ""}${hidden ? " is-hidden-now" : ""}`;
    node.dataset.overlayId = overlay.id;
    node.style.left = `${overlay.position.x}px`;
    node.style.top = `${overlay.position.y}px`;
    node.style.width = `${overlay.size.width}px`;
    node.style.height = `${overlay.size.height}px`;
    node.style.borderRadius = `${Math.max(0, style.borderRadius ?? 0)}px`;
    if (!hidden) {
      node.style.backgroundColor = colorWithAlpha(style.backgroundColor || "#000000", style.backgroundOpacity ?? 0.25);
      node.style.border = `${Math.max(0, style.borderWidth ?? 1)}px solid ${style.borderColor || "#ffffff"}`;
      node.style.cssText += overlayImageStyle(overlay, imageResolverFor(layout));
    }
    if (toggles && !previewing) {
      const badge = document.createElement("span");
      badge.className = "layout-overlay-power-badge";
      badge.textContent = tr("layouts.pwr");
      node.append(badge);
    }
    return this.mark(node, { type: "overlay", id: overlay.id });
  }

  /** The control as the effect panel draws it, in a box to press and drag. */
  private controlNode(layout: EffectLayout, control: LayoutControl): HTMLElement {
    const node = document.createElement("div");
    node.className = "layout-control-placeholder";
    node.dataset.paramKey = control.paramKey;
    node.style.left = `${control.position.x}px`;
    node.style.top = `${control.position.y}px`;
    const paramDefs = this.host.getParamDefs();
    const drawn = controlPreviewElement(control, layout, designerPreviewNode(this.host.getEffectType(), paramDefs), paramDefs, designerResourceDefs(this.host.getResourceCandidates()));
    if (drawn) {
      node.append(drawn);
    } else {
      // The panel draws nothing for it (no such parameter or slot on this effect); keep it selectable.
      const missing = document.createElement("div");
      missing.className = "layout-control-missing";
      missing.title = tr("layouts.notShownInThePanel");
      missing.textContent = control.labelOverride || control.paramKey;
      node.append(missing);
    }
    return this.mark(node, { type: "control", paramKey: control.paramKey });
  }

  private labelNode(label: LayoutTextLabel): HTMLElement {
    const node = document.createElement("div");
    node.className = "layout-text-label";
    node.dataset.labelId = label.id;
    node.style.left = `${label.position.x}px`;
    node.style.top = `${label.position.y}px`;
    node.style.fontSize = `${label.fontSize}px`;
    node.style.fontWeight = label.fontWeight || "normal";
    if (label.fontFamily) node.style.fontFamily = label.fontFamily;
    node.style.color = label.color || "var(--text-dark-primary)";
    node.style.textAlign = label.textAlign || "left";
    node.textContent = label.text;
    return this.mark(node, { type: "label", id: label.id });
  }

  /** The standard controls' block: their area when they have one, else the room they take up. */
  private defaultControlsFrame(layout: EffectLayout): HTMLElement {
    const box = defaultControlsBox(this.controlsLayer, layout);
    const node = document.createElement("div");
    node.className = `layout-default-controls-frame${layout.defaultControlsArea ? " has-area" : ""}`;
    node.style.left = `${box.x}px`;
    node.style.top = `${box.y}px`;
    node.style.width = `${box.width}px`;
    node.style.height = `${box.height}px`;
    return this.mark(node, { type: "defaultControls" });
  }
}

const drawnElements = new WeakMap<HTMLElement, LayoutElement>();
