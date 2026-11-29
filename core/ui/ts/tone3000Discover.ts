/**
 * The Tone 3000 tab's Discover view: this week's trending top 10 as a hero carousel with the
 * chart beside it, a "Something different" suggestion, and the most downloaded creators.
 *
 * What it shows comes from tone3000DiscoverModel.ts, which keeps it for an hour; this module
 * fetches only on a miss, on stale data being shown again, or on Refresh/Retry. It knows
 * nothing about the search browser: tone3000Browser.ts owns it and passes in what a click on a
 * tone or a creator should do.
 *
 * The carousel has no timer. A progress bar's CSS animation runs for each slide and its
 * `animationend` moves to the next, so hovering or focusing the hero (which pauses the
 * animation), hiding the tab (which stops it) and reduced motion (no animation at all) all
 * hold the slide without any code for them.
 */

import { escapeHtml } from "./utils.js";
import { ensureTone3000Session, isTone3000AuthReady, tone3000AuthenticatedFetch } from "./tone3000.js";
import { buildTone3000TrendingUrl, buildTone3000UsersUrl, extractTone3000Tones } from "./tone3000Api.js";
import { backfillTone3000ResourceImages, getTone3000ImageUrl } from "./tone3000Shared.js";
import type { Tone3000PublicUser, Tone3000Tone } from "./tone3000ApiTypes.js";
import {
  describeTone3000Contents,
  describeTone3000Gear,
  describeTone3000GearPlural,
  formatTone3000CompactCount,
  getCachedTone3000Discover,
  getTone3000CreatorLabel,
  getTone3000Initials,
  isLoadableTone3000Tone,
  orderTone3000Suggestions,
  pickTone3000SuggestionGear,
  storeTone3000Discover,
} from "./tone3000DiscoverModel.js";
import type { Tone3000DiscoverData } from "./tone3000DiscoverModel.js";
import { isTone3000ResultsFresh } from "./tone3000BrowserCache.js";
import { avatarMarkup, creatorButtonMarkup, verifiedMarkup } from "./tone3000Markup.js";
import type { Tone3000ImportState } from "./tone3000LibraryStatus.js";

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

let root: HTMLElement | null = null;
let hooks: Tone3000DiscoverHooks | null = null;
let data: Tone3000DiscoverData | null = null;
let heroIndex = 0;
let suggestionIndex = 0;
let loadSequence = 0;
let waitingForAccess = false;
let loading = false;

function toneById(toneId: string | undefined): Tone3000Tone | undefined {
  if (!data || !toneId) {
    return undefined;
  }
  return [...data.trending, ...data.suggestions].find((tone) => String(tone.id) === toneId);
}

// ── Markup ──────────────────────────────────────────────────────────────────────

function importLabel(tone: Tone3000Tone): string {
  return hooks?.importStatus(tone) === "none" ? "Import" : "Re-import";
}

function libraryBadge(tone: Tone3000Tone): string {
  const status = hooks?.importStatus(tone) ?? "none";
  if (status === "none") {
    return "";
  }
  return `<span class="t3k-badge">${status === "imported" ? "In your library" : "Partly imported"}</span>`;
}

