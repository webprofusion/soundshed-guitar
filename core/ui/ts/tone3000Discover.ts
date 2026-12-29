/**
 * The Tone 3000 tab's Discover view: this week's trending top 10 chart on the left with the
 * hero carousel beside it on the right, and the most downloaded creators.
 *
 * What it shows comes from tone3000DiscoverModel.ts, which keeps it for an hour; this module
 * fetches only on a miss, on stale data being shown again, or on Refresh/Retry. It knows
 * nothing about the search browser: tone3000Browser.ts owns it and passes in what a click on a
 * tone or a creator should do.
 *
 * The carousel advances every 8 seconds via a timeout, paused while the pointer or keyboard
 * focus is inside the hero, while the tab is hidden, or under reduced motion.
 */

import { escapeHtml } from "./utils.js";
import { dispatchResourceItemDragStart, inferTone3000ResourceType } from "./signalPath/resourceItemDragEvents.js";
import { ensureTone3000Session, isTone3000AuthReady, isTone3000SignedIn, tone3000AuthenticatedFetch } from "./tone3000.js";
import {
  ensureTone3000FavoritesLoaded,
  isTone3000ToneFavoritePending,
  isTone3000ToneFavorited,
  toggleTone3000ToneFavorite,
} from "./tone3000Favorites.js";
import { buildTone3000TrendingUrl, buildTone3000UsersUrl, extractTone3000Tones } from "./tone3000Api.js";
import { backfillTone3000ResourceImages, getTone3000ImageUrl } from "./tone3000Shared.js";
import type { Tone3000PublicUser, Tone3000Tone } from "./tone3000ApiTypes.js";
import {
  describeTone3000Contents,
  describeTone3000Gear,
  formatTone3000CompactCount,
  getCachedTone3000Discover,
  getTone3000CreatorLabel,
  getTone3000Initials,
  isLoadableTone3000Tone,
  storeTone3000Discover,
} from "./tone3000DiscoverModel.js";
import type { Tone3000DiscoverData } from "./tone3000DiscoverModel.js";
import { isTone3000ResultsFresh } from "./tone3000BrowserCache.js";
import { avatarMarkup, creatorButtonMarkup, verifiedMarkup } from "./tone3000Markup.js";
import type { Tone3000ImportState } from "./tone3000LibraryStatus.js";
import { favouriteIcon } from "./uiIcon.js";
import { tr, trHtml } from "./i18n.js";
import { isCompactPhone } from "./compactMode.js";

export interface Tone3000DiscoverHooks {
  openDetails(tone: Tone3000Tone): void;
  importTone(button: HTMLButtonElement, tone: Tone3000Tone): void;
  importStatus(tone: Tone3000Tone): Tone3000ImportState;
  /** Shows a creator's tones in the search view. */
  browseCreator(username: string, label: string): void;
  /** Shows the search view sorted by trending. */
  browseTrending(): void;
  /** When what Discover shows was fetched, or null with nothing shown; for the "Updated" line. */
  onAgeChanged(fetchedAt: number | null): void;
}

const HERO_SLIDE_MS = 8_000;

let root: HTMLElement | null = null;
let hooks: Tone3000DiscoverHooks | null = null;
let data: Tone3000DiscoverData | null = null;
let heroIndex = 0;
let heroTimer: number | null = null;
let heroHovered = false;
let heroFocused = false;
let loadSequence = 0;
let waitingForAccess = false;
let loading = false;

function toneById(toneId: string | undefined): Tone3000Tone | undefined {
  if (!data || !toneId) {
    return undefined;
  }
  return data.trending.find((tone) => String(tone.id) === toneId);
}

// ── Markup ──────────────────────────────────────────────────────────────────────

function importLabel(tone: Tone3000Tone): string {
  return hooks?.importStatus(tone) === "none" ? tr("common.import2") : tr("common.reImport");
}

function libraryBadge(tone: Tone3000Tone): string {
  const status = hooks?.importStatus(tone) ?? "none";
  if (status === "none") {
    return "";
  }
  return `<span class="t3k-badge">${status === "imported" ? trHtml("library.inYourLibrary") : trHtml("common.partlyImported")}</span>`;
}

