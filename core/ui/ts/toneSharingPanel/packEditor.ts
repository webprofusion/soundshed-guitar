/**
 * Authoring a pack: the modal, the draft list it can be added to, and the save
 * that either keeps it a draft or publishes it.
 *
 * The modal also starts a pack from a preset folder; ./folderPack.ts owns that
 * list and the uploads it needs.
 */

import type { Preset } from "../types.js";
import { showConfirm } from "../dialogs.js";
import { apiFetch, ToneSharingApiError } from "./api.js";
import { loadBrowse, loadMine } from "./browse.js";
import { ensurePublishConsent } from "./consent.js";
import { element, setText, setUploadStatus } from "./dom.js";
import { clearFolderPackSession, countFolderPackUploads, getFolderPackSession, renderFolderPackSelection, resolveFolderPackItemIds, startFolderPackSession } from "./folderPack.js";
import { buildPackImageVariants } from "./images.js";
import { uploadToneSharingAsset } from "./itemUpload.js";
import { toneSharingState } from "./state.js";
import type { ToneSharingItem, ToneSharingPack, ToneSharingPackDetails } from "./types.js";
import { escapeHtml } from "../utils.js";
import { tr, trHtml } from "../i18n.js";

let publishPackInFlight = false;
let packModalOpenSeq = 0;
let packLoadFailed = false;

let editingPackId: string | null = null;

export function setPublishPackBusy(busy: boolean, message?: string): void {
  publishPackInFlight = busy;
  const closeButton = element<HTMLButtonElement>("tone-sharing-pack-modal-close");
  const cancelButton = element<HTMLButtonElement>("tone-sharing-pack-modal-cancel");
  const saveDraftButton = element<HTMLButtonElement>("tone-sharing-save-pack-draft");
  const publishButton = element<HTMLButtonElement>("tone-sharing-create-pack");
  const titleInput = element<HTMLInputElement>("tone-sharing-pack-title");
  const descriptionInput = element<HTMLTextAreaElement>("tone-sharing-pack-description");
  const imageInput = element<HTMLInputElement>("tone-sharing-pack-image");
  const progress = element<HTMLElement>("tone-sharing-pack-progress");
  [closeButton, cancelButton, saveDraftButton, publishButton, titleInput, descriptionInput, imageInput].forEach((control) => {
    if (control) {
      control.disabled = busy;
    }
  });
  document.querySelectorAll<HTMLInputElement>("#tone-sharing-pack-items input[type='checkbox']").forEach((checkbox) => {
    checkbox.disabled = busy || checkbox.dataset.packBlocked === "true";
  });
  if (progress) {
    progress.style.display = busy ? "flex" : "none";
    const label = progress.querySelector<HTMLElement>(".tone-sharing-progress-label");
    if (label) {
      label.textContent = message ?? tr("toneSharing.working");
    }
  }
}

/** Empties the form and sets the item list's heading for the kind of pack being made. */
function resetPackModal(itemsLabel: string, itemsHint: string): void {
  setPublishPackBusy(false, tr("toneSharing.publishingPack"));
  const titleEl = element<HTMLInputElement>("tone-sharing-pack-title");
  const descEl = element<HTMLTextAreaElement>("tone-sharing-pack-description");
  const imageEl = element<HTMLInputElement>("tone-sharing-pack-image");
  if (titleEl) titleEl.value = "";
  if (descEl) descEl.value = "";
  if (imageEl) imageEl.value = "";
  setText("tone-sharing-pack-status", "");
  setText("tone-sharing-pack-items-label", itemsLabel);
  setText("tone-sharing-pack-items-hint", itemsHint);
}

