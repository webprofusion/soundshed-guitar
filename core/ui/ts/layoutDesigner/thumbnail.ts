/**
 * The small picture of a layout that the layout picker and the layout list show: its backgrounds,
 * rectangles, pictures and text as they are drawn, and a dot for each control.
 */

import type { EffectLayout, LayoutBackground, LayoutRectangleOverlay } from "../layoutTypes.js";
import { getLayoutImageUrl, loadThumbnailImage } from "./images.js";
import type { Box, Size } from "./geometry.js";
import { isOverlayHidden } from "./layoutCanvas.js";

const THUMBNAIL_WIDTH = 280;

/** Splits at the commas that are not inside brackets. */
function splitTopLevel(text: string): string[] {
  const parts: string[] = [];
  let depth = 0, from = 0;
  for (let i = 0; i < text.length; ++i) {
    if (text[i] === "(") ++depth;
    else if (text[i] === ")") --depth;
    else if (text[i] === "," && depth === 0) {
      parts.push(text.slice(from, i));
      from = i + 1;
    }
  }
  parts.push(text.slice(from));
  return parts.map((part) => part.trim()).filter(Boolean);
}

const SIDE_ANGLES: Record<string, number> = {
  top: 0, "top right": 45, "right top": 45, right: 90, "bottom right": 135, "right bottom": 135,
  bottom: 180, "bottom left": 225, "left bottom": 225, left: 270, "top left": 315, "left top": 315,
};

export interface ParsedGradient {
  radial: boolean;
  /** Clockwise from upwards, in degrees, as CSS has it. */
  angle: number;
  stops: { colour: string; at: number }[];
}

/** A CSS linear or radial gradient's colours and direction; null for anything else. */
export function parseGradient(css: string): ParsedGradient | null {
  const match = css.trim().match(/^(?:repeating-)?(linear|radial)-gradient\((.*)\)$/is);
  if (!match) return null;
  const parts = splitTopLevel(match[2]);
  let angle = 180;
  const degrees = parts[0]?.match(/^(-?[\d.]+)deg$/i);
  const side = parts[0]?.match(/^to\s+(.+)$/i);
  if (degrees) angle = Number(degrees[1]);
  else if (side) angle = SIDE_ANGLES[side[1].trim().toLowerCase().replace(/\s+/g, " ")] ?? 180;
  const isShape = match[1].toLowerCase() === "radial" && /^(circle|ellipse|closest|farthest|at\b)/i.test(parts[0] ?? "");
  if (degrees || side || isShape) parts.shift();

  const placed = parts.map((part) => {
    const stop = part.match(/^(.*?)\s+(-?[\d.]+)%(?:\s+-?[\d.]+%)?$/s);
    return { colour: stop ? stop[1] : part, at: stop ? Number(stop[2]) / 100 : null };
  });
  if (placed.length < 2) return null;
  placed[0].at ??= 0;
  placed[placed.length - 1].at ??= 1;
  // Those given no place are spread evenly between their neighbours, and none goes back.
  const stops: ParsedGradient["stops"] = [];
  placed.forEach((stop, index) => {
    let at = stop.at;
    if (at === null) {
      const next = placed.findIndex((other, i) => i > index && other.at !== null);
      const before = stops[index - 1].at;
      at = before + ((placed[next].at ?? 1) - before) / (next - index + 1);
    }
    stops.push({ colour: stop.colour, at: Math.max(stops[index - 1]?.at ?? 0, Math.min(1, at)) });
  });
  return { radial: match[1].toLowerCase() === "radial", angle, stops };
}

function gradientFill(ctx: CanvasRenderingContext2D, css: string, { width, height }: Size): CanvasGradient | null {
  const parsed = parseGradient(css);
  if (!parsed) return null;
  const middle = { x: width / 2, y: height / 2 };
  let fill: CanvasGradient;
  if (parsed.radial) {
    fill = ctx.createRadialGradient(middle.x, middle.y, 0, middle.x, middle.y, Math.hypot(middle.x, middle.y));
  } else {
    const angle = (parsed.angle * Math.PI) / 180;
    const half = (Math.abs(width * Math.sin(angle)) + Math.abs(height * Math.cos(angle))) / 2;
    const dx = Math.sin(angle) * half, dy = -Math.cos(angle) * half;
    fill = ctx.createLinearGradient(middle.x - dx, middle.y - dy, middle.x + dx, middle.y + dy);
  }
  try {
    parsed.stops.forEach(({ colour, at }) => fill.addColorStop(at, colour));
  } catch {
    return null; // A colour the canvas cannot read.
  }
  return fill;
}

/** The size an image of `image` pixels is drawn at in `room`, by CSS background-size's rules. */
export function fittedSize(image: Size, room: Size, fit: string, scale = 1): Size {
  if (fit === "stretch") return { ...room };
  if (fit === "tile") return { ...image };
  const across = room.width / image.width, down = room.height / image.height;
  const by = fit === "custom" ? across * scale : fit === "cover" ? Math.max(across, down) : Math.min(across, down);
  return { width: image.width * by, height: image.height * by };
}