function heroSlideMarkup(tone: Tone3000Tone, index: number): string {
  const active = index === heroIndex;
  const picture = getTone3000ImageUrl(tone);
  const toneId = escapeHtml(String(tone.id));
  const title = escapeHtml(tone.title?.trim() || tr("common.untitledTone2"));
  const signedIn = isTone3000SignedIn();
  const favorited = signedIn && isTone3000ToneFavorited(tone.id);
  const favPending = signedIn && isTone3000ToneFavoritePending(tone.id);
  const favTitle = favorited ? tr("tone3000.removeFromTone3000Favourites") : tr("tone3000.addToTone3000Favourites");
  const favButton = signedIn
    ? `<button type="button" class="t3k-btn t3k-btn--glass t3k-btn--favorite${favorited ? " is-active" : ""}"`
      + ` data-t3k-action="favorite" data-tone-id="${toneId}"`
      + ` title="${escapeHtml(favTitle)}" aria-label="${escapeHtml(favTitle)}"`
      + ` aria-pressed="${favorited ? "true" : "false"}"${favPending ? " disabled" : ""}>`
      + `<span class="t3k-fav-heart">${favouriteIcon(favorited)}</span>`
      + ` ${favorited ? trHtml("common.favourited") : trHtml("common.favourite")}</button>`
    : "";
  return `
    <article class="t3k-hero-slide${active ? " is-active" : ""}" data-slide="${index}" data-tone-id="${toneId}" aria-roledescription="${trHtml("tone3000.slide")}" aria-label="${trHtml("common.of", { count: index + 1, total: data?.trending.length ?? 0 })}"${active ? "" : " inert"}>
      ${picture
        ? `<img class="t3k-hero-bg" src="${escapeHtml(picture)}" alt="" />`
        : `<div class="t3k-hero-bg t3k-hero-bg--empty"><span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span></div>`}
      <div class="t3k-hero-body">
        <h3 class="t3k-hero-title">${title}</h3>
        <div class="t3k-hero-by">${avatarMarkup(tone.user, "sm")}<span>${trHtml("tone3000.by")}</span>${creatorButtonMarkup(tone.user, "t3k-hero-creator")}</div>
        <div class="t3k-hero-meta">${escapeHtml(describeTone3000Contents(tone))} · ${escapeHtml(describeTone3000Gear(tone.gear))}${libraryBadge(tone)}</div>
        <div class="t3k-hero-stats">
          <span><span aria-hidden="true">↓</span> <strong>${(tone.downloads_count ?? 0).toLocaleString()}</strong> ${trHtml("tone3000.downloads")}</span>
          <span><span aria-hidden="true">♥</span> <strong>${(tone.favorites_count ?? 0).toLocaleString()}</strong> ${trHtml("tone3000.favourites")}</span>
        </div>
        <div class="t3k-hero-actions">
          <button type="button" class="t3k-btn t3k-btn--outline" data-t3k-action="open" data-tone-id="${toneId}">${trHtml("common.details")}</button>
          <button type="button" class="t3k-btn t3k-btn--glass" data-t3k-action="import" data-tone-id="${toneId}">${escapeHtml(importLabel(tone))}</button>
          ${favButton}
        </div>
      </div>
    </article>`;
}

function heroMarkup(trending: Tone3000Tone[]): string {
  if (!trending.length) {
    return `<section class="t3k-hero t3k-hero--empty"><div class="t3k-message">${trHtml("tone3000.trendingTonesCouldNotBe")} <button type="button" class="t3k-text-btn" data-t3k-action="retry">${trHtml("common.retry")}</button></div></section>`;
  }
  const dots = trending.map((tone, index) => `
      <button type="button" class="t3k-hero-dot${index === heroIndex ? " is-active" : ""}" data-t3k-hero-index="${index}" aria-label="${trHtml("tone3000.goTo", { index: index + 1, title: escapeHtml(tone.title ?? "") })}"${index === heroIndex ? ` aria-current="true"` : ""}></button>`).join("");
  return `
    <section class="t3k-hero" aria-roledescription="${trHtml("tone3000.carousel")}" aria-label="${trHtml("tone3000.tone3000HotList")}" tabindex="0">
      ${trending.map((tone, index) => heroSlideMarkup(tone, index)).join("")}
      <div class="t3k-hero-dots">${dots}</div>
    </section>`;
}