export async function openPackModal(packId?: string, preCheckItemId?: string): Promise<void> {
  const seq = ++packModalOpenSeq;
  editingPackId = packId ?? null;
  packLoadFailed = false;
  clearFolderPackSession();
  const modal = element<HTMLElement>("tone-sharing-pack-modal");
  if (!modal) {
    return;
  }
  resetPackModal(tr("toneSharing.myPublishedPresets"), tr("toneSharing.checkPresetsToIncludeIn"));

  const titleEl = element<HTMLInputElement>("tone-sharing-pack-title");
  const descEl = element<HTMLTextAreaElement>("tone-sharing-pack-description");
  const titleHeader = element<HTMLElement>("tone-sharing-pack-modal-title");
  const saveDraftButton = element<HTMLButtonElement>("tone-sharing-save-pack-draft");
  const publishButton = element<HTMLButtonElement>("tone-sharing-create-pack");

  let checkedItemIds = new Set<string>(preCheckItemId ? [preCheckItemId] : []);

  if (packId) {
    if (titleHeader) titleHeader.textContent = tr("common.editPack");
    setText("tone-sharing-pack-status", tr("common.loading2"));
    modal.style.display = "flex";
    if (saveDraftButton) saveDraftButton.disabled = true;
    if (publishButton) publishButton.disabled = true;
    try {
      const details = await apiFetch<ToneSharingPackDetails>(`/packs/${packId}`);
      if (seq !== packModalOpenSeq) {
        return;
      }
      if (titleEl) titleEl.value = details.pack.title;
      if (descEl) descEl.value = details.pack.description ?? "";
      checkedItemIds = new Set(details.items.map((item) => item.itemId));
      if (preCheckItemId) {
        checkedItemIds.add(preCheckItemId);
      }
    } catch (error) {
      if (seq !== packModalOpenSeq) {
        return;
      }
      packLoadFailed = true;
      setText("tone-sharing-pack-status", tr("common.loadFailed", { message: (error as Error).message }));
      return;
    }
    if (saveDraftButton) saveDraftButton.disabled = false;
    if (publishButton) publishButton.disabled = false;
  } else {
    if (titleHeader) titleHeader.textContent = tr("common.createPack");
  }

  renderPackItemSelection(toneSharingState.myItems, checkedItemIds);
  setText("tone-sharing-pack-status", "");
  modal.style.display = "flex";
}

/**
 * Opens the modal on a new pack made from a preset folder: titled after the
 * folder, listing its presets, all checked. `loadPreset` returns a preset in
 * full — graph and Tone Sharing origin — where the chooser's list has a summary.
 */
export async function openFolderPackModal(
  folderName: string,
  presets: Preset[],
  loadPreset: (presetId: string) => Promise<Preset>,
): Promise<void> {
  const seq = ++packModalOpenSeq;
  editingPackId = null;
  packLoadFailed = false;
  clearFolderPackSession();
  const modal = element<HTMLElement>("tone-sharing-pack-modal");
  if (!modal) {
    return;
  }
  resetPackModal(tr("toneSharing.presetsIn", { folderName }), tr("toneSharing.presetsNotYetOnTone"));
  const titleEl = element<HTMLInputElement>("tone-sharing-pack-title");
  if (titleEl) titleEl.value = folderName;
  setText("tone-sharing-pack-modal-title", tr("toneSharing.createPackFromFolder"));
  const itemsHost = element<HTMLElement>("tone-sharing-pack-items");
  if (itemsHost) itemsHost.innerHTML = "";
  setText("tone-sharing-pack-status", tr("toneSharing.loadingYourPresetsOnTone"));
  modal.style.display = "flex";

  try {
    await startFolderPackSession(folderName, presets, loadPreset);
    if (seq !== packModalOpenSeq) {
      return;
    }
    renderFolderPackSelection();
    setText("tone-sharing-pack-status", "");
  } catch (error) {
    if (seq !== packModalOpenSeq) {
      return;
    }
    packLoadFailed = true;
    setText("tone-sharing-pack-status", tr("common.loadFailed", { message: (error as Error).message }));
  }
}

export function closePackModal(force = false): void {
  if (publishPackInFlight && !force) {
    return;
  }
  ++packModalOpenSeq;
  packLoadFailed = false;
  const modal = element<HTMLElement>("tone-sharing-pack-modal");
  if (modal) {
    modal.style.display = "none";
  }
  editingPackId = null;
  clearFolderPackSession();
}

