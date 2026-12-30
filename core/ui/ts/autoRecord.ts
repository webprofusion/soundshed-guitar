/**
 * Auto Record: the flyout on the footer's Rec button. The engine keeps the last minutes of dry
 * guitar in memory (AutoRecordService) and says how much there is in `autoRecordState`; this shows
 * it, switches it, and asks for the last thing played: as a take for New Riff, or saved at once in whole bars.
 *
 * One owner of the state: applyAutoRecordState writes it, the button and an open flyout follow.
 */

import { keepAutoRecord, saveAutoRecord, setAutoRecord } from "./bridge.js";
import { SHARED_AUTO_RECORD_SECONDS } from "./generated/uiShared.js";
import { tr } from "./i18n.js";
import { closePopupMenu, isPopupMenuOpen, openPopupMenu, updatePopupMenu, type PopupMenuItem } from "./popupMenu.js";

export interface AutoRecordState {
  /** The standalone app, with the Riff Library on. */
  available: boolean;
  enabled: boolean;
  /** The length chosen. */
  seconds: number;
  /** How much is held, and how much of it is the last thing played. */
  filledSeconds: number;
  performanceSeconds: number;
  /** The whole bars Keep and Continue would save of it. */
  performanceBars: number;
}

let state: AutoRecordState = { available: false, enabled: false, seconds: 120, filledSeconds: 0, performanceSeconds: 0, performanceBars: 0 };
let button: HTMLButtonElement | null = null;
let menuOpen = false;

const clock = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

const lengthLabel = (seconds: number): string =>
  seconds < 60 ? tr("autoRecord.seconds", { count: seconds }) : tr("autoRecord.minutes", { count: Math.round(seconds / 60) });

export function autoRecordMenuItems(from: AutoRecordState): PopupMenuItem[] {
  const held = from.enabled && from.filledSeconds >= 1;
  const bars = from.enabled ? from.performanceBars : 0;
  return [
    { id: "record", label: tr("app.recordRiff") },
    { id: "toggle", label: tr("autoRecord.title"), checked: from.enabled, separator: true, title: tr("autoRecord.description") },
    {
      id: "status",
      note: true,
      label: held
        ? tr("autoRecord.holding", { time: clock(from.filledSeconds) })
        : from.enabled ? tr("autoRecord.nothingYet") : tr("autoRecord.off"),
      title: tr("autoRecord.description"),
    },
    {
      id: "keep",
      label: tr("autoRecord.keepLast"),
      hint: held ? clock(Math.max(1, from.performanceSeconds)) : undefined,
      disabled: !held,
    },
    {
      id: "save",
      label: tr("autoRecord.keepAndContinue"),
      hint: bars > 0 ? tr("autoRecord.bars", { count: bars }) : undefined,
      title: tr("autoRecord.keepAndContinueTip"),
      disabled: bars < 1,
    },
    { id: "lengths", label: tr("autoRecord.keepUpTo"), note: true, separator: true },
    ...SHARED_AUTO_RECORD_SECONDS.map((seconds) => ({
      id: `length:${seconds}`,
      label: lengthLabel(seconds),
      checked: from.seconds === seconds,
      radio: true,
      disabled: !from.enabled,
    })),
  ];
}

function renderButton(): void {
  if (!button) return;
  const on = state.available && state.enabled;
  button.classList.toggle("is-auto-recording", on);
  const label = on ? tr("autoRecord.recIsOn", { time: clock(state.filledSeconds) }) : tr("app.recordRiff");
  if (button.title !== label) button.title = label;
  if (state.available) button.setAttribute("aria-haspopup", "menu");
  else button.removeAttribute("aria-haspopup");
}

/** The engine's `autoRecordState`. */
export function applyAutoRecordState(payload: Record<string, unknown>): void {
  const number = (key: string, fallback: number): number => (typeof payload[key] === "number" ? (payload[key] as number) : fallback);
  state = {
    available: payload.available === true,
    enabled: payload.enabled === true,
    seconds: number("seconds", state.seconds),
    filledSeconds: number("filledSeconds", 0),
    performanceSeconds: number("performanceSeconds", 0),
    performanceBars: number("performanceBars", 0),
  };
  renderButton();
  if (menuOpen && isPopupMenuOpen()) updatePopupMenu(autoRecordMenuItems(state));
}

async function openRecordMenu(anchor: HTMLButtonElement, record: () => void): Promise<void> {
  const opened = openPopupMenu(
    { label: tr("common.rec"), anchor, items: autoRecordMenuItems(state), keepOpen: true },
    (id) => {
      if (id === "record" || id === "keep" || id === "save") {
        closePopupMenu();
        if (id === "record") record();
        else if (id === "keep") keepAutoRecord();
        else saveAutoRecord();
        return;
      }
      // The engine answers with the state it now has, which redraws the open flyout.
      if (id === "toggle") setAutoRecord({ enabled: !state.enabled });
      else if (id.startsWith("length:")) setAutoRecord({ seconds: Number(id.slice("length:".length)) });
    },
  );
  menuOpen = isPopupMenuOpen();
  await opened;
  menuOpen = false;
}

/**
 * The footer's Rec button: the flyout, or `record` at once where there is no Auto Record. It does not ask the
 * engine for the state: this runs before the page can receive the answer, so main.ts asks with the other
 * start-up requests.
 */
export function bindRecordButton(recordButton: HTMLButtonElement | null, record: () => void): void {
  if (!recordButton || recordButton === button) return;
  button = recordButton;
  recordButton.addEventListener("click", () => {
    if (state.available) void openRecordMenu(recordButton, record);
    else record();
  });
  renderButton();
}