function chartMarkup(trending: Tone3000Tone[]): string {
  if (!trending.length) {
    return "";
  }
  const rows = trending.map((tone, index) => {
    const picture = getTone3000ImageUrl(tone);
    const favMark = isTone3000SignedIn() && isTone3000ToneFavorited(tone.id)
      ? `<span class="t3k-chart-fav" title="${trHtml("common.favourited")}" aria-label="${trHtml("common.favourited")}">♥</span>`
      : "";
    return `
      <li data-tone-id="${escapeHtml(String(tone.id))}">
        <button type="button" class="t3k-chart-row${index === heroIndex ? " is-active" : ""}" data-t3k-hero-index="${index}">
          <span class="t3k-chart-rank">${index + 1}</span>
          <span class="t3k-chart-thumb" aria-hidden="true">
            <span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span>
            ${picture ? `<img src="${escapeHtml(picture)}" alt="" loading="lazy" />` : ""}
          </span>
          <span class="t3k-chart-text">
            <span class="t3k-chart-title">${escapeHtml(tone.title?.trim() || tr("common.untitledTone2"))}</span>
            <span class="t3k-chart-creator">${escapeHtml(getTone3000CreatorLabel(tone.user))}</span>
          </span>
          ${favMark}
          <span class="t3k-chart-downloads" title="${trHtml("common.downloads", { count: escapeHtml((tone.downloads_count ?? 0).toLocaleString()) })}"><span aria-hidden="true">↓</span> ${formatTone3000CompactCount(tone.downloads_count)}</span>
        </button>
      </li>`;
  }).join("");
  return `
    <aside class="t3k-chart" aria-label="${trHtml("common.popular")}">
      <header class="t3k-chart-head">
        <h4>${trHtml("common.popularCaptures")}</h4>
        <span>${trHtml("tone3000.theMostDownloadedCapturesRight")}</span>
      </header>
      <ol class="t3k-chart-list">${rows}</ol>
      <button type="button" class="t3k-text-btn t3k-chart-more" data-t3k-action="trending-all">${trHtml("tone3000.popularInEachCategory")}</button>
    </aside>`;
}

function creatorCardMarkup(user: Tone3000PublicUser): string {
  const username = (user.username ?? "").replace(/^@+/, "");
  const label = getTone3000CreatorLabel(user);
  const tones = user.tones_count ?? 0;
  return `
    <button type="button" class="t3k-creator" data-t3k-action="creator" data-username="${escapeHtml(username)}" data-label="${escapeHtml(label)}" title="${escapeHtml(user.bio?.trim().slice(0, 200) || tr("common.tonesBy", { label }))}">
      ${avatarMarkup(user, "lg")}
      <span class="t3k-creator-name">${escapeHtml(label)}${verifiedMarkup(user)}</span>
      <span class="t3k-creator-stat">${trHtml("tone3000.tones", { count: tones.toLocaleString() })}</span>
      <span class="t3k-creator-stat"><span aria-hidden="true">↓</span> ${formatTone3000CompactCount(user.downloads_count)}</span>
    </button>`;
}

function creatorsMarkup(): string {
  if (!data) {
    return "";
  }
  const creators = data.creators.filter((user) => user.username);
  const body = creators.length
    ? `<div class="t3k-creator-strip" id="t3k-creator-strip">${creators.map(creatorCardMarkup).join("")}</div>`
    : `<div class="t3k-message">${data.creatorsFailed ? trHtml("tone3000.creatorsCouldNotBeLoaded") : trHtml("tone3000.noCreatorsToShow")} <button type="button" class="t3k-text-btn" data-t3k-action="retry">${trHtml("common.retry")}</button></div>`;
  return `
    <section class="t3k-creators" aria-label="${trHtml("common.creators")}">
      <header class="t3k-section-head">
        <div>
          <h4>${trHtml("common.creators")}</h4>
          <p>${trHtml("tone3000.whoIsBehindTheMost")}</p>
        </div>
        ${creators.length ? `<div class="t3k-scroll-btns">
          <button type="button" class="t3k-round-btn" data-t3k-action="creators-prev" aria-label="${trHtml("tone3000.scrollCreatorsLeft")}">‹</button>
          <button type="button" class="t3k-round-btn" data-t3k-action="creators-next" aria-label="${trHtml("tone3000.scrollCreatorsRight")}">›</button>
        </div>` : ""}
      </header>
      ${body}
    </section>`;
}

