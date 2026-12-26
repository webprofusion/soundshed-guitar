/**
 * Sign-in and the signed-in user's profile.
 *
 * Auth and profile sit together because they are the same round trip from the
 * panel's point of view: every one of these calls ends by re-reading the user
 * object and pushing it back into the header and the profile form.
 */

import { recheckToneBuilderForAccount } from "../toneBuilder/availability.js";
import { apiFetch, buildApiUrl, isToneSharingAdmin, toneSharingFetch, updateToneSharingSession } from "./api.js";
import { loadBrowse, loadMine } from "./browse.js";
import { element, setText } from "./dom.js";
import { resizeImageToMaxWidth } from "./images.js";
import { closePackModal } from "./packEditor.js";
import { closeToneSharingPublishPresetModal } from "./publish.js";
import { browseState, toneSharingState } from "./state.js";
import type { ToneSharingUser } from "./types.js";
import { tr } from "../i18n.js";

let profileAvatarPreviewObjectUrl: string | null = null;

/** The address a code was sent to; "" while the dialog still asks for one. */
let codeSentTo = "";

/** What the player was doing when they were asked to sign in; it carries on once they have. */
let onSignedIn: (() => void) | null = null;

export function clearProfileAvatarPreviewObjectUrl(): void {
  if (!profileAvatarPreviewObjectUrl) {
    return;
  }
  URL.revokeObjectURL(profileAvatarPreviewObjectUrl);
  profileAvatarPreviewObjectUrl = null;
}

export function setProfileAvatarPreview(source: string | null): void {
  const wrap = element<HTMLElement>("tone-sharing-avatar-preview-wrap");
  const image = element<HTMLImageElement>("tone-sharing-avatar-preview");
  if (!wrap || !image) {
    return;
  }

  const resolved = source?.trim() ?? "";
  if (!resolved) {
    image.src = "data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAA=";
    image.setAttribute("aria-hidden", "true");
    wrap.hidden = true;
    return;
  }

  image.src = resolved;
  image.removeAttribute("aria-hidden");
  wrap.hidden = false;
}

export function setProfileFieldsFromUser(user: ToneSharingUser | null): void {
  const displayNameInput = element<HTMLInputElement>("tone-sharing-display-name");
  const bioInput = element<HTMLTextAreaElement>("tone-sharing-bio");
  const avatarInput = element<HTMLInputElement>("tone-sharing-avatar-image");

  if (displayNameInput) {
    displayNameInput.value = user?.displayName ?? "";
  }
  if (bioInput) {
    bioInput.value = user?.bio ?? "";
  }
  if (avatarInput) {
    avatarInput.value = "";
  }

  clearProfileAvatarPreviewObjectUrl();
  setProfileAvatarPreview(user?.avatarUrl ? buildApiUrl(user.avatarUrl) : null);
  setText("tone-sharing-profile-status", "");
}

export function previewSelectedProfileAvatar(): void {
  const avatarInput = element<HTMLInputElement>("tone-sharing-avatar-image");
  const selectedFile = avatarInput?.files?.[0] ?? null;

  clearProfileAvatarPreviewObjectUrl();
  if (!selectedFile) {
    setProfileAvatarPreview(toneSharingState.user?.avatarUrl ? buildApiUrl(toneSharingState.user.avatarUrl) : null);
    return;
  }

  profileAvatarPreviewObjectUrl = URL.createObjectURL(selectedFile);
  setProfileAvatarPreview(profileAvatarPreviewObjectUrl);
  setText("tone-sharing-profile-status", "");
}

export function openToneSharingSignInModal(asked: { reason?: string; onSignedIn?: () => void } = {}): void {
  const modal = element<HTMLElement>("tone-sharing-signin-modal");
  if (modal) {
    onSignedIn = asked.onSignedIn ?? null;
    setText("tone-sharing-signin-reason", asked.reason ?? tr("toneSharing.signInWithYourEmail"));
    setProfileFieldsFromUser(toneSharingState.user);
    modal.style.display = "flex";
    showSignInStep("");
  }
}

/** Shows the email step, or the code step for the address a code went to, ready to type in. */
export function showSignInStep(sentTo: string): void {
  codeSentTo = sentTo;
  const code = element<HTMLInputElement>("tone-sharing-code");
  if (code) code.value = "";
  setText("tone-sharing-code-hint", tr("toneSharing.weSentACodeTo", { email: sentTo }));
  setText("tone-sharing-auth-status", toneSharingState.user ? tr("common.signedInAs", { email: toneSharingState.user.email }) : "");
  updateAuthButtonVisibility();
  if (!toneSharingState.user) (sentTo ? code : element<HTMLInputElement>("tone-sharing-email"))?.focus();
}

export function closeSignInModal(): void {
  const modal = element<HTMLElement>("tone-sharing-signin-modal");
  if (modal) {
    modal.style.display = "none";
  }
  onSignedIn = null;
}

