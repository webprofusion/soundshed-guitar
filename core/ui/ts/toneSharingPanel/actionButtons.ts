/**
 * The icon buttons that appear on every tone card, and the busy state they show
 * while the action behind them is in flight.
 */

import { escapeHtml } from "../utils.js";
import type { ToneActionIcon } from "./types.js";
import { uiIcon } from "../uiIcon.js";
import { tr, trHtml } from "../i18n.js";

export function toneActionIconMarkup(icon: ToneActionIcon): string {
  switch (icon) {
    case "preview":
      return uiIcon("ui-play", { className: "tone-sharing-btn-icon" });
    case "download":
      return uiIcon("ui-download", { className: "tone-sharing-btn-icon" });
    case "share":
      return uiIcon("ui-share", { className: "tone-sharing-btn-icon" });
    case "view":
      return uiIcon("ui-eye", { className: "tone-sharing-btn-icon" });
    case "approve":
      return uiIcon("ui-check", { className: "tone-sharing-btn-icon" });
    case "reject":
      return uiIcon("ui-close", { className: "tone-sharing-btn-icon" });
    case "edit":
      return uiIcon("ui-pencil", { className: "tone-sharing-btn-icon" });
    case "feature":
      return uiIcon("ui-star", { className: "tone-sharing-btn-icon" });
    case "delete":
      return uiIcon("ui-trash", { className: "tone-sharing-btn-icon" });
    case "more":
      return uiIcon("ui-more", { className: "tone-sharing-btn-icon" });
  }
}

/** The admin's feature toggle; tone-sharing-admin.css fills the star while it is featured. */
export function featureToggleButton(kind: "action" | "pack-action", featured: boolean): string {
  return renderToneIconButton({
    kind,
    value: "feature",
    icon: "feature",
    label: featured ? tr("toneSharing.featuredClickToUnfeature") : tr("toneSharing.featureOnTheHomePage"),
    active: featured,
    attrs: { "data-featured": featured ? "true" : "false" },
  });
}

/** Updates a feature toggle in place after the server has accepted the change. */
export function syncFeatureToggleButton(button: HTMLButtonElement, featured: boolean): void {
  button.classList.toggle("is-active", featured);
  button.dataset.featured = featured ? "true" : "false";
  const label = featured ? tr("toneSharing.featuredClickToUnfeature") : tr("toneSharing.featureOnTheHomePage");
  button.setAttribute("title", label);
  button.setAttribute("aria-label", label);
  const text = button.querySelector<HTMLElement>(".tone-sharing-admin-menu-label");
  if (text) {
    text.textContent = featured ? tr("toneSharing.unfeature") : tr("toneSharing.feature");
  }
}

/** Expandable admin actions menu for community preset/pack cards (Feature, Edit, Delete). */
export function renderAdminActionMenu(options: {
  canFeature: boolean;
  featured: boolean;
  canEdit: boolean;
  canDelete: boolean;
}): string {
  const items: string[] = [];
  if (options.canFeature) {
    const label = options.featured ? tr("toneSharing.featuredClickToUnfeature") : tr("toneSharing.featureOnTheHomePage");
    items.push(
      `<button class="tone-sharing-admin-menu-item${options.featured ? " is-active" : ""}" type="button" role="menuitem" data-action="feature" data-featured="${options.featured ? "true" : "false"}" aria-label="${escapeHtml(label)}" title="${escapeHtml(label)}">${toneActionIconMarkup("feature")}<span class="tone-sharing-admin-menu-label">${options.featured ? trHtml("toneSharing.unfeature") : trHtml("toneSharing.feature")}</span></button>`,
    );
  }
  if (options.canEdit) {
    items.push(
      `<button class="tone-sharing-admin-menu-item" type="button" role="menuitem" data-action="admin-edit" aria-label="${trHtml("toneSharing.editAdmin")}" title="${trHtml("toneSharing.editAdmin")}">${toneActionIconMarkup("edit")}<span class="tone-sharing-admin-menu-label">${trHtml("common.edit")}</span></button>`,
    );
  }
  if (options.canDelete) {
    items.push(
      `<button class="tone-sharing-admin-menu-item tone-sharing-admin-menu-item--danger" type="button" role="menuitem" data-action="admin-delete" aria-label="${trHtml("toneSharing.deleteAdmin")}" title="${trHtml("toneSharing.deleteAdmin")}">${toneActionIconMarkup("delete")}<span class="tone-sharing-admin-menu-label">${trHtml("common.delete")}</span></button>`,
    );
  }
  if (!items.length) {
    return "";
  }
  return `
    <div class="tone-sharing-admin-menu">
      <button class="btn btn-secondary tone-sharing-card-btn tone-sharing-card-btn--icon tone-sharing-admin-menu-trigger" type="button" data-admin-menu-toggle aria-haspopup="menu" aria-expanded="false" aria-label="${trHtml("toneSharing.adminActions")}" title="${trHtml("toneSharing.adminActions")}">${toneActionIconMarkup("more")}</button>
      <div class="tone-sharing-admin-menu-list" role="menu" hidden>${items.join("")}</div>
    </div>
  `;
}