export async function loadMyDraftPacksForSelect(): Promise<void> {
  const select = element<HTMLSelectElement>("tone-sharing-pack-assign-select");
  if (!select || !toneSharingState.user) {
    return;
  }
  try {
    const data = await apiFetch<{ packs: ToneSharingPack[] }>("/packs/me/list");
    const drafts = data.packs.filter((p) => p.moderationStatus === "draft");
    select.innerHTML =
      `<option value="">${trHtml("toneSharing.orAddToExistingDraft")}</option>` +
      drafts.map((p) => `<option value="${escapeHtml(p.id)}">${escapeHtml(p.title)}</option>`).join("");
  } catch {
  }
}

/** The user's pack with this title (case and surrounding space ignored), as the server matches it. */
export async function findMyPackByTitle(title: string): Promise<ToneSharingPack | null> {
  const wanted = title.trim().toLowerCase();
  const data = await apiFetch<{ packs: ToneSharingPack[] }>("/packs/me/list");
  return data.packs.find((pack) => pack.title.trim().toLowerCase() === wanted) ?? null;
}

export async function addItemToExistingPack(packId: string, itemId: string): Promise<void> {
  const details = await apiFetch<ToneSharingPackDetails>(`/packs/${packId}`);
  const existingIds = details.items.map((item) => item.itemId);
  if (!existingIds.includes(itemId)) {
    existingIds.push(itemId);
  }
  await apiFetch(`/packs/${packId}/items`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ itemIds: existingIds })
  });
}

