/**
 * Markup the Tone 3000 tab's Discover view and tone page share: a creator's avatar, their
 * verified tick, and their name as a button that opens their tones (`data-t3k-action="creator"`,
 * handled by whichever view it is in).
 */

import { escapeHtml } from "./utils.js";
import type { Tone3000EmbeddedUser } from "./tone3000ApiTypes.js";
import { getTone3000CreatorLabel, getTone3000Initials, safeTone3000PictureUrl } from "./tone3000DiscoverModel.js";
import { trHtml } from "./i18n.js";

export function avatarMarkup(user: Tone3000EmbeddedUser | undefined, size: "sm" | "md" | "lg"): string {
  const label = getTone3000CreatorLabel(user);
  const picture = safeTone3000PictureUrl(user?.avatar_url);
  // The initials sit under the picture and show if it is missing or fails to load.
  return `<span class="t3k-avatar t3k-avatar--${size}" aria-hidden="true">
      <span class="t3k-avatar-initials">${escapeHtml(getTone3000Initials(label))}</span>
      ${picture ? `<img src="${escapeHtml(picture)}" alt="" loading="lazy" />` : ""}
    </span>`;
}

export function verifiedMarkup(user: Tone3000EmbeddedUser | undefined): string {
  return user?.is_verified ? `<span class="t3k-verified" title="${trHtml("tone3000.verifiedCreator")}" aria-label="${trHtml("tone3000.verified")}">✓</span>` : "";
}

export function creatorButtonMarkup(user: Tone3000EmbeddedUser | undefined, className: string): string {
  const username = (user?.username ?? "").replace(/^@+/, "");
  const label = getTone3000CreatorLabel(user);
  if (!username) {
    return `<span class="${escapeHtml(className)}">${escapeHtml(label)}</span>`;
  }
  return `<button type="button" class="${escapeHtml(className)} t3k-creator-link" data-t3k-action="creator" data-username="${escapeHtml(username)}" data-label="${escapeHtml(label)}" title="${trHtml("tone3000.moreTonesBy", { label: escapeHtml(label) })}">${escapeHtml(label)}${verifiedMarkup(user)}</button>`;
}