export function renderToneIconButton(options: {
  kind: "action" | "pack-action";
  value: string;
  icon: ToneActionIcon;
  label: string;
  primary?: boolean;
  active?: boolean;
  disabled?: boolean;
  attrs?: Record<string, string>;
}): string {
  const className = [
    "btn",
    options.primary ? "btn-primary" : "btn-secondary",
    "tone-sharing-card-btn",
    "tone-sharing-card-btn--icon",
    options.active ? "is-active" : "",
  ].filter(Boolean).join(" ");
  const dataName = options.kind === "action" ? "data-action" : "data-pack-action";
  const attrs = options.attrs
    ? Object.entries(options.attrs)
      .map(([key, value]) => ` ${key}="${escapeHtml(value)}"`)
      .join("")
    : "";

  const disabledAttr = options.disabled ? " disabled" : "";
  return `<button class="${escapeHtml(className)}" type="button" ${dataName}="${escapeHtml(options.value)}" aria-label="${escapeHtml(options.label)}" title="${escapeHtml(options.label)}"${disabledAttr}${attrs}>${toneActionIconMarkup(options.icon)}</button>`;
}

export function setActionButtonBusy(button: HTMLButtonElement, busyLabel: string): () => void {
  const previousHtml = button.innerHTML;
  const previousDisabled = button.disabled;
  const previousMinWidth = button.style.minWidth;
  const previousTitle = button.getAttribute("title");
  const previousAriaLabel = button.getAttribute("aria-label");
  const width = button.getBoundingClientRect().width;
  const iconOnly = button.classList.contains("tone-sharing-card-btn--icon");

  if (width > 0) {
    button.style.minWidth = `${Math.ceil(width)}px`;
  }
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  button.setAttribute("title", busyLabel);
  button.setAttribute("aria-label", busyLabel);
  button.classList.add("is-busy");
  button.innerHTML = iconOnly
    ? `<span class="tone-sharing-btn-busy-spinner" aria-hidden="true"></span>`
    : `<span class="tone-sharing-btn-busy-spinner" aria-hidden="true"></span>${busyLabel}`;

  return () => {
    button.innerHTML = previousHtml;
    button.disabled = previousDisabled;
    button.style.minWidth = previousMinWidth;
    if (previousTitle === null) {
      button.removeAttribute("title");
    } else {
      button.setAttribute("title", previousTitle);
    }
    if (previousAriaLabel === null) {
      button.removeAttribute("aria-label");
    } else {
      button.setAttribute("aria-label", previousAriaLabel);
    }
    button.removeAttribute("aria-busy");
    button.classList.remove("is-busy");
  };
}

export function syncPackPreviewButtons(presetsEl: HTMLElement, activeItemId: string): void {
  presetsEl.querySelectorAll<HTMLElement>(".tone-sharing-pack-preset-row").forEach((row) => {
    row.classList.toggle("is-previewing", row.dataset.itemId === activeItemId);
  });

  presetsEl.querySelectorAll<HTMLButtonElement>("[data-pack-action='preview']").forEach((btn) => {
    const isThis = btn.dataset.itemId === activeItemId;
    btn.innerHTML = toneActionIconMarkup("preview");
    const label = isThis ? tr("common.previewingPreset") : tr("common.previewPreset");
    btn.setAttribute("title", label);
    btn.setAttribute("aria-label", label);
    btn.classList.toggle("is-active", isThis);
    btn.disabled = false;
    btn.removeAttribute("aria-busy");
    btn.classList.remove("is-busy");
    btn.style.minWidth = "";
  });
}

export function syncFeedPreviewButton(card: HTMLElement, isPreviewing: boolean): void {
  card.classList.toggle("is-previewing", isPreviewing);
  const btn = card.querySelector<HTMLButtonElement>("[data-action='preview']");
  if (!btn) {
    return;
  }
  btn.innerHTML = toneActionIconMarkup("preview");
  const label = isPreviewing ? tr("common.previewingPreset") : tr("common.previewPreset");
  btn.setAttribute("title", label);
  btn.setAttribute("aria-label", label);
  btn.classList.toggle("is-active", isPreviewing);
}
