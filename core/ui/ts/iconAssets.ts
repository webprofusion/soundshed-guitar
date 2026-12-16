const ICON_BASE = "/images/icons";
import { resolveEffectType } from "./effectGuids.js";
import { CATEGORIES, DEFAULT_ICON, EFFECTS } from "./generated/effectPresentation.js";
import type { SharedIconName } from "./generated/uiIcons.js";
import { uiIcon } from "./uiIcon.js";
import { escapeHtml } from "./utils.js";
import { tr } from "./i18n.js";

export type IconKey = SharedIconName;

export function renderIcon(icon: IconKey, className: string, title?: string): string {
  const titleAttr = title ? ` title="${escapeHtml(title)}"` : "";
  return `<span class="${escapeHtml(className)}" style="--icon-url: url('${ICON_BASE}/${icon.startsWith("ui-") ? "ui/" : ""}${icon}.svg')" aria-hidden="true"${titleAttr}></span>`;
}

// Which icon each category and effect shows comes from core/ui/data/effect-presentation.json,
// shared with Soundshed Nano Q. Typing the icons as IconKey here is what makes the
// compiler catch an icon named in the table that renderIcon does not know.

export function getFxCategoryIcon(categoryId: string): string {
  const icon: IconKey = CATEGORIES[categoryId]?.icon ?? DEFAULT_ICON;
  return renderIcon(icon, "fx-category-icon");
}

export function getFxEffectIcon(effectType: string): string {
  const icon: IconKey = EFFECTS[resolveEffectType(effectType)]?.icon ?? DEFAULT_ICON;
  return renderIcon(icon, "fx-effect-icon");
}

export function getBadgeIcon(type: "resource" | "blend", titleOverride?: string): string {
  const icon = type === "resource" ? "ui-folder" : "flask";
  const title = titleOverride ?? (type === "resource" ? tr("app.requiresResource") : tr("common.customBlend2"));
  return renderIcon(icon, "fx-badge-icon", title);
}

/** The glyphs used in dynamic content, inline. */

export function getCheckmarkSvg(): string {
  return uiIcon("ui-check", { size: 16 });
}

export function getPlaySvg(): string {
  return uiIcon("ui-play", { size: 16 });
}

export function getStopSvg(): string {
  return uiIcon("ui-stop", { size: 16 });
}

export function getXMarkSvg(): string {
  return uiIcon("ui-close", { size: 16 });
}
