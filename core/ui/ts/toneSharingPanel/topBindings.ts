/**
 * The header, the modals and the forms around the feed — everything bound once
 * at startup that is not a card action.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { showNotification } from "../notifications.js";
import { STANDARD_TAGS, initializeTagPicker } from "../presetTags.js";
import { markChosenTags, openTagFilterMenu } from "../tagFilterMenu.js";
import { closeSignInModal, openToneSharingSignInModal, previewSelectedProfileAvatar, saveProfile, sendCode, showSignInStep, signOut, verifyCode } from "./account.js";
import { setActionButtonBusy, syncFeatureToggleButton, syncPackPreviewButtons } from "./actionButtons.js";
import { confirmAndDelete, openAdminEditModal, refreshAfterAdminChange, setFeatured } from "./adminEdit.js";
import { downloadAsset } from "./assets.js";
import { element, setUploadStatus } from "./dom.js";
import { applyFeedLayout, loadStandardBrowsePage, scheduleCommunitySearch, updateBrowseFooter, updateCommunityPresetSearchUi } from "./feed.js";
import { clearPackDetail } from "./packDetail.js";
import { viewCommunityPreset } from "./itemDetail.js";
import { closePackModal, openPackModal, savePack } from "./packEditor.js";
import { clearPreviewPreset, previewPreset } from "./preview.js";
import { closeToneSharingPublishPresetModal, uploadAndPublishItem } from "./publish.js";
import { clearActiveSharedFilter, copyToneSharingShareLink } from "./shareLinks.js";
import { browseCollections, browseState, storageKeys } from "./state.js";
import { tr } from "../i18n.js";

/** Presets shows the search's results; an empty search is its default list, under the featured packs. */
function searchPresets(delay?: number): void {
  if (browseState.mode === "items" && browseState.activeSharedTarget === null) {
    scheduleCommunitySearch(delay);
  }
}

/** One tag at a time, as the service filters by one: another takes its place. */
function toggleTag(tag: string): void {
  browseState.tagFilter = browseState.tagFilter === tag ? "" : tag;
  updateCommunityPresetSearchUi();
  searchPresets(0);
}