async function drawBackground(ctx: CanvasRenderingContext2D, bg: LayoutBackground, layout: Size): Promise<void> {
  ctx.globalAlpha = bg.opacity ?? 1;
  if (bg.type === "color") {
    ctx.fillStyle = "transparent";
    ctx.fillStyle = bg.value;
    ctx.fillRect(0, 0, layout.width, layout.height);
    return;
  }
  if (bg.type === "gradient") {
    const fill = gradientFill(ctx, bg.value, layout);
    if (!fill) return;
    ctx.fillStyle = fill;
    ctx.fillRect(0, 0, layout.width, layout.height);
    return;
  }
  const url = getLayoutImageUrl(bg.value);
  if (!url) return;
  const image = await loadThumbnailImage(url);
  if (!image.width || !image.height) return;
  const size = fittedSize(image, layout, bg.size || "contain", bg.scale);
  const x = bg.offsetX || 0, y = bg.offsetY || 0;
  if (bg.size !== "tile") {
    ctx.drawImage(image, x, y, size.width, size.height);
    return;
  }
  const first = (offset: number, step: number) => (((offset % step) + step) % step) - step;
  for (let top = first(y, size.height); top < layout.height; top += size.height) {
    for (let left = first(x, size.width); left < layout.width; left += size.width) ctx.drawImage(image, left, top);
  }
}

function roundedPath(ctx: CanvasRenderingContext2D, { x, y, width, height }: Box, radius: number): void {
  const r = Math.max(0, Math.min(radius, width / 2, height / 2));
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + width, y, x + width, y + height, r);
  ctx.arcTo(x + width, y + height, x, y + height, r);
  ctx.arcTo(x, y + height, x, y, r);
  ctx.arcTo(x, y, x + width, y, r);
  ctx.closePath();
}

async function drawOverlay(ctx: CanvasRenderingContext2D, overlay: LayoutRectangleOverlay): Promise<void> {
  const style = overlay.style ?? {};
  const box = { ...overlay.position, ...overlay.size };
  const border = style.borderWidth ?? 1;
  roundedPath(ctx, box, style.borderRadius ?? 0);
  ctx.globalAlpha = style.backgroundOpacity ?? 0.25;
  ctx.fillStyle = style.backgroundColor || "#000000";
  ctx.fill();
  ctx.globalAlpha = 1;
  const url = style.imageId ? getLayoutImageUrl(style.imageId) : null;
  if (url) {
    const image = await loadThumbnailImage(url).catch(() => null);
    if (image?.width && image.height) {
      const size = fittedSize(image, box, style.imageFit ?? "contain");
      ctx.save();
      ctx.clip();
      ctx.drawImage(image, box.x + (box.width - size.width) / 2, box.y + (box.height - size.height) / 2, size.width, size.height);
      ctx.restore();
    }
  }
  if (border > 0) {
    const inset = { x: box.x + border / 2, y: box.y + border / 2, width: box.width - border, height: box.height - border };
    roundedPath(ctx, inset, (style.borderRadius ?? 0) - border / 2);
    ctx.strokeStyle = style.borderColor || "#ffffff";
    ctx.lineWidth = border;
    ctx.stroke();
  }
}

/** The picture as a JPEG data URL, or null where it cannot be drawn. */
export async function layoutThumbnail(layout: EffectLayout): Promise<string | null> {
  const { width, height } = layout.dimensions;
  const scale = Math.min(THUMBNAIL_WIDTH / width, 1);
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(width * scale);
  canvas.height = Math.ceil(height * scale);
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.fillStyle = "#1c1c1c";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  // Everything below is in the layout's own pixels.
  ctx.scale(scale, scale);

  for (const bg of [...layout.backgrounds].sort((a, b) => a.layerIndex - b.layerIndex)) {
    await drawBackground(ctx, bg, layout.dimensions).catch(() => { /* An image that did not load. */ });
    ctx.globalAlpha = 1;
  }
  for (const overlay of layout.overlays ?? []) {
    if (!isOverlayHidden(overlay, false)) await drawOverlay(ctx, overlay);
  }
  if (!layout.useDefaultControls) {
    ctx.fillStyle = "rgba(90, 159, 212, 0.55)";
    const radius = Math.max(4 / scale, 7);
    for (const { position } of layout.controls) {
      ctx.beginPath();
      ctx.arc(position.x + radius, position.y + radius, radius, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  for (const label of layout.textLabels) {
    ctx.font = `${label.fontWeight ?? "normal"} ${label.fontSize}px ${label.fontFamily || "sans-serif"}`;
    ctx.fillStyle = label.color || "#ffffff";
    ctx.textBaseline = "top";
    ctx.fillText(label.text, label.position.x, label.position.y);
  }
  return canvas.toDataURL("image/jpeg", 0.82);
}
