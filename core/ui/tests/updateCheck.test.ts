/**
 * The update check, from the server's answer to what the user sees: the header's
 * update button, and the dialog it opens. Uses the real header and dialog markup.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../ts/notifications.js", () => ({ clearNotification: vi.fn(), showNotification: vi.fn() }));

let sentMessages: Record<string, unknown>[] = [];
window.IPlugSendMsg = (raw: string) => {
  try {
    sentMessages.push(JSON.parse(raw) as Record<string, unknown>);
  } catch {
    // ignore non-JSON test payloads
  }
};

const fragment = (path: string) => readFileSync(join(__dirname, "..", "ui-components", path), "utf8");

/** A fresh module graph each time: the check latches once per session. */
async function load(appSettings: Record<string, unknown> = { "app.instanceId": "test-instance" }) {
  vi.resetModules();
  sentMessages = [];
  const { uiState } = await import("../ts/state.js");
  const { triggerUpdateCheck, onUpdateCheckResult } = await import("../ts/updateCheck.js");
  uiState.appSettings = appSettings as typeof uiState.appSettings;
  uiState.environment = { standalone: true, audioDeviceSettings: false, version: "1.4.0", os: "Windows", cpu: "x64" };
  return { uiState, triggerUpdateCheck, onUpdateCheckResult };
}

const headerButton = () => document.getElementById("header-update-btn") as HTMLButtonElement;
const modal = () => document.getElementById("update-modal") as HTMLElement;

beforeEach(() => {
  vi.useFakeTimers();
  document.body.innerHTML = fragment("header-icon-bar.html") + fragment("modals/update-modal.html");
});

afterEach(() => {
  vi.useRealTimers();
  document.body.innerHTML = "";
});

describe("update check", () => {
  it("shows the header button for a newer release, and it opens the dialog", async () => {
    const { triggerUpdateCheck, onUpdateCheckResult } = await load();

    expect(headerButton().hidden).toBe(true);
    triggerUpdateCheck();
    await vi.advanceTimersByTimeAsync(5000);

    const req = sentMessages.find((m) => m.type === "checkForUpdates");
    expect(req).toMatchObject({ type: "checkForUpdates", force: false });

    onUpdateCheckResult({
      available: true,
      currentVersion: "1.4.0",
      latestVersion: "1.5.0",
      downloadUrl: "https://guitar.soundshed.com/download",
      releaseNotes: "## What's new\n- Better tones",
    });

    expect(headerButton().hidden).toBe(false);
    expect(document.getElementById("header-update-version")?.textContent).toBe("1.5.0");

    expect(modal().style.display).toBe("none");
    headerButton().click();
    expect(modal().style.display).toBe("flex");
    expect(document.getElementById("update-modal-version")?.textContent).toBe("1.5.0");
    expect(document.getElementById("update-modal-current")?.textContent).toBe("1.4.0");
    expect(document.getElementById("update-modal-notes")?.querySelector("h2")?.textContent).toBe("What's new");
    expect(document.getElementById("update-modal-download")?.getAttribute("href")).toBe("https://guitar.soundshed.com/download");

    (document.getElementById("update-modal-later") as HTMLButtonElement).click();
    expect(modal().style.display).toBe("none");
  });

  it("stays quiet when the server's latest is not newer", async () => {
    const { uiState, triggerUpdateCheck, onUpdateCheckResult } = await load();

    triggerUpdateCheck();
    await vi.advanceTimersByTimeAsync(5000);

    expect(sentMessages.filter((m) => m.type === "checkForUpdates")).toHaveLength(1);
    onUpdateCheckResult({
      available: true,
      currentVersion: "1.4.0",
      latestVersion: "1.4.0",
      downloadUrl: "https://guitar.soundshed.com/download",
      releaseNotes: "",
    });
    expect(headerButton().hidden).toBe(true);
    expect(uiState.availableUpdate ?? null).toBeNull();
  });

  it("never links the download to anything but http(s)", async () => {
    const { uiState, onUpdateCheckResult } = await load();

    onUpdateCheckResult({
      available: true,
      currentVersion: "1.4.0",
      latestVersion: "1.5.0",
      downloadUrl: "javascript:alert(1)",
      releaseNotes: "",
    });
    expect(headerButton().hidden).toBe(false);

    expect(uiState.availableUpdate?.downloadUrl).toBe("");
    headerButton().click();
    const download = document.getElementById("update-modal-download") as HTMLAnchorElement;
    expect(download.getAttribute("href")).toBe("#");
    expect(download.style.display).toBe("none");
  });

  it("checks once the setting is turned back on, not only at the next launch", async () => {
    const { uiState, triggerUpdateCheck } = await load({ "app.instanceId": "test-instance", "app.updateCheckEnabled": false });

    triggerUpdateCheck();
    await vi.advanceTimersByTimeAsync(5000);
    expect(sentMessages.filter((m) => m.type === "checkForUpdates")).toHaveLength(0);

    uiState.appSettings["app.updateCheckEnabled"] = true;
    triggerUpdateCheck();
    await vi.advanceTimersByTimeAsync(5000);
    expect(sentMessages.filter((m) => m.type === "checkForUpdates")).toHaveLength(1);
  });
});