export function bindTopControls(): void {
  // Account chip opens sign-in modal
  element<HTMLButtonElement>("tone-sharing-account-btn")?.addEventListener("click", () => {
    openToneSharingSignInModal();
  });

  element<HTMLButtonElement>("tone-sharing-preview-clear")?.addEventListener("click", () => {
    void clearPreviewPreset();
  });
  element<HTMLButtonElement>("tone-sharing-clear-filter")?.addEventListener("click", () => {
    void clearActiveSharedFilter();
  });
  const communitySearchInput = element<HTMLInputElement>("tone-sharing-community-search-input");
  const tagsButton = element<HTMLButtonElement>("tone-sharing-community-tags");
  tagsButton?.addEventListener("click", () => openTagFilterMenu(tagsButton, {
    tags: () => markChosenTags(STANDARD_TAGS.map((tag) => ({ tag, count: 0 })), browseState.tagFilter ? [browseState.tagFilter] : []),
    toggle: toggleTag,
  }));
  element("tone-sharing-community-tag-chip")?.addEventListener("click", (event) => {
    if ((event.target as HTMLElement | null)?.closest("[data-chip]")) toggleTag(browseState.tagFilter);
  });
  const communitySearchClearButton = element<HTMLButtonElement>("tone-sharing-community-search-clear");
  if (communitySearchInput) {
    communitySearchInput.addEventListener("input", () => {
      const nextValue = communitySearchInput.value;
      if (nextValue === browseState.searchQuery) {
        updateCommunityPresetSearchUi();
        return;
      }

      browseState.searchQuery = nextValue;
      updateCommunityPresetSearchUi();
      searchPresets();
    });
  }
  communitySearchClearButton?.addEventListener("click", () => {
    if (!browseState.searchQuery && !browseState.tagFilter && !(communitySearchInput?.value ?? "")) {
      updateCommunityPresetSearchUi();
      return;
    }

    browseState.searchQuery = "";
    browseState.tagFilter = "";
    if (communitySearchInput) {
      communitySearchInput.value = "";
      // Not on a touch screen, where focus brings the keyboard up over the results.
      if (window.matchMedia?.("(pointer: fine)").matches) {
        communitySearchInput.focus();
      }
    }
    updateCommunityPresetSearchUi();
    searchPresets(0);
  });
  document.querySelectorAll<HTMLButtonElement>("[data-tone-sharing-layout]").forEach((button) => {
    button.addEventListener("click", () => {
      updateAppSetting(storageKeys.feedLayout, button.dataset.toneSharingLayout === "list" ? "list" : "cards");
      applyFeedLayout();
    });
  });
  applyFeedLayout();
  element<HTMLButtonElement>("tone-sharing-load-more")?.addEventListener("click", () => {
    if (browseCollections.loadingMore || !browseCollections.hasMore || browseState.activeSharedTarget !== null || browseState.mode !== "items") {
      return;
    }

    browseCollections.loadingMore = true;
    updateBrowseFooter();
    const pendingPage = loadStandardBrowsePage(browseCollections.page + 1, true);
    const version = browseState.requestVersion;
    void pendingPage
      .catch((error) => {
        if (version !== browseState.requestVersion) return;
        setUploadStatus(tr("toneSharing.loadMoreFailed", { message: (error as Error).message }));
      })
      .finally(() => {
        if (version !== browseState.requestVersion) return;
        browseCollections.loadingMore = false;
        updateBrowseFooter();
      });
  });
  element<HTMLButtonElement>("tone-sharing-page-prev")?.addEventListener("click", () => {
    if (browseState.mode !== "packs" || browseCollections.loadingMore || browseState.activeSharedTarget !== null || browseCollections.page <= 1) {
      return;
    }

    browseCollections.loadingMore = true;
    updateBrowseFooter();
    const pendingPage = loadStandardBrowsePage(browseCollections.page - 1);
    const version = browseState.requestVersion;
    void pendingPage
      .catch((error) => {
        if (version !== browseState.requestVersion) return;
        setUploadStatus(tr("toneSharing.failedToLoadPreviousPage", { message: (error as Error).message }));
      })
      .finally(() => {
        if (version !== browseState.requestVersion) return;
        browseCollections.loadingMore = false;
        updateBrowseFooter();
      });
  });
  element<HTMLButtonElement>("tone-sharing-page-next")?.addEventListener("click", () => {
    if (browseState.mode !== "packs" || browseCollections.loadingMore || browseState.activeSharedTarget !== null || !browseCollections.hasMore) {
      return;
    }

    browseCollections.loadingMore = true;
    updateBrowseFooter();
    const pendingPage = loadStandardBrowsePage(browseCollections.page + 1);
    const version = browseState.requestVersion;
    void pendingPage
      .catch((error) => {
        if (version !== browseState.requestVersion) return;
        setUploadStatus(tr("toneSharing.failedToLoadNextPage", { message: (error as Error).message }));
      })
      .finally(() => {
        if (version !== browseState.requestVersion) return;
        browseCollections.loadingMore = false;
        updateBrowseFooter();
      });
  });
  element<HTMLButtonElement>("tone-sharing-signin-modal-close")?.addEventListener("click", () => {
    closeSignInModal();
  });
  element<HTMLElement>("tone-sharing-signin-modal")?.addEventListener("mousedown", (event) => {
    if (event.target === event.currentTarget) {
      closeSignInModal();
    }
  });

  element<HTMLButtonElement>("tone-sharing-send-code")?.addEventListener("click", () => {
    void sendCode();
  });
  element<HTMLButtonElement>("tone-sharing-other-email")?.addEventListener("click", () => showSignInStep(""));
  for (const [input, press] of [["tone-sharing-email", sendCode], ["tone-sharing-code", verifyCode]] as const) {
    element<HTMLInputElement>(input)?.addEventListener("keydown", (event) => {
      if (event.key === "Enter") void press();
    });
  }
  element<HTMLButtonElement>("tone-sharing-verify")?.addEventListener("click", () => {
    void verifyCode();
  });
  element<HTMLButtonElement>("tone-sharing-logout")?.addEventListener("click", () => {
    void signOut();
  });
  element<HTMLButtonElement>("tone-sharing-save-profile")?.addEventListener("click", () => {
    void saveProfile();
  });
  element<HTMLInputElement>("tone-sharing-avatar-image")?.addEventListener("change", () => {
    previewSelectedProfileAvatar();
  });

  // Create Pack / Edit Pack modal
  element<HTMLButtonElement>("tone-sharing-open-pack-modal")?.addEventListener("click", () => {
    void openPackModal();
  });
  element<HTMLButtonElement>("tone-sharing-pack-modal-close")?.addEventListener("click", () => {
    closePackModal();
  });
  element<HTMLButtonElement>("tone-sharing-pack-modal-cancel")?.addEventListener("click", () => {
    closePackModal();
  });
  element<HTMLButtonElement>("tone-sharing-save-pack-draft")?.addEventListener("click", () => {
    void savePack(false);
  });
  element<HTMLButtonElement>("tone-sharing-create-pack")?.addEventListener("click", () => {
    void savePack(true);
  });
  element<HTMLElement>("tone-sharing-pack-modal")?.addEventListener("mousedown", (event) => {
    if (event.target === event.currentTarget) {
      closePackModal();
    }
  });

  // Pack view modal (Netflix-style)
  element<HTMLButtonElement>("tone-sharing-pack-view-close")?.addEventListener("click", () => {
    clearPackDetail();
  });
  element<HTMLElement>("tone-sharing-pack-view-modal")?.addEventListener("mousedown", (event) => {
    if (event.target === event.currentTarget) {
      clearPackDetail();
    }
  });
  element<HTMLElement>("tone-sharing-pack-view-actions")?.addEventListener("click", async (event) => {
    const target = event.target as HTMLElement;
    const button = target.closest("[data-pack-action]") as HTMLButtonElement | null;
    if (!button) {
      return;
    }

    const modal = element<HTMLElement>("tone-sharing-pack-view-modal");
    const packId = modal?.dataset.packId ?? "";
    if (!packId) {
      return;
    }

    if (button.dataset.packAction === "share-pack") {
      try {
        const link = await copyToneSharingShareLink({ kind: "pack", id: packId });
        setUploadStatus(tr("toneSharing.packShareLinkCopiedTo"));
        showNotification(tr("toneSharing.packShareLinkCopied"), link);
      } catch (error) {
        setUploadStatus(tr("toneSharing.shareFailed", { message: (error as Error).message }));
      }
      return;
    }

    if (button.dataset.packAction === "feature") {
      const featured = button.dataset.featured !== "true";
      const restoreBusy = setActionButtonBusy(button, featured ? tr("toneSharing.featuring") : tr("toneSharing.unfeaturing"));
      try {
        await setFeatured({ kind: "pack", id: packId }, featured);
        restoreBusy();
        syncFeatureToggleButton(button, featured);
        setUploadStatus(featured ? tr("toneSharing.packFeaturedOnTheHome") : tr("toneSharing.packRemovedFromTheHome"));
      } catch (error) {
        restoreBusy();
        setUploadStatus(tr("toneSharing.featureChangeFailed", { message: (error as Error).message }));
      }
      return;
    }

    if (button.dataset.packAction === "admin-edit") {
      void openAdminEditModal({ kind: "pack", id: packId });
      return;
    }

    if (button.dataset.packAction === "admin-delete") {
      try {
        if (await confirmAndDelete({ kind: "pack", id: packId }, modal?.dataset.packTitle || packId)) {
          await refreshAfterAdminChange();
        }
      } catch (error) {
        setUploadStatus(tr("toneSharing.deleteFailed", { message: (error as Error).message }));
      }
      return;
    }

    const restoreBusy = setActionButtonBusy(button, tr("toneSharing.downloading"));
    try {
      await downloadAsset("pack", packId);
    } catch (error) {
      setUploadStatus(tr("common.downloadFailed2", { status: (error as Error).message }));
    } finally {
      restoreBusy();
    }
  });
  element<HTMLElement>("tone-sharing-pack-view-presets")?.addEventListener("click", async (event) => {
    const target = event.target as HTMLElement;
    const button = target.closest("[data-pack-action]") as HTMLButtonElement | null;
    if (!button) {
      return;
    }
    const action = button.dataset.packAction!;
    const itemId = button.dataset.itemId!;
    const itemTitle = button.dataset.itemTitle!;
    if (action === "view-item") {
      void viewCommunityPreset(itemId, { title: itemTitle });
    } else if (action === "preview") {
      const restoreBusy = setActionButtonBusy(button, tr("toneSharing.previewing"));
      try {
        const applied = await previewPreset(itemId, itemTitle);
        if (!applied) {
          restoreBusy();
          return;
        }
        const presetsEl = element<HTMLElement>("tone-sharing-pack-view-presets");
        if (presetsEl) {
          syncPackPreviewButtons(presetsEl, itemId);
        } else {
          restoreBusy();
        }
        setUploadStatus(tr("toneSharing.presetPreviewAppliedNotInstalled"));
      } catch (error) {
        setUploadStatus(tr("toneSharing.previewFailed", { message: (error as Error).message }));
        restoreBusy();
      }
    } else if (action === "download") {
      const restoreBusy = setActionButtonBusy(button, tr("toneSharing.downloading"));
      try {
        await downloadAsset("item", itemId);
      } catch (error) {
        setUploadStatus(tr("common.downloadFailed2", { status: (error as Error).message }));
      } finally {
        restoreBusy();
      }
    }
  });

  const toneSharingTagsPicker = element<HTMLElement>("tone-sharing-tags-picker");
  if (toneSharingTagsPicker) {
    initializeTagPicker(toneSharingTagsPicker, "tone-sharing-tag-chip");
  }

  // Publish preset modal (opened from preset chooser)
  element<HTMLButtonElement>("tone-sharing-publish-modal-close")?.addEventListener("click", () => {
    closeToneSharingPublishPresetModal();
  });
  element<HTMLButtonElement>("tone-sharing-publish-modal-cancel")?.addEventListener("click", () => {
    closeToneSharingPublishPresetModal();
  });
  element<HTMLButtonElement>("tone-sharing-upload-item")?.addEventListener("click", () => {
    void uploadAndPublishItem();
  });
  element<HTMLElement>("tone-sharing-publish-modal")?.addEventListener("mousedown", (event) => {
    if (event.target === event.currentTarget) {
      closeToneSharingPublishPresetModal();
    }
  });

  // Pack assign controls in publish modal
  element<HTMLButtonElement>("tone-sharing-add-to-new-pack")?.addEventListener("click", () => {
    const btn = element<HTMLButtonElement>("tone-sharing-add-to-new-pack");
    if (!btn) return;
    btn.classList.toggle("active");
    if (btn.classList.contains("active")) {
      const sel = element<HTMLSelectElement>("tone-sharing-pack-assign-select");
      if (sel) sel.value = "";
    }
  });
  element<HTMLSelectElement>("tone-sharing-pack-assign-select")?.addEventListener("change", () => {
    const sel = element<HTMLSelectElement>("tone-sharing-pack-assign-select");
    if (sel?.value) {
      element<HTMLButtonElement>("tone-sharing-add-to-new-pack")?.classList.remove("active");
    }
  });
}
