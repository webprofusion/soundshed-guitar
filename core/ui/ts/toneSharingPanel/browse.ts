/**
 * The browse dispatcher: which feed each mode shows, and the refresh that has to
 * happen once an install has changed what "installed" means.
 */

import { escapeHtml } from "../utils.js";
import { apiFetch, isToneSharingAdmin } from "./api.js";
import { element, setUploadStatus } from "./dom.js";
import { buildSingleRow, clearCommunityBrowseCache, hasFreshStandardBrowsePage, loadStandardBrowsePage, renderFeedRows, resetBrowseCollections, updateActiveSharedFilter, updateBrowseFooter, updateCommunityPresetSearchUi } from "./feed.js";
import { renderInstalledPacks } from "./installedPacks.js";
import { clearPackDetail, viewPack } from "./packDetail.js";
import { setBrowseLoaders } from "./refresh.js";
import { browseState, toneSharingState } from "./state.js";
import type { ToneSharingItem, ToneSharingPack } from "./types.js";
import { tr, trHtml } from "../i18n.js";

export async function loadBrowse(options: { force?: boolean; keepPackDetail?: boolean } = {}): Promise<void> {
  const feed = element<HTMLElement>("tone-sharing-feed");
  if (!feed) {
    return;
  }
  if (options.force) {
    clearCommunityBrowseCache();
  }
  if (!options.keepPackDetail) {
    clearPackDetail();
  }
  const hasCached = !options.force && hasFreshStandardBrowsePage(1);
  if (!hasCached) {
    feed.innerHTML = `<div class="tone-sharing-status">${trHtml("common.loading2")}</div>`;
  }
  resetBrowseCollections();
  // Every reply is checked against this, and rendered with it, before it is shown: switching tab
  // starts another load, and a slow reply for the old tab used to land last and
  // replace the new tab's feed under the new tab's name. renderFeedRows' own default version is
  // read when it is called, after the await, so it could never catch that.
  const loadVersion = browseState.requestVersion;
  const isStale = (): boolean => browseState.requestVersion !== loadVersion;
  updateActiveSharedFilter();
  updateCommunityPresetSearchUi();
  updateBrowseFooter();

  try {
    if (browseState.activeSharedTarget) {
      if (browseState.activeSharedTarget.kind === "item") {
        const itemResult = await apiFetch<{ item: ToneSharingItem }>(`/items/${encodeURIComponent(browseState.activeSharedTarget.id)}`);
        if (isStale()) return;
        await renderFeedRows([buildSingleRow(tr("toneSharing.sharedPreset"), [itemResult.item], "item")], loadVersion);
        if (isStale()) return;
        setUploadStatus(tr("toneSharing.openedSharedPreset", { title: itemResult.item.title }));
        return;
      }

      const packId = browseState.activeSharedTarget.id;
      const packResult = await apiFetch<{ pack: ToneSharingPack }>(`/packs/${encodeURIComponent(packId)}`);
      if (isStale()) return;
      await renderFeedRows([buildSingleRow(tr("toneSharing.sharedPack"), [packResult.pack], "pack")], loadVersion);
      if (isStale()) return;
      await viewPack(packId);
      if (isStale()) return;
      setUploadStatus(tr("toneSharing.openedSharedPack", { title: packResult.pack.title }));
      return;
    }

    if (browseState.mode === "items") {
      await loadStandardBrowsePage(1, false, Boolean(options.force));
      return;
    }

    if (browseState.mode === "packs") {
      await loadStandardBrowsePage(1, false, Boolean(options.force));
      return;
    }

    if (browseState.mode === "installed") {
      await renderInstalledPacks();
      return;
    }

    if (browseState.mode === "review") {
      if (!isToneSharingAdmin()) {
        feed.innerHTML = `<div class="tone-sharing-status">${trHtml("toneSharing.adminAccessRequired")}</div>`;
        return;
      }
      const [items, packs] = await Promise.all([
        apiFetch<{ items: ToneSharingItem[] }>("/items/pending/list"),
        apiFetch<{ packs: ToneSharingPack[] }>("/packs/pending/list"),
      ]);
      if (isStale()) return;
      await renderFeedRows([
        buildSingleRow(tr("toneSharing.presetsAwaitingApproval"), items.items, "item"),
        buildSingleRow(tr("toneSharing.packsAwaitingApproval"), packs.packs, "pack"),
      ], loadVersion);
      return;
    }

    await loadMine();
  } catch (error) {
    if (isStale()) return;
    feed.innerHTML = `<div class="tone-sharing-status">${trHtml("common.loadFailed", { message: escapeHtml((error as Error).message) })}</div>`;
  }
}

export async function loadMine(options: { keepPackDetail?: boolean } = {}): Promise<void> {
  const feed = element<HTMLElement>("tone-sharing-feed");
  if (!feed) {
    return;
  }

  // Showing My Content is a load of its own: one still in flight for another tab must not land on
  // it. Fetching for something else (the list of my items) leaves the feed alone.
  const showing = browseState.mode === "mine";
  const loadVersion = showing ? ++browseState.requestVersion : browseState.requestVersion;
  const isStale = (): boolean => browseState.requestVersion !== loadVersion || browseState.mode !== "mine";

  if (showing && !options.keepPackDetail) {
    clearPackDetail();
  }

  if (!toneSharingState.user) {
    if (browseState.mode === "mine") {
      feed.innerHTML = `<div class="tone-sharing-status">${trHtml("toneSharing.signInToViewYour")}</div>`;
      updateBrowseFooter();
    }
    return;
  }

  try {
    const [itemsData, packsData] = await Promise.all([
      apiFetch<{ items: ToneSharingItem[] }>("/items/me/list"),
      apiFetch<{ packs: ToneSharingPack[] }>("/packs/me/list")
    ]);

    toneSharingState.myItems = itemsData.items;

    if (showing && !isStale()) {
      await renderFeedRows([
        buildSingleRow(tr("toneSharing.myPresetsOnToneSharing"), itemsData.items, "item"),
        buildSingleRow(tr("toneSharing.myPacksOnToneSharing"), packsData.packs, "pack")
      ], loadVersion);
    }
  } catch (error) {
    if (showing && !isStale()) {
      feed.innerHTML = `<div class="tone-sharing-status">${trHtml("common.loadFailed", { message: escapeHtml((error as Error).message) })}</div>`;
    }
  }
}

export async function refreshBrowseResultsAfterInstall(): Promise<void> {
  try {
    const packViewModal = element<HTMLElement>("tone-sharing-pack-view-modal");
    const openPackId = packViewModal && packViewModal.style.display === "flex"
      ? (packViewModal.dataset.packId ?? "").trim()
      : "";

    if (browseState.mode === "items" || browseState.mode === "packs") {
      await loadBrowse({ keepPackDetail: Boolean(openPackId) });
    } else if (browseState.mode === "installed") {
      await renderInstalledPacks();
    } else if (browseState.mode === "mine") {
      await loadMine({ keepPackDetail: Boolean(openPackId) });
    }

    if (openPackId && packViewModal && packViewModal.style.display === "flex") {
      await viewPack(openPackId);
    }
  } catch {
  }
}

setBrowseLoaders({ reload: loadBrowse, refreshAfterInstall: refreshBrowseResultsAfterInstall });
