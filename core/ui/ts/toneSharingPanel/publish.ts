/**
 * Publishing the active preset as a community item: the modal, the tag picker,
 * the consent gate, and the upload itself.
 */

import { showConfirm } from "../dialogs.js";
import { showNotification } from "../notifications.js";
import { getTagPickerValue, setTagPickerValue } from "../presetTags.js";
import { summarizeSignalChainIssues, validatePresetSignalChain } from "../signalPath/chainValidation.js";
import { uiState } from "../state.js";
import { apiFetch } from "./api.js";
import { loadBrowse, loadMine } from "./browse.js";
import { ensurePublishConsent } from "./consent.js";
import { element, setUploadStatus } from "./dom.js";
import { createToneSharingPresetItem, findPublishedItemForPreset, hasPublishableSignalChain, updateToneSharingPresetItem, type PublishedItemMatch } from "./itemUpload.js";
import { addItemToExistingPack, loadMyDraftPacksForSelect, openPackModal } from "./packEditor.js";
import { getPresetToneSharingOrigin } from "./presetLinks.js";
import { copyToneSharingShareLink } from "./shareLinks.js";
import { toneSharingState } from "./state.js";
import type { ToneSharingItem } from "./types.js";
import { tr } from "../i18n.js";

const PUBLISH_BUTTON_LABEL = tr("toneSharing.uploadPublish");
const UPDATE_BUTTON_LABEL = tr("toneSharing.updatePublishedPreset");

let publishItemInFlight = false;
/** The preset the form was opened for: the preset bar beside it can load another. */
let publishingPresetId: string | null = null;

export function setPublishItemBusy(busy: boolean, message?: string): void {
  publishItemInFlight = busy;
  const closeButton = element<HTMLButtonElement>("tone-sharing-publish-modal-close");
  const cancelButton = element<HTMLButtonElement>("tone-sharing-publish-modal-cancel");
  const submitButton = element<HTMLButtonElement>("tone-sharing-upload-item");
  const progress = element<HTMLElement>("tone-sharing-publish-progress");
  const titleInput = element<HTMLInputElement>("tone-sharing-item-title");
  const descriptionInput = element<HTMLTextAreaElement>("tone-sharing-item-description");
  const packSelect = element<HTMLSelectElement>("tone-sharing-pack-assign-select");
  const newPackButton = element<HTMLButtonElement>("tone-sharing-add-to-new-pack");
  document.querySelectorAll<HTMLButtonElement>("#tone-sharing-tags-picker .tone-sharing-tag-chip").forEach((button) => {
    button.disabled = busy;
  });
  [closeButton, cancelButton, submitButton, titleInput, descriptionInput, packSelect, newPackButton].forEach((control) => {
    if (control) {
      control.disabled = busy;
    }
  });
  if (progress) {
    progress.style.display = busy ? "flex" : "none";
    const label = progress.querySelector<HTMLElement>(".tone-sharing-progress-label");
    if (label) {
      label.textContent = message ?? tr("toneSharing.working");
    }
  }
}

export function openToneSharingPublishPresetModal(defaultTitle?: string, defaultDescription?: string): void {
  const modal = element<HTMLElement>("tone-sharing-publish-modal");
  if (!modal) {
    return;
  }

  const titleInput = element<HTMLInputElement>("tone-sharing-item-title");
  const descriptionInput = element<HTMLTextAreaElement>("tone-sharing-item-description");

  publishingPresetId = uiState.activePresetId ?? null;
  // Pre-fill from active preset if not overridden
  const activePreset = uiState.presetCache.get(uiState.activePresetId ?? "") ?? null;
  const resolvedTitle = defaultTitle ?? activePreset?.name ?? "";
  const resolvedDescription = defaultDescription ?? activePreset?.description ?? "";

  if (titleInput) {
    titleInput.value = resolvedTitle;
  }
  if (descriptionInput) {
    descriptionInput.value = resolvedDescription;
  }
  setToneSharingTagsPickerValue(activePreset?.tags ?? []);
  setPublishItemBusy(false, tr("toneSharing.publishingPreset"));

  setUploadStatus(activePreset ? tr("toneSharing.publishing", { activePreset: activePreset.name ?? activePreset.id }) : "");

  const publishButton = element<HTMLButtonElement>("tone-sharing-upload-item");
  const origin = getPresetToneSharingOrigin(activePreset);
  // Published from this preset before: publishing again updates that item.
  const alreadyPublished = activePreset ? findPublishedItemForPreset(activePreset, toneSharingState.myItems) : null;
  if (publishButton) {
    publishButton.disabled = false;
    publishButton.title = "";
    publishButton.textContent = alreadyPublished?.match === "preset" ? UPDATE_BUTTON_LABEL : PUBLISH_BUTTON_LABEL;
  }
  if (alreadyPublished?.match === "preset") {
    setUploadStatus(tr("toneSharing.alreadyOnToneSharingAs", { title: alreadyPublished.item.title }));
  }
  if (origin?.republishBlocked) {
    setUploadStatus(tr("toneSharing.thisPresetCameFromTone"));
    if (publishButton) {
      publishButton.disabled = true;
      publishButton.title = tr("toneSharing.useSaveAsToCreate");
    }
  } else if (activePreset) {
    const chainProblem = summarizeSignalChainIssues(validatePresetSignalChain(activePreset));
    if (chainProblem) {
      setUploadStatus(tr("toneSharing.cantPublishYet", { chainProblem }));
      if (publishButton) {
        publishButton.disabled = true;
        publishButton.title = tr("toneSharing.fixTheSignalChainBefore");
      }
    }
  }

  // Reset pack assign UI
  element<HTMLButtonElement>("tone-sharing-add-to-new-pack")?.classList.remove("active");
  const packSelect = element<HTMLSelectElement>("tone-sharing-pack-assign-select");
  if (packSelect) packSelect.value = "";
  void loadMyDraftPacksForSelect();

  modal.style.display = "flex";
}