export async function savePack(publish: boolean): Promise<void> {
  if (publishPackInFlight || packLoadFailed) {
    return;
  }
  if (!toneSharingState.user) {
    setText("tone-sharing-pack-status", tr("toneSharing.signInFirst"));
    return;
  }

  const title = element<HTMLInputElement>("tone-sharing-pack-title")?.value.trim() ?? "";
  const description = element<HTMLTextAreaElement>("tone-sharing-pack-description")?.value.trim() ?? "";
  const imageFile = element<HTMLInputElement>("tone-sharing-pack-image")?.files?.[0] ?? null;

  if (!title) {
    setText("tone-sharing-pack-status", tr("toneSharing.packTitleIsRequired"));
    return;
  }

  const folderPack = getFolderPackSession() !== null;
  const uploadCount = folderPack ? countFolderPackUploads() : 0;
  const checkedItemIds = Array.from(document.querySelectorAll<HTMLInputElement>("#tone-sharing-pack-items input[data-pack-item-id]:checked"))
    .map((input) => input.dataset.packItemId ?? "")
    .filter(Boolean);
  const checkedPresetCount = document.querySelectorAll("#tone-sharing-pack-items input[data-pack-preset-id]:checked").length;

  if ((folderPack ? checkedPresetCount : checkedItemIds.length) === 0) {
    setText("tone-sharing-pack-status", tr("toneSharing.selectAtLeastOnePreset"));
    return;
  }

  setPublishPackBusy(true, publish ? (editingPackId ? tr("toneSharing.submittingPackForApproval") : tr("toneSharing.publishingPack")) : tr("toneSharing.savingPack"));

  try {
    // A creator has one pack per title: making the same pack again updates the one already there.
    if (!editingPackId) {
      let sameTitle: ToneSharingPack | null = null;
      try {
        sameTitle = await findMyPackByTitle(title);
      } catch (error) {
        setText("tone-sharing-pack-status", tr("toneSharing.couldNotCheckYourPacks", { message: (error as Error).message }));
        return;
      }
      if (sameTitle) {
        const update = await showConfirm(
          tr("toneSharing.youAlreadyHaveAPack", { title: sameTitle.title }),
          tr("toneSharing.updatePack"),
          { ok: tr("common.update") },
        );
        if (!update) {
          setText("tone-sharing-pack-status", tr("toneSharing.notSaved"));
          return;
        }
        editingPackId = sameTitle.id;
      }
    }
    const updatingPack = editingPackId !== null;

    if (uploadCount > 0) {
      try {
        await ensurePublishConsent();
      } catch (error) {
        setText("tone-sharing-pack-status", tr("toneSharing.cancelled", { publish: publish ? tr("common.publish") : tr("common.save"), message: (error as Error).message }));
        return;
      }
    }

    setText("tone-sharing-pack-status", editingPackId ? tr("common.saving") : tr("toneSharing.creatingPack"));

    const itemIds = folderPack
      ? await resolveFolderPackItemIds((message) => setText("tone-sharing-pack-status", message))
      : checkedItemIds;

    let thumbnailAssetId: string | undefined;
    if (imageFile) {
      const variants = await buildPackImageVariants(imageFile);
      thumbnailAssetId = await uploadToneSharingAsset("thumbnail", variants.small.blob);
    }

    let packId: string;
    if (editingPackId) {
      await apiFetch(`/packs/${editingPackId}`, {
        method: "PATCH",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ title, description, ...(thumbnailAssetId ? { thumbnailAssetId } : {}) })
      });
      packId = editingPackId;
    } else {
      let pack: { pack: ToneSharingPack };
      try {
        pack = await apiFetch<{ pack: ToneSharingPack }>("/packs", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ title, description, thumbnailAssetId })
        });
      } catch (error) {
        // Made since the check above (another device): save again and it is updated.
        if (error instanceof ToneSharingApiError && error.code === "PACK_EXISTS" && typeof error.details.packId === "string") {
          editingPackId = error.details.packId;
          throw new Error(tr("toneSharing.pressAgainToUpdateIt", { message: error.message, publish: publish ? tr("common.publish") : tr("common.save") }));
        }
        throw error;
      }
      packId = pack.pack.id;
      editingPackId = packId;
    }

    await apiFetch(`/packs/${packId}/items`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ itemIds })
    });

    if (publish) {
      // A draft item in the pack would never reach the moderators, so it goes with the pack.
      const draftIds = new Set(toneSharingState.myItems.filter((item) => item.moderationStatus === "draft").map((item) => item.id));
      for (const itemId of itemIds.filter((id) => draftIds.has(id))) {
        await apiFetch(`/items/${itemId}/publish`, { method: "POST" });
      }
      const published = await apiFetch<{ moderationStatus?: string }>(`/packs/${packId}/publish`, { method: "POST" });
      const live = (published?.moderationStatus ?? "approved") === "approved";
      const outcome = updatingPack
        ? (live ? tr("toneSharing.publishedPackUpdated") : tr("toneSharing.packUpdatedAndSubmittedFor"))
        : (live ? tr("toneSharing.packPublished") : tr("toneSharing.packSubmittedForReviewIt"));
      setText("tone-sharing-pack-status", outcome);
      setUploadStatus(outcome);
      setPublishPackBusy(false, tr("toneSharing.publishingPack"));
      closePackModal(true);
    } else {
      setText("tone-sharing-pack-status", tr("toneSharing.draftSaved"));
    }

    await Promise.all([loadBrowse({ force: true }), loadMine()]);
  } catch (error) {
    setText("tone-sharing-pack-status", tr("common.failed", { action: publish ? tr("common.publish") : tr("common.save"), message: (error as Error).message }));
  } finally {
    setPublishPackBusy(false, tr("toneSharing.publishingPack"));
  }
}

export function renderPackItemSelection(items: ToneSharingItem[], checked = new Set<string>()): void {
  const host = element<HTMLElement>("tone-sharing-pack-items");
  if (!host) {
    return;
  }

  if (!items.length) {
    host.innerHTML = `<div class="tone-sharing-select-item">${trHtml("toneSharing.noPublishedPresetsYetPublish")}</div>`;
    return;
  }

  host.innerHTML = items
    .map(
      (item) => `
        <label class="tone-sharing-select-item">
          <input type="checkbox" data-pack-item-id="${escapeHtml(item.id)}" ${checked.has(item.id) ? "checked" : ""} />
          <span>${escapeHtml(item.title)}</span>
        </label>
      `
    )
    .join("");
}
