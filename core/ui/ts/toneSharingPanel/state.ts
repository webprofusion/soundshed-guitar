/**
 * The panel's shared mutable state, and the storage keys behind it.
 *
 * These were plain module locals when the panel was one file. Splitting it means
 * they need one owner, and they are grouped into objects rather than exposed as
 * `export let`: an ES module's live bindings are readable by importers but only
 * the declaring module may assign them, so a bare `export let` would compile and
 * then fail at the first write from another file.
 */

import { API_BASE_URL } from "../apiConfig.js";
import type { BrowseCollectionState, BrowseMode, InstalledPackMetadata, ToneSharingItem, ToneSharingShareTarget, ToneSharingUser } from "./types.js";
import { AppSetting } from "../generated/appConfig.js";

export const storageKeys = {
  sessionId: AppSetting.toneSharingSessionId,
  /** "cards" or "list": how the Tones feed lays out its results. */
  feedLayout: AppSetting.toneSharingFeedLayout,
  installedPacks: AppSetting.toneSharingInstalledPacks,
  publishConsent: AppSetting.toneSharingPublishConsent
};

/** What a previewed community preset's id starts with, while it plays from its download. */
export const PREVIEW_PRESET_PREFIX = "preview-";

export const TONE_SHARING_PUBLISH_CONSENT_VERSION = 1;

export const SHOW_TONE_SHARING_STATS = false;

export const toneSharingState = {
  apiBase: API_BASE_URL, //"http://127.0.0.1:8787/v1", 
  sessionId: "",
  user: null as ToneSharingUser | null,
  myItems: [] as ToneSharingItem[],
  installedPacks: [] as InstalledPackMetadata[]
};

export const browseCollections: BrowseCollectionState = {
  page: 1,
  pageSize: 36,
  hasMore: false,
  loadingMore: false,
  items: [],
  packs: [],
  featuredRows: [],
};

/** Which browse tab the panel is showing, and the query behind it. */
export const browseState = {
  mode: "items" as BrowseMode,
  activeSharedTarget: null as ToneSharingShareTarget | null,
  searchQuery: "",
  tagFilter: "",
  /**
   * Bumped on every new browse request, so a slow page response that lands
   * after the user has moved on can recognise itself as stale and drop out.
   */
  requestVersion: 0
};

/** The community preset currently auditioned over the user's own tone. */
export const previewState = {
  itemId: null as string | null,
  /** The title of the item in `itemId`, so the indicator can be put back after a later preview fails. */
  title: null as string | null,
  priorPresetId: null as string | null
};