export function closeToneSharingPublishPresetModal(force = false): void {
  if (publishItemInFlight && !force) {
    return;
  }
  const modal = element<HTMLElement>("tone-sharing-publish-modal");
  if (!modal) {
    return;
  }
  modal.style.display = "none";
  publishingPresetId = null;
}

export function getToneSharingTagsPickerValue(): string[] {
  return getTagPickerValue(element<HTMLElement>("tone-sharing-tags-picker"), "tone-sharing-tag-chip");
}

export function setToneSharingTagsPickerValue(tags: string[]): void {
  setTagPickerValue(element<HTMLElement>("tone-sharing-tags-picker"), tags, "tone-sharing-tag-chip");
}

export async function uploadAndPublishItem(): Promise<void> {
  if (publishItemInFlight) {
    return;
  }
  // Busy from the first click: the consent check and the list of the user's items each take a
  // round trip before the upload starts, and a second click in that time would upload twice.
  publishItemInFlight = true;
  const submitButton = element<HTMLButtonElement>("tone-sharing-upload-item");
  if (submitButton) {
    submitButton.disabled = true;
  }
  try {
    await publishActivePreset();
  } finally {
    if (publishItemInFlight) {
      setPublishItemBusy(false, tr("toneSharing.uploadingPresetForApproval2"));
    }
  }
}