export function updateAuthButtonVisibility(): void {
  const sendCodeButton = element<HTMLButtonElement>("tone-sharing-send-code");
  const signInButton = element<HTMLButtonElement>("tone-sharing-verify");
  const signOutButton = element<HTMLButtonElement>("tone-sharing-logout");
  const saveProfileButton = element<HTMLButtonElement>("tone-sharing-save-profile");
  const accountChip = element<HTMLButtonElement>("tone-sharing-account-btn");
  const createPackButton = element<HTMLButtonElement>("tone-sharing-open-pack-modal");
  const profileFields = element<HTMLElement>("tone-sharing-profile-fields");
  const signedIn = !!toneSharingState.user;
  const step = signedIn ? "account" : codeSentTo ? "code" : "email";

  setText("tone-sharing-signin-modal-title", signedIn ? tr("common.account") : tr("common.signIn"));
  element<HTMLElement>("tone-sharing-email-step")?.toggleAttribute("hidden", step !== "email");
  element<HTMLElement>("tone-sharing-code-step")?.toggleAttribute("hidden", step !== "code");
  const otherEmailButton = element<HTMLButtonElement>("tone-sharing-other-email");
  if (otherEmailButton) {
    otherEmailButton.style.display = step === "code" ? "" : "none";
  }

  if (sendCodeButton) {
    sendCodeButton.style.display = step === "email" ? "" : "none";
  }

  if (signInButton) {
    signInButton.style.display = step === "code" ? "" : "none";
  }
  if (signOutButton) {
    signOutButton.style.display = signedIn ? "" : "none";
  }
  if (saveProfileButton) {
    saveProfileButton.style.display = signedIn ? "" : "none";
  }
  if (profileFields) {
    profileFields.style.display = signedIn ? "" : "none";
  }
  if (accountChip) {
    const chipLabel = signedIn ? (toneSharingState.user?.displayName?.trim() || toneSharingState.user?.email || tr("common.account")) : tr("common.signIn");
    accountChip.textContent = chipLabel;
    accountChip.classList.toggle("signed-in", signedIn);
  }
  if (createPackButton) {
    createPackButton.disabled = !signedIn;
    createPackButton.title = signedIn ? tr("toneSharing.createANewPack") : tr("toneSharing.signInToCreatePacks");
  }
  const reviewButton = element<HTMLButtonElement>("tone-sharing-browse-review");
  if (reviewButton) {
    reviewButton.style.display = isToneSharingAdmin() ? "" : "none";
  }
  if (!isToneSharingAdmin() && browseState.mode === "review") {
    browseState.mode = "items";
  }
  if (!signedIn) {
    setText("tone-sharing-profile-status", "");
    closeToneSharingPublishPresetModal();
    closePackModal();
  }
}

let authEpoch = 0;
let authActionBusy = false;

export async function loadAuthSession(): Promise<void> {
  const epoch = authEpoch;
  try {
    const data = await apiFetch<{ user: ToneSharingUser | null }>("/auth/me");
    if (epoch !== authEpoch) {
      return;
    }
    toneSharingState.user = data.user;
    if (!data.user) {
      toneSharingState.myItems = [];
    }
    setProfileFieldsFromUser(data.user);
    if (data.user) codeSentTo = "";
    updateAuthButtonVisibility();
    if (data.user) {
      setText("tone-sharing-auth-status", tr("common.signedInAs", { email: data.user.email }));
      await loadMine();
    } else {
      setText("tone-sharing-auth-status", "");
    }
  } catch (error) {
    if (epoch !== authEpoch) {
      return;
    }
    setProfileFieldsFromUser(null);
    setText("tone-sharing-auth-status", tr("toneSharing.authCheckFailed", { message: (error as Error).message }));
  }
}

export async function sendCode(): Promise<void> {
  if (authActionBusy) {
    return;
  }
  const email = element<HTMLInputElement>("tone-sharing-email")?.value.trim() ?? "";
  if (!email) {
    setText("tone-sharing-auth-status", tr("toneSharing.enterAnEmailAddress"));
    return;
  }

  authActionBusy = true;
  setText("tone-sharing-auth-status", tr("common.sendingCode"));
  try {
    await apiFetch("/auth/start", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email })
    });
    showSignInStep(email);
  } catch (error) {
    setText("tone-sharing-auth-status", tr("toneSharing.sendCodeFailed", { message: (error as Error).message }));
  } finally {
    authActionBusy = false;
  }
}

