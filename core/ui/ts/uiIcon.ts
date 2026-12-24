import { UI_ICONS } from "./generated/uiIcons.js";

export type UiIconName = keyof typeof UI_ICONS;

/**
 * An interface icon as inline SVG, in the text's colour. The drawing is the shared file
 * images/icons/ui/<name>.svg, which Nano Q and Rune draw too; naming a new one here needs
 * `node tools/gen-ui-icons.mjs`. Markup uses <ssg-icon name="..."></ssg-icon> instead.
 */
export function uiIcon(name: UiIconName, options: { size?: number; className?: string; strokeWidth?: number } = {}): string {
  const [attrs, body] = UI_ICONS[name];
  const all: Record<string, string | number> = { ...attrs };
  if (options.className) all.class = options.className;
  if (options.size) {
    all.width = options.size;
    all.height = options.size;
  }
  if (options.strokeWidth) all["stroke-width"] = options.strokeWidth;
  const text = Object.entries(all).map(([key, value]) => `${key}="${value}"`).join(" ");
  return `<svg ${text} aria-hidden="true" focusable="false">${body}</svg>`;
}

/** The favourite mark everywhere in the app: a heart, filled once it is a favourite. */
export function favouriteIcon(favourite: boolean, size = 14): string {
  return uiIcon(favourite ? "ui-heart-filled" : "ui-heart", { size, className: "favourite-icon" });
}