async function publishActivePreset(): Promise<void> {
  let title = element<HTMLInputElement>("tone-sharing-item-title")?.value.trim() ?? "";
  let description = element<HTMLTextAreaElement>("tone-sharing-item-description")?.value.trim() ?? "";
  const selectedTags = getToneSharingTagsPickerValue();

  const presetId = publishingPresetId ?? uiState.activePresetId ?? "";
  const activePreset = uiState.presetCache.get(presetId) ?? null;
  if (!activePreset) {
    setUploadStatus(tr("toneSharing.noPresetSelected"));
    return;
  }

  if (!title) {
    title = activePreset.name ?? activePreset.id;
  }
  if (!description) {
    description = activePreset.description ?? "";
  }

  if (!toneSharingState.user) {
    setUploadStatus(tr("toneSharing.signInFirst"));
    return;
  }
  if (!title) {
    setUploadStatus(tr("toneSharing.titleIsRequired"));
    return;
  }

  const origin = getPresetToneSharingOrigin(activePreset);
  if (origin?.republishBlocked) {
    setUploadStatus(tr("toneSharing.thisPresetCameFromToneSharing"));
    return;
  }

  // The chain is checked before consent is asked for, so nobody agrees to publish a preset
  // that is then refused.
  if (!hasPublishableSignalChain(activePreset)) {
    setUploadStatus(tr("toneSharing.presetMustHaveASignal"));
    return;
  }

  const chainProblem = summarizeSignalChainIssues(validatePresetSignalChain(activePreset));
  if (chainProblem) {
    setUploadStatus(tr("toneSharing.cantPublishYet", { chainProblem }));
    return;
  }

  // What is uploaded is the preset as last saved (the cache), so edits not yet saved are left out.
  if (uiState.presetDirty && presetId === uiState.activePresetId) {
    const publishSaved = await showConfirm(
      tr("toneSharing.publishUploadsTheSavedVersion"),
      tr("common.unsavedChanges"),
      { ok: tr("toneSharing.publishSavedVersion") },
    );
    if (!publishSaved) {
      setUploadStatus(tr("toneSharing.notPublished"));
      return;
    }
  }

  try {
    await ensurePublishConsent();
  } catch (error) {
    setUploadStatus(tr("toneSharing.publishCancelled", { message: (error as Error).message }));
    return;
  }

  // Re-publishing a preset updates the item it already is. An older item with the same name but
  // no link to this preset is only a guess, so the user is asked.
  let existing: PublishedItemMatch | null;
  try {
    const mine = await apiFetch<{ items: ToneSharingItem[] }>("/items/me/list");
    toneSharingState.myItems = mine.items;
    existing = findPublishedItemForPreset(activePreset, mine.items);
  } catch {
    existing = findPublishedItemForPreset(activePreset, toneSharingState.myItems);
  }
  if (existing?.match === "title") {
    const update = await showConfirm(
      tr("toneSharing.youAlreadyHaveOnTone", { title: existing.item.title }),
      tr("toneSharing.updatePublishedPreset"),
      { ok: tr("common.update") },
    );
    if (!update) {
      setUploadStatus(tr("toneSharing.notPublished"));
      return;
    }
  }

  setUploadStatus(tr("toneSharing.buildingUploadingArchive"));
  setPublishItemBusy(true, existing ? tr("toneSharing.updatingPreset") : tr("toneSharing.uploadingPreset"));

  try {
    const meta = { title, description, tags: selectedTags };
    let updated: boolean;
    let item: ToneSharingItem;
    if (existing) {
      item = await updateToneSharingPresetItem(existing.item.id, activePreset, meta);
      updated = true;
    } else {
      const created = await createToneSharingPresetItem(activePreset, meta);
      item = created;
      updated = created.updatedExisting;
    }

    const published = await apiFetch<{ moderationStatus?: string }>(`/items/${item.id}/publish`, { method: "POST" });
    // Live at once, unless the creator is held for review (or an older server, which says nothing).
    const live = (published?.moderationStatus ?? "approved") === "approved";

    let shareCopied = false;
    try {
      const link = await copyToneSharingShareLink({ kind: "item", id: item.id });
      showNotification(tr("toneSharing.shareLinkCopied"), link);
      shareCopied = true;
    } catch {
      shareCopied = false;
    }

    const addToNewPack = element<HTMLButtonElement>("tone-sharing-add-to-new-pack")?.classList.contains("active") ?? false;
    const assignPackId = element<HTMLSelectElement>("tone-sharing-pack-assign-select")?.value ?? "";
    setPublishItemBusy(false, tr("toneSharing.uploadingPresetForApproval2"));
    closeToneSharingPublishPresetModal(true);

    const shareNote = live
      ? (shareCopied ? tr("toneSharing.shareLinkCopied2") : tr("toneSharing.openTheItemCardAnd"))
      : (shareCopied ? tr("toneSharing.shareLinkCopiedItOpens") : tr("toneSharing.openTheItemCardAndPress"));
    const outcome = updated
      ? (live ? tr("toneSharing.publishedPresetUpdated") : tr("toneSharing.presetUpdatedAndSubmittedFor"))
      : (live ? tr("toneSharing.presetPublished") : tr("toneSharing.presetSubmittedForReviewIt"));

    if (addToNewPack) {
      await Promise.all([loadBrowse({ force: true }), loadMine()]);
      await openPackModal(undefined, item.id);
      setUploadStatus(`${outcome}${shareNote}`);
      return;
    } else if (assignPackId) {
      try {
        await addItemToExistingPack(assignPackId, item.id);
        setUploadStatus(tr("toneSharing.addedToThePack", { outcome, shareNote }));
      } catch (error) {
        setUploadStatus(tr("toneSharing.thePackUpdateFailed", { outcome, message: (error as Error).message, shareNote }));
      }
    } else {
      setUploadStatus(`${outcome}${shareNote}`);
    }

    await Promise.all([loadBrowse({ force: true }), loadMine()]);
  } catch (error) {
    setUploadStatus(tr("toneSharing.publishFailed", { message: (error as Error).message }));
  } finally {
    setPublishItemBusy(false, tr("toneSharing.uploadingPresetForApproval2"));
  }
}