function render(): void {
  if (!root) {
    return;
  }
  if (!data) {
    return;
  }
  heroIndex = data.trending.length ? Math.min(heroIndex, data.trending.length - 1) : 0;
  const scroll = root.scrollTop;
  root.innerHTML = `
    <div class="t3k-top">
      ${chartMarkup(data.trending)}
      ${heroMarkup(data.trending)}
    </div>
    ${creatorsMarkup()}`;
  heroFocused = false;
  root.scrollTop = scroll;
  root.classList.toggle("is-loading", loading);
}

function renderMessage(message: string, retry = false): void {
  if (!root) {
    return;
  }
  stopHeroTimer();
  heroHovered = false;
  heroFocused = false;
  root.classList.remove("is-loading");
  root.innerHTML = `<div class="t3k-message t3k-message--page">${escapeHtml(message)}${retry ? ` <button type="button" class="t3k-text-btn" data-t3k-action="retry">${trHtml("common.retry")}</button>` : ""}</div>`;
}

function renderSkeleton(): void {
  if (!root) {
    return;
  }
  stopHeroTimer();
  heroHovered = false;
  heroFocused = false;
  root.classList.add("is-loading");
  root.innerHTML = `
    <div class="t3k-top" aria-busy="true">
      <aside class="t3k-chart t3k-skeleton"></aside>
      <section class="t3k-hero t3k-skeleton"><div class="t3k-message">${trHtml("common.discovering")}</div></section>
    </div>`;
}

// ── Behaviour ───────────────────────────────────────────────────────────────────

function stopHeroTimer(): void {
  if (heroTimer !== null) {
    window.clearTimeout(heroTimer);
    heroTimer = null;
  }
}

function isHeroHeld(): boolean {
  // A phone leaves the hero out (css/compact/page-bar.css).
  if (!root || document.hidden || root.offsetParent === null || isCompactPhone()) {
    return true;
  }
  if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
    return true;
  }
  return heroHovered || heroFocused;
}

function scheduleHeroAdvance(): void {
  stopHeroTimer();
  if (!data || data.trending.length < 2 || isHeroHeld()) {
    return;
  }
  heroTimer = window.setTimeout(() => {
    heroTimer = null;
    if (!data || data.trending.length < 2 || isHeroHeld()) {
      return;
    }
    setHero(heroIndex + 1);
  }, HERO_SLIDE_MS);
}

/** Moves the hero to a slide without redrawing the rest, and restarts its auto-advance timer. */
function setHero(index: number): void {
  if (!root || !data?.trending.length) {
    return;
  }
  const count = data.trending.length;
  heroIndex = ((index % count) + count) % count;
  root.querySelectorAll<HTMLElement>(".t3k-hero-slide").forEach((slide) => {
    const active = Number(slide.dataset.slide) === heroIndex;
    slide.classList.toggle("is-active", active);
    slide.toggleAttribute("inert", !active);
  });
  root.querySelectorAll<HTMLElement>("[data-t3k-hero-index]").forEach((button) => {
    const active = Number(button.dataset.t3kHeroIndex) === heroIndex;
    button.classList.toggle("is-active", active);
    if (button.classList.contains("t3k-hero-dot")) {
      if (active) {
        button.setAttribute("aria-current", "true");
      } else {
        button.removeAttribute("aria-current");
      }
    }
  });
  scheduleHeroAdvance();
}

function show(next: Tone3000DiscoverData): void {
  data = next;
  loading = false;
  render();
  scheduleHeroAdvance();
  hooks?.onAgeChanged(next.fetchedAt);
}

/** `users` answers `{ data: [...] }` like the tone listings. */
function extractUsers(payload: unknown): Tone3000PublicUser[] {
  const list = Array.isArray(payload) ? payload : (payload as { data?: unknown } | null)?.data;
  return Array.isArray(list)
    ? list.filter((user): user is Tone3000PublicUser => Boolean(user) && typeof (user as Tone3000PublicUser).username === "string")
    : [];
}

type Settled = { status: "fulfilled"; value: unknown } | { status: "rejected"; reason: unknown };

