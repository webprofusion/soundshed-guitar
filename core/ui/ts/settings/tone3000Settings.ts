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

let accountControlsBound = false;

export function refreshTone3000AccountStatus(overrideMessage?: string): void {
  const signedIn = isTone3000SignedIn();
  const pending = isTone3000SignInPending();
  const username = getTone3000SignedInUsername();

  if (tone3000OAuthSignInButton) {
    tone3000OAuthSignInButton.hidden = signedIn;
    tone3000OAuthSignInButton.disabled = pending;
    tone3000OAuthSignInButton.textContent = pending ? "Waiting for browser…" : "Sign in with Tone3000";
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
      tone3000AccountStatus.textContent = "Complete sign-in in your browser to connect your Tone3000 account.";
    } else if (signedIn) {
      tone3000AccountStatus.textContent = username
        ? `Signed in as @${username}. Favourites enabled; public search uses the Soundshed API.`
        : "Signed in to Tone3000. Favourites enabled; public search uses the Soundshed API.";
    } else {
      tone3000AccountStatus.textContent =
        "Not signed in. Public search uses the Soundshed API; sign in with Tone3000 to view your Favourites.";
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
    showNotification("Signed out of Tone3000");
  });

  subscribeTone3000OAuthStatus((payload) => {
    if (payload.status === "connected") {
      refreshTone3000AccountStatus();
      showNotification(
        payload.username ? `Signed in to Tone3000 as @${payload.username}` : "Signed in to Tone3000",
      );
    } else if (payload.status === "error") {
      refreshTone3000AccountStatus(payload.error || "Tone3000 sign-in failed.");
      showNotification("Tone3000 sign-in failed", payload.error || "");
    } else if (payload.status === "expired") {
      refreshTone3000AccountStatus(payload.error || "Tone3000 session expired. Sign in again to access Favourites.");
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
    updateTone3000ProxyHealthStatus("API health: checking...");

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
        const message = typeof reported === "string" && reported ? reported : `HTTP ${response.status}`;
        updateTone3000ProxyHealthStatus(`API health: failed (${message})`);
        return;
      }

      updateTone3000ProxyHealthStatus("API health: OK");
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      updateTone3000ProxyHealthStatus(`API health: failed (${message})`);
    } finally {
      tone3000ProxyHealthCheckButton.disabled = false;
    }
  });
}