export async function verifyCode(): Promise<void> {
  if (authActionBusy) {
    return;
  }
  const email = codeSentTo;
  const code = element<HTMLInputElement>("tone-sharing-code")?.value.trim() ?? "";
  if (!email || !code) {
    setText("tone-sharing-auth-status", tr("toneSharing.enterEmailAndCode"));
    return;
  }

  authActionBusy = true;
  const epoch = ++authEpoch;
  setText("tone-sharing-auth-status", tr("common.signingIn"));
  try {
    const data = await apiFetch<{ sessionId?: string; user: ToneSharingUser }>("/auth/verify", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ email, code })
    });
    if (epoch !== authEpoch) {
      return;
    }

    toneSharingState.user = data.user;
    setProfileFieldsFromUser(data.user);
    updateToneSharingSession(data.sessionId);
    recheckToneBuilderForAccount();
    codeSentTo = "";
    updateAuthButtonVisibility();
    setText("tone-sharing-auth-status", tr("common.signedInAs", { email: data.user.email }));
    const carryOn = onSignedIn;
    closeSignInModal();
    carryOn?.();
    await Promise.all([loadBrowse({ force: true }), loadMine()]);
  } catch (error) {
    setText("tone-sharing-auth-status", tr("toneSharing.signInFailed", { message: (error as Error).message }));
  } finally {
    authActionBusy = false;
  }
}

export async function signOut(): Promise<void> {
  if (authActionBusy) {
    return;
  }
  authActionBusy = true;
  ++authEpoch;
  try {
    try {
      await apiFetch("/auth/logout", { method: "POST" });
    } catch {
    }

    updateToneSharingSession("");
    recheckToneBuilderForAccount();
    toneSharingState.user = null;
    toneSharingState.myItems = [];
    setProfileFieldsFromUser(null);
    codeSentTo = "";
    updateAuthButtonVisibility();
    setText("tone-sharing-auth-status", "");
    closeSignInModal();
    await loadBrowse({ force: true });
  } finally {
    authActionBusy = false;
  }
}

export async function uploadProfileAvatar(file: File): Promise<string> {
  const resized = await resizeImageToMaxWidth(file, 512);
  const avatarBlob = resized.blob;

  const init = await apiFetch<{ uploadId: string }>("/uploads/init", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      kind: "thumbnail",
      mimeType: avatarBlob.type || "application/octet-stream",
      byteSize: avatarBlob.size,
    })
  });

  const uploadResponse = await toneSharingFetch(`/uploads/${init.uploadId}`, {
    method: "PUT",
    headers: {
      "content-type": avatarBlob.type || "application/octet-stream",
    },
    body: avatarBlob,
  });

  const uploadPayload = await uploadResponse.json().catch(() => null);
  if (!uploadResponse.ok || uploadPayload?.ok === false) {
    throw new Error(uploadPayload?.error?.message || tr("toneSharing.avatarUploadFailed", { status: uploadResponse.status }));
  }

  const complete = await apiFetch<{ assetId: string }>("/uploads/complete", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ uploadId: init.uploadId }),
  });

  return complete.assetId;
}

export async function saveProfile(): Promise<void> {
  if (!toneSharingState.user) {
    setText("tone-sharing-auth-status", tr("toneSharing.signInToEditYour"));
    return;
  }

  const saveButton = element<HTMLButtonElement>("tone-sharing-save-profile");
  const displayNameInput = element<HTMLInputElement>("tone-sharing-display-name");
  const bioInput = element<HTMLTextAreaElement>("tone-sharing-bio");
  const avatarInput = element<HTMLInputElement>("tone-sharing-avatar-image");

  const displayName = displayNameInput?.value.trim() ?? "";
  const bio = bioInput?.value.trim() ?? "";
  const avatarFile = avatarInput?.files?.[0] ?? null;

  if (saveButton) {
    saveButton.disabled = true;
  }
  setText("tone-sharing-profile-status", tr("common.savingProfile"));

  try {
    let avatarAssetId: string | null | undefined = undefined;
    if (avatarFile) {
      setText("tone-sharing-profile-status", tr("toneSharing.uploadingAvatar"));
      avatarAssetId = await uploadProfileAvatar(avatarFile);
    }

    const payload: {
      displayName?: string;
      bio?: string;
      avatarAssetId?: string | null;
    } = {
      displayName,
      bio,
    };
    if (avatarAssetId !== undefined) {
      payload.avatarAssetId = avatarAssetId;
    }

    const result = await apiFetch<{ user: ToneSharingUser | null }>("/auth/profile", {
      method: "PATCH",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload),
    });

    if (!result.user) {
      throw new Error(tr("toneSharing.profileResponseMissingUser"));
    }

    toneSharingState.user = result.user;
    setProfileFieldsFromUser(result.user);
    updateAuthButtonVisibility();
    setText("tone-sharing-auth-status", tr("common.signedInAs", { email: result.user.email }));
    setText("tone-sharing-profile-status", tr("common.profileSaved"));
    await Promise.all([loadBrowse(), loadMine()]);
  } catch (error) {
    setText("tone-sharing-profile-status", tr("toneSharing.profileSaveFailed", { message: (error as Error).message }));
  } finally {
    if (saveButton) {
      saveButton.disabled = false;
    }
  }
}