/** Promise.allSettled for one promise (the UI's target library predates it). */
function settle(promise: Promise<unknown>): Promise<Settled> {
  return promise.then(
    (value): Settled => ({ status: "fulfilled", value }),
    (reason: unknown): Settled => ({ status: "rejected", reason }),
  );
}

async function fetchJson(url: string): Promise<unknown> {
  const response = await tone3000AuthenticatedFetch(url);
  if (!response.ok) {
    throw new Error(tr("common.tone3000Answered", { status: response.status }));
  }
  return response.json();
}

/**
 * Shows Discover, from the cache if it holds this within the hour, else from Tone3000.
 * `refresh` always asks Tone3000: Refresh and Retry.
 */
export async function loadTone3000Discover(options: { refresh?: boolean } = {}): Promise<void> {
  if (!root) {
    return;
  }
  if (isTone3000SignedIn()) {
    void ensureTone3000FavoritesLoaded({ force: options.refresh });
  }
  if (!options.refresh) {
    const cached = getCachedTone3000Discover();
    if (cached) {
      waitingForAccess = false;
      if (cached !== data) {
        show(cached);
      } else {
        hooks?.onAgeChanged(cached.fetchedAt);
      }
      return;
    }
  }

  const sequence = ++loadSequence;
  const isStale = (): boolean => sequence !== loadSequence;

  await ensureTone3000Session();
  if (isStale()) return;

  waitingForAccess = !isTone3000AuthReady();
  if (waitingForAccess) {
    data = null;
    renderMessage(tr("tone3000.addATone3000ApiKeyIn"));
    hooks?.onAgeChanged(null);
    return;
  }

  loading = true;
  if (data) {
    root.classList.add("is-loading");
  } else {
    renderSkeleton();
  }

  const [trending, creators] = await Promise.all([
    settle(fetchJson(buildTone3000TrendingUrl())),
    settle(fetchJson(buildTone3000UsersUrl("downloads", 10))),
  ]);
  if (isStale()) return;

  if (trending.status === "rejected" && creators.status === "rejected") {
    loading = false;
    const reason = trending.reason instanceof Error ? trending.reason.message : String(trending.reason);
    if (data) {
      root.classList.remove("is-loading");
    } else {
      renderMessage(tr("tone3000.tone3000CouldNotBeReached", { reason }), true);
      hooks?.onAgeChanged(null);
    }
    return;
  }

  const trendingTones = trending.status === "fulfilled" ? extractTone3000Tones(trending.value).filter(isLoadableTone3000Tone) : [];
  backfillTone3000ResourceImages(trendingTones);

  const next: Tone3000DiscoverData = {
    trending: trendingTones.slice(0, 10),
    creators: creators.status === "fulfilled" ? extractUsers(creators.value) : [],
    creatorsFailed: creators.status === "rejected",
    fetchedAt: Date.now(),
  };
  // A partial answer is shown but not kept, so the next look asks again for what failed.
  if (trending.status === "fulfilled" && creators.status === "fulfilled") {
    storeTone3000Discover(next);
  }
  heroIndex = 0;
  show(next);
}

/**
 * Discover has come back on screen. It fetches only if what it shows has gone stale, or if it
 * stopped for want of a key and there may be one now.
 */
export function refreshTone3000DiscoverOnShow(): void {
  if (waitingForAccess || (data && !isTone3000ResultsFresh(data))) {
    void loadTone3000Discover();
    return;
  }
  if (data) {
    scheduleHeroAdvance();
    hooks?.onAgeChanged(data.fetchedAt);
  }
}

export function isTone3000DiscoverWaitingForAccess(): boolean {
  return waitingForAccess;
}

/** Redraws the library badges and Import labels, e.g. after an import. */
export function refreshTone3000DiscoverStatus(): void {
  if (data) {
    render();
    scheduleHeroAdvance();
  }
}

/** Where a tone stands in this week's hot list (1 to 10), from what Discover last fetched; null if it is not on it. */
export function getTone3000HotListRank(tone: Tone3000Tone): number | null {
  const index = data?.trending.findIndex((entry) => String(entry.id) === String(tone.id)) ?? -1;
  return index >= 0 ? index + 1 : null;
}

export function getTone3000DiscoverFetchedAt(): number | null {
  return data?.fetchedAt ?? null;
}

