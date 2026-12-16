/**
 * Tone3000 account settings: OAuth 2.0 + PKCE sign-in for user Favourites, and the
 * Soundshed proxy health check. Public Tone3000 traffic always routes through the Soundshed API.
 */

import { getApiBaseUrl } from "../apiConfig.js";
import { showNotification } from "../notifications.js";
import {
  cancelTone3000SignIn,
  disconnectTone3000SignIn,
  getTone3000SignedInUsername,
  isTone3000SignedIn,
  isTone3000SignInPending,
  startTone3000SignIn,
  subscribeTone3000OAuthStatus,
} from "../tone3000.js";
import {
  tone3000AccountStatus,
  tone3000OAuthCancelButton,
  tone3000OAuthSignInButton,
  tone3000OAuthSignOutButton,
  tone3000ProxyHealthCheckButton,
  tone3000ProxyHealthStatus,
} from "./dom.js";
import { tr } from "../i18n.js";

let accountControlsBound = false;

export function refreshTone3000AccountStatus(overrideMessage?: string): void {
  const signedIn = isTone3000SignedIn();
  const pending = isTone3000SignInPending();
  const username = getTone3000SignedInUsername();

  if (tone3000OAuthSignInButton) {
    tone3000OAuthSignInButton.hidden = signedIn;
    tone3000OAuthSignInButton.disabled = pending;
    tone3000OAuthSignInButton.textContent = pending ? tr("tone3000.waitingForBrowser") : tr("common.signInWithTone3000");
  }

  if (tone3000OAuthCancelButton) {
    tone3000OAuthCancelButton.hidden = !pending;
  }

  if (tone3000OAuthSignOutButton) {
    tone3000OAuthSignOutButton.hidden = !signedIn;
  }

  if (tone3000AccountStatus) {
    if (overrideMessage) {
      tone3000AccountStatus.textContent = overrideMessage;
    } else if (pending) {
      tone3000AccountStatus.textContent = tr("tone3000.completeSignInInYour");
    } else if (signedIn) {
      tone3000AccountStatus.textContent = username
        ? tr("tone3000.signedInAsFavouritesEnabled", { username })
        : tr("tone3000.signedInToTone3000Favourites");
    } else {
      tone3000AccountStatus.textContent =
        tr("settings.notSignedInSignIn");
    }
  }
}

export function initTone3000AccountControls(): void {
  if (accountControlsBound) {
    return;
  }
  accountControlsBound = true;

  tone3000OAuthSignInButton?.addEventListener("click", () => {
    startTone3000SignIn();
    refreshTone3000AccountStatus();
  });

  tone3000OAuthCancelButton?.addEventListener("click", () => {
    cancelTone3000SignIn();
    refreshTone3000AccountStatus();
  });

  tone3000OAuthSignOutButton?.addEventListener("click", () => {
    disconnectTone3000SignIn();
    refreshTone3000AccountStatus();
    showNotification(tr("tone3000.signedOutOfTone3000"));
  });

  subscribeTone3000OAuthStatus((payload) => {
    if (payload.status === "connected") {
      refreshTone3000AccountStatus();
      showNotification(
        payload.username ? tr("tone3000.signedInToTone3000As", { username: payload.username }) : tr("tone3000.signedInToTone3000"),
      );
    } else if (payload.status === "error") {
      refreshTone3000AccountStatus(payload.error || tr("tone3000.tone3000SignInFailed"));
      showNotification(tr("tone3000.tone3000SignInFailed2"), payload.error || "");
    } else if (payload.status === "expired") {
      refreshTone3000AccountStatus(payload.error || tr("tone3000.tone3000SessionExpiredSignIn"));
    } else {
      refreshTone3000AccountStatus();
    }
  });
}

export function updateTone3000ProxyHealthStatus(message: string): void {
  if (!tone3000ProxyHealthStatus) {
    return;
  }
  tone3000ProxyHealthStatus.textContent = message;
}

export function initTone3000ProxyHealthCheck(): void {
  if (!tone3000ProxyHealthCheckButton || tone3000ProxyHealthCheckButton.dataset.bound === "true") {
    return;
  }

  tone3000ProxyHealthCheckButton.dataset.bound = "true";
  tone3000ProxyHealthCheckButton.addEventListener("click", async () => {
    if (!tone3000ProxyHealthCheckButton) {
      return;
    }

    tone3000ProxyHealthCheckButton.disabled = true;
    updateTone3000ProxyHealthStatus(tr("tone3000.apiHealthChecking"));

    try {
      const apiBase = getApiBaseUrl().trim().replace(/\/+$/, "");
      const response = await fetch(`${apiBase}/resourcesearch/health`, {
        method: "GET",
        credentials: "include",
      });

      let payload: unknown = null;
      try {
        payload = await response.json();
      } catch {
        payload = null;
      }

      if (!response.ok) {
        const reported = (payload && typeof payload === "object" && "error" in payload)
          ? (payload as { error?: { message?: unknown } }).error?.message
          : undefined;
        const message = typeof reported === "string" && reported ? reported : tr("common.http", { status: response.status });
        updateTone3000ProxyHealthStatus(tr("tone3000.apiHealthFailed", { message }));
        return;
      }

      updateTone3000ProxyHealthStatus(tr("tone3000.apiHealthOk"));
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      updateTone3000ProxyHealthStatus(tr("tone3000.apiHealthFailed", { message }));
    } finally {
      tone3000ProxyHealthCheckButton.disabled = false;
    }
  });
}