function heroSlideMarkup(tone: Tone3000Tone, index: number): string {
  const active = index === heroIndex;
  const picture = getTone3000ImageUrl(tone);
  const toneId = escapeHtml(String(tone.id));
  const title = escapeHtml(tone.title?.trim() || "Untitled tone");
  return `
    <article class="t3k-hero-slide${active ? " is-active" : ""}" data-slide="${index}" aria-roledescription="slide" aria-label="${index + 1} of ${data?.trending.length ?? 0}"${active ? "" : " inert"}>
      ${picture
        ? `<img class="t3k-hero-bg" src="${escapeHtml(picture)}" alt="" />`
        : `<div class="t3k-hero-bg t3k-hero-bg--empty"><span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span></div>`}
      <div class="t3k-hero-body">
        <div class="t3k-eyebrow">On the Tone3000 hot list</div>
        <div class="t3k-hero-rank">#${index + 1}</div>
        <h3 class="t3k-hero-title">${title}</h3>
        <div class="t3k-hero-by">${avatarMarkup(tone.user, "sm")}<span>by</span>${creatorButtonMarkup(tone.user, "t3k-hero-creator")}</div>
        <div class="t3k-hero-meta">${escapeHtml(describeTone3000Contents(tone))} · ${escapeHtml(describeTone3000Gear(tone.gear))}${libraryBadge(tone)}</div>
        <div class="t3k-hero-stats">
          <span><span aria-hidden="true">↓</span> <strong>${(tone.downloads_count ?? 0).toLocaleString()}</strong> downloads</span>
          <span><span aria-hidden="true">♥</span> <strong>${(tone.favorites_count ?? 0).toLocaleString()}</strong> favourites</span>
        </div>
        <div class="t3k-hero-actions">
          <button type="button" class="t3k-btn t3k-btn--outline" data-t3k-action="open" data-tone-id="${toneId}">Details</button>
          <button type="button" class="t3k-btn t3k-btn--glass" data-t3k-action="import" data-tone-id="${toneId}">${importLabel(tone)}</button>
        </div>
      </div>
    </article>`;
}

function heroMarkup(trending: Tone3000Tone[]): string {
  if (!trending.length) {
    return `<section class="t3k-hero t3k-hero--empty"><div class="t3k-message">Trending tones could not be loaded. <button type="button" class="t3k-text-btn" data-t3k-action="retry">Retry</button></div></section>`;
  }
  const dots = trending.map((tone, index) => `
      <button type="button" class="t3k-hero-dot${index === heroIndex ? " is-active" : ""}" data-t3k-hero-index="${index}" aria-label="Go to #${index + 1}: ${escapeHtml(tone.title ?? "")}"${index === heroIndex ? ` aria-current="true"` : ""}></button>`).join("");
  return `
    <section class="t3k-hero" aria-roledescription="carousel" aria-label="Tone3000 hot list" tabindex="0">
      ${trending.map((tone, index) => heroSlideMarkup(tone, index)).join("")}
      <div class="t3k-hero-dots">${dots}</div>
      <div class="t3k-hero-progress" aria-hidden="true"><div class="t3k-hero-progress-fill"></div></div>
    </section>`;
}

function chartMarkup(trending: Tone3000Tone[]): string {
  if (!trending.length) {
    return "";
  }
  const rows = trending.map((tone, index) => {
    const picture = getTone3000ImageUrl(tone);
    return `
      <li>
        <button type="button" class="t3k-chart-row${index === heroIndex ? " is-active" : ""}" data-t3k-hero-index="${index}">
          <span class="t3k-chart-rank">${index + 1}</span>
          <span class="t3k-chart-thumb" aria-hidden="true">
            <span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span>
            ${picture ? `<img src="${escapeHtml(picture)}" alt="" loading="lazy" />` : ""}
          </span>
          <span class="t3k-chart-text">
            <span class="t3k-chart-title">${escapeHtml(tone.title?.trim() || "Untitled tone")}</span>
            <span class="t3k-chart-creator">${escapeHtml(getTone3000CreatorLabel(tone.user))}</span>
          </span>
          <span class="t3k-chart-downloads" title="${escapeHtml((tone.downloads_count ?? 0).toLocaleString())} downloads"><span aria-hidden="true">↓</span> ${formatTone3000CompactCount(tone.downloads_count)}</span>
        </button>
      </li>`;
  }).join("");
  return `
    <aside class="t3k-chart" aria-label="Popular">
      <header class="t3k-chart-head">
        <h4>Popular Captures</h4>
        <span>The most downloaded captures right now</span>
      </header>
      <ol class="t3k-chart-list">${rows}</ol>
      <button type="button" class="t3k-text-btn t3k-chart-more" data-t3k-action="trending-all">Most popular in each category →</button>
    </aside>`;
}

function orderedSuggestions(): Tone3000Tone[] {
  if (!data) {
    return [];
  }
  return orderTone3000Suggestions(data.suggestions, (tone) => hooks?.importStatus(tone) !== "none", data.trending);
}