function handleClick(event: MouseEvent): void {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-t3k-action], [data-t3k-hero-index]");
  if (!target || !root || !hooks) {
    return;
  }
  if (target.dataset.t3kHeroIndex !== undefined) {
    const index = Number(target.dataset.t3kHeroIndex);
    const pressed = data?.trending[index];
    // With no hero beside the chart, a row of it opens its tone.
    if (isCompactPhone() && pressed) hooks.openDetails(pressed);
    else setHero(index);
    return;
  }
  const tone = toneById(target.dataset.toneId);
  switch (target.dataset.t3kAction) {
    case "open":
      if (tone) hooks.openDetails(tone);
      break;
    case "import":
      if (tone && target instanceof HTMLButtonElement) hooks.importTone(target, tone);
      break;
    case "favorite":
      if (tone) void toggleTone3000ToneFavorite(tone);
      break;
    case "creator":
      if (target.dataset.username) hooks.browseCreator(target.dataset.username, target.dataset.label || target.dataset.username);
      break;
    case "trending-all":
      hooks.browseTrending();
      break;
    case "creators-prev":
    case "creators-next": {
      const strip = root.querySelector<HTMLElement>(".t3k-creator-strip");
      if (strip) {
        const step = Math.max(160, strip.clientWidth * 0.8);
        strip.scrollBy({ left: target.dataset.t3kAction === "creators-next" ? step : -step, behavior: "smooth" });
      }
      break;
    }
    case "retry":
      void loadTone3000Discover({ refresh: true });
      break;
    default:
      break;
  }
}

export function initTone3000Discover(element: HTMLElement, discoverHooks: Tone3000DiscoverHooks): void {
  if (root) {
    return;
  }
  root = element;
  hooks = discoverHooks;
  root.addEventListener("click", handleClick);
  root.addEventListener("pointerdown", (event: PointerEvent) => {
    if (event.button !== 0) {
      return;
    }
    const target = event.target as Element | null;
    if (!target || target.closest("button, a, input")) {
      return;
    }
    const card = target.closest<HTMLElement>("[data-tone-id]");
    const toneId = card?.dataset.toneId ?? "";
    if (!card || !toneId) {
      return;
    }
    const tone = toneById(toneId);
    if (!tone) {
      return;
    }
    dispatchResourceItemDragStart({
      source: card,
      pointerEvent: event,
      payload: {
        kind: "tone3000-tone",
        resourceType: inferTone3000ResourceType(tone),
        tone,
        name: tone.title || tone.name || toneId,
      },
    });
  });
  root.addEventListener("pointerover", (event) => {
    if ((event.target as HTMLElement | null)?.closest(".t3k-hero")) {
      heroHovered = true;
      stopHeroTimer();
    }
  });
  root.addEventListener("pointerout", (event) => {
    const hero = (event.target as HTMLElement | null)?.closest(".t3k-hero");
    const related = event.relatedTarget as Node | null;
    if (hero && (!related || !hero.contains(related))) {
      heroHovered = false;
      scheduleHeroAdvance();
    }
  });
  root.addEventListener("focusin", (event) => {
    if ((event.target as HTMLElement | null)?.closest(".t3k-hero")) {
      heroFocused = true;
      stopHeroTimer();
    }
  });
  root.addEventListener("focusout", (event) => {
    const hero = (event.target as HTMLElement | null)?.closest(".t3k-hero");
    const related = event.relatedTarget as Node | null;
    if (hero && (!related || !hero.contains(related))) {
      heroFocused = false;
      scheduleHeroAdvance();
    }
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      stopHeroTimer();
    } else {
      scheduleHeroAdvance();
    }
  });
  root.addEventListener("keydown", (event) => {
    const hero = (event.target as HTMLElement | null)?.closest(".t3k-hero");
    if (hero && (event.key === "ArrowRight" || event.key === "ArrowLeft")) {
      event.preventDefault();
      setHero(heroIndex + (event.key === "ArrowRight" ? 1 : -1));
    }
  });
  // A picture that fails to load is hidden; the initials under it show instead. (An inline
  // onerror would be blocked by the page's script policy.)
  root.addEventListener("error", (event) => {
    const target = event.target as HTMLElement | null;
    if (target instanceof HTMLImageElement) {
      target.classList.add("is-broken");
    }
  }, true);
}