function suggestionMarkup(): string {
  const suggestions = orderedSuggestions();
  if (!data || !suggestions.length) {
    return "";
  }
  const tone = suggestions[suggestionIndex % suggestions.length];
  const picture = getTone3000ImageUrl(tone);
  const toneId = escapeHtml(String(tone.id));
  const inLibrary = hooks?.importStatus(tone) !== "none";
  const loved = (tone.favorites_count ?? 0) > 0 ? `♥ ${(tone.favorites_count ?? 0).toLocaleString()} favourites` : "Fresh on Tone3000";
  return `
    <section class="t3k-suggest" aria-label="Something different">
      <div class="t3k-suggest-art" aria-hidden="true">
        <span>${escapeHtml(getTone3000Initials(tone.title ?? ""))}</span>
        ${picture ? `<img src="${escapeHtml(picture)}" alt="" loading="lazy" />` : ""}
      </div>
      <div class="t3k-suggest-body">
        <div class="t3k-eyebrow">Something different · popular ${escapeHtml(describeTone3000GearPlural(data.suggestionGear))}</div>
        <h4 class="t3k-suggest-title">${escapeHtml(tone.title?.trim() || "Untitled tone")}</h4>
        <div class="t3k-suggest-meta">by ${creatorButtonMarkup(tone.user, "t3k-suggest-creator")} · ${escapeHtml(describeTone3000Gear(tone.gear))} · ${escapeHtml(describeTone3000Contents(tone))}</div>
        <div class="t3k-suggest-note">${escapeHtml(loved)} · ${inLibrary ? "you have this one" : "new to your library"}</div>
      </div>
      <div class="t3k-suggest-actions">
        <button type="button" class="t3k-btn t3k-btn--outline" data-t3k-action="open" data-tone-id="${toneId}">Details</button>
        <button type="button" class="t3k-btn t3k-btn--ghost" data-t3k-action="another"${suggestions.length < 2 ? " disabled" : ""}><span aria-hidden="true">↻</span> Another idea</button>
      </div>
    </section>`;
}

function creatorCardMarkup(user: Tone3000PublicUser): string {
  const username = (user.username ?? "").replace(/^@+/, "");
  const label = getTone3000CreatorLabel(user);
  const tones = user.tones_count ?? 0;
  return `
    <button type="button" class="t3k-creator" data-t3k-action="creator" data-username="${escapeHtml(username)}" data-label="${escapeHtml(label)}" title="${escapeHtml(user.bio?.trim().slice(0, 200) || `Tones by ${label}`)}">
      ${avatarMarkup(user, "lg")}
      <span class="t3k-creator-name">${escapeHtml(label)}${verifiedMarkup(user)}</span>
      <span class="t3k-creator-stat">${tones.toLocaleString()} tone${tones === 1 ? "" : "s"}</span>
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
    : `<div class="t3k-message">${data.creatorsFailed ? "Creators could not be loaded." : "No creators to show."} <button type="button" class="t3k-text-btn" data-t3k-action="retry">Retry</button></div>`;
  return `
    <section class="t3k-creators" aria-label="Creators">
      <header class="t3k-section-head">
        <div>
          <h4>Creators</h4>
          <p>Who is behind the most downloaded captures on Tone3000. Choose one to see everything they share.</p>
        </div>
        ${creators.length ? `<div class="t3k-scroll-btns">
          <button type="button" class="t3k-round-btn" data-t3k-action="creators-prev" aria-label="Scroll creators left">‹</button>
          <button type="button" class="t3k-round-btn" data-t3k-action="creators-next" aria-label="Scroll creators right">›</button>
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
      ${heroMarkup(data.trending)}
      ${chartMarkup(data.trending)}
    </div>
    ${suggestionMarkup()}
    ${creatorsMarkup()}`;
  root.scrollTop = scroll;
  root.classList.toggle("is-loading", loading);
}

function renderMessage(message: string, retry = false): void {
  if (!root) {
    return;
  }
  root.classList.remove("is-loading");
  root.innerHTML = `<div class="t3k-message t3k-message--page">${escapeHtml(message)}${retry ? ` <button type="button" class="t3k-text-btn" data-t3k-action="retry">Retry</button>` : ""}</div>`;
}

function renderSkeleton(): void {
  if (!root) {
    return;
  }
  root.classList.add("is-loading");
  root.innerHTML = `
    <div class="t3k-top" aria-busy="true">
      <section class="t3k-hero t3k-skeleton"><div class="t3k-message">Discovering…</div></section>
      <aside class="t3k-chart t3k-skeleton"></aside>
    </div>
    <section class="t3k-suggest t3k-skeleton"></section>`;
}

// ── Behaviour ───────────────────────────────────────────────────────────────────

/** Moves the hero to a slide without redrawing the rest, and restarts its progress bar. */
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
  const fill = root.querySelector<HTMLElement>(".t3k-hero-progress-fill");
  if (fill) {
    // Restarting a CSS animation: take its class off, make the browser notice, put it back.
    fill.classList.remove("is-running");
    void fill.offsetWidth;
    fill.classList.add("is-running");
  }
}

function startProgress(): void {
  root?.querySelector<HTMLElement>(".t3k-hero-progress-fill")?.classList.add("is-running");
}

function show(next: Tone3000DiscoverData): void {
  data = next;
  loading = false;
  render();
  startProgress();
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
    throw new Error(`Tone3000 answered ${response.status}`);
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
    renderMessage("Add a Tone3000 API key in Settings, or turn on the Soundshed Tone Search API, to discover tones.");
    hooks?.onAgeChanged(null);
    return;
  }

  loading = true;
  if (data) {
    root.classList.add("is-loading");
  } else {
    renderSkeleton();
  }

  const suggestionGear = pickTone3000SuggestionGear(new Date());
  const [trending, creators, suggestions] = await Promise.all([
    settle(fetchJson(buildTone3000TrendingUrl())),
    settle(fetchJson(buildTone3000UsersUrl("downloads", 10))),
    settle(fetchJson(buildTone3000TrendingUrl(suggestionGear))),
  ]);
  if (isStale()) return;

  if (trending.status === "rejected" && creators.status === "rejected" && suggestions.status === "rejected") {
    loading = false;
    const reason = trending.reason instanceof Error ? trending.reason.message : String(trending.reason);
    if (data) {
      root.classList.remove("is-loading");
    } else {
      renderMessage(`Tone3000 could not be reached (${reason}).`, true);
      hooks?.onAgeChanged(null);
    }
    return;
  }

  const trendingTones = trending.status === "fulfilled" ? extractTone3000Tones(trending.value).filter(isLoadableTone3000Tone) : [];
  const suggestionTones = suggestions.status === "fulfilled" ? extractTone3000Tones(suggestions.value).filter(isLoadableTone3000Tone) : [];
  backfillTone3000ResourceImages([...trendingTones, ...suggestionTones]);

  const next: Tone3000DiscoverData = {
    trending: trendingTones.slice(0, 10),
    creators: creators.status === "fulfilled" ? extractUsers(creators.value) : [],
    creatorsFailed: creators.status === "rejected",
    suggestionGear,
    suggestions: suggestionTones,
    fetchedAt: Date.now(),
  };
  // A partial answer is shown but not kept, so the next look asks again for what failed.
  if (trending.status === "fulfilled" && creators.status === "fulfilled" && suggestions.status === "fulfilled") {
    storeTone3000Discover(next);
  }
  heroIndex = 0;
  suggestionIndex = 0;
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
    startProgress();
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
    setHero(Number(target.dataset.t3kHeroIndex));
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
    case "another": {
      suggestionIndex += 1;
      const section = root.querySelector(".t3k-suggest");
      if (section) {
        section.outerHTML = suggestionMarkup();
        root.querySelector<HTMLElement>("[data-t3k-action='another']")?.focus();
      }
      break;
    }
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
  // The progress bar finishing is the carousel's clock.
  root.addEventListener("animationend", (event) => {
    if ((event.target as HTMLElement | null)?.classList.contains("t3k-hero-progress-fill")) {
      setHero(heroIndex + 1);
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
