import { tr } from "./i18n.js";

type DialogMode = "alert" | "confirm" | "prompt" | "save";

/** True for the main button, false for Cancel and every other way out, "other" for the button between them. */
type DialogAnswer = boolean | "other";

/** What the player wants done with work that is not saved. */
export type SaveAnswer = "save" | "discard" | "cancel";

interface DialogOptions {
  title?: string;
  message: string;
  /** The main button takes something away that does not come back. */
  danger?: boolean;
  okLabel?: string;
  /** The third button, in the "save" mode. */
  otherLabel?: string;
  cancelLabel?: string;
  mode: DialogMode;
  /** A prompt's starting text. */
  defaultValue?: string;
  /** A prompt for text that runs over several lines, edited in a textarea. */
  multiline?: boolean;
}

let dialogModal: HTMLElement | null = null;
let dialogTitle: HTMLElement | null = null;
let dialogMessage: HTMLElement | null = null;
let dialogOkButton: HTMLButtonElement | null = null;
let dialogCancelButton: HTMLButtonElement | null = null;
let dialogOtherButton: HTMLButtonElement | null = null;
let dialogCloseButton: HTMLButtonElement | null = null;
let dialogInput: HTMLInputElement | null = null;
let dialogTextarea: HTMLTextAreaElement | null = null;
/** The field the open prompt is using; null for an alert or confirm. */
let activeField: HTMLInputElement | HTMLTextAreaElement | null = null;
let activeResolve: ((value: DialogAnswer) => void) | null = null;
let activeMode: DialogMode = "alert";
/** Alerts that arrived while a confirm/prompt was open wait until it finishes. */
const pendingAlerts: Array<{ options: DialogOptions; resolve: (value: DialogAnswer) => void }> = [];
/** What had the keyboard before the dialog opened, given it back when the dialog closes. */
let focusBeforeDialog: HTMLElement | null = null;

function resetDialogState(): void {
  if (dialogOkButton) {
    dialogOkButton.disabled = false;
  }
  if (dialogCancelButton) {
    dialogCancelButton.disabled = false;
  }
}

function closeDialog(result: DialogAnswer): void {
  if (!dialogModal) {
    return;
  }

  dialogModal.style.display = "none";
  resetDialogState();
  if (dialogInput) dialogInput.style.display = "none";
  if (dialogTextarea) dialogTextarea.style.display = "none";

  if (activeResolve) {
    const resolve = activeResolve;
    activeResolve = null;
    resolve(result);
  }

  if (pendingAlerts.length > 0) {
    const next = pendingAlerts.shift()!;
    showDialogNow(next.options, next.resolve);
    return;
  }

  const previous = focusBeforeDialog;
  focusBeforeDialog = null;
  // Back to the control the user was on, unless the answer has already moved focus elsewhere.
  if (previous?.isConnected && (!document.activeElement || document.activeElement === document.body || dialogModal.contains(document.activeElement))) {
    previous.focus({ preventScroll: true });
  }
}

function showDialogNow(options: DialogOptions, resolve: (value: DialogAnswer) => void): void {
  if (!dialogModal || !dialogTitle || !dialogMessage || !dialogOkButton || !dialogCancelButton) {
    resolve(options.mode === "alert" || options.mode === "prompt");
    return;
  }

  activeMode = options.mode;
  activeResolve = resolve;
  dialogTitle.textContent = options.title ?? (options.mode === "confirm" ? tr("app.confirm") : tr("app.notice"));
  dialogMessage.textContent = options.message;

  dialogOkButton.textContent = options.okLabel ?? tr("common.ok");
  dialogOkButton.classList.toggle("btn-danger", options.danger === true);
  dialogOkButton.classList.toggle("btn-primary", options.danger !== true);
  dialogCancelButton.textContent = options.cancelLabel ?? tr("common.cancel");
  dialogCancelButton.style.display = options.mode === "alert" ? "none" : "inline-flex";
  if (dialogOtherButton) {
    dialogOtherButton.textContent = options.otherLabel ?? tr("common.dontSave");
    dialogOtherButton.style.display = options.mode === "save" ? "inline-flex" : "none";
  }

  activeField = options.mode === "prompt" ? (options.multiline ? dialogTextarea : dialogInput) : null;
  for (const field of [dialogInput, dialogTextarea]) {
    if (field) field.style.display = field === activeField ? "block" : "none";
  }
  if (activeField) {
    activeField.value = options.defaultValue ?? "";
  }

  dialogModal.style.display = "flex";
  if (activeField) {
    // Focused while still inside the press that opened the prompt, so iOS raises its keyboard.
    activeField.focus();
    activeField.select();
  } else {
    // The keyboard goes to the dialog, not the page behind it: an alert's OK, and a confirm's
    // Cancel, so a stray Enter never confirms a delete or a discard.
    (options.mode === "confirm" ? dialogCancelButton : dialogOkButton).focus({ preventScroll: true });
  }
}

function openDialog(options: DialogOptions): Promise<DialogAnswer> {
  if (!dialogModal || !dialogTitle || !dialogMessage || !dialogOkButton || !dialogCancelButton) {
    console.warn("Dialog modal elements not found; falling back to console output.");
    return Promise.resolve(options.mode === "alert" || options.mode === "prompt");
  }

  // An incoming alert must not cancel an open confirm or prompt.
  if (activeResolve && options.mode === "alert") {
    return new Promise<DialogAnswer>((resolve) => {
      pendingAlerts.push({ options, resolve });
    });
  }

  if (activeResolve) {
    const prevResolve = activeResolve;
    activeResolve = null;
    prevResolve(false);
  } else {
    const focused = document.activeElement;
    focusBeforeDialog = focused instanceof HTMLElement && focused !== document.body ? focused : null;
  }

  return new Promise<DialogAnswer>((resolve) => {
    showDialogNow(options, resolve);
  });
}

export function showAlert(message: string, title = tr("app.notice")): Promise<void> {
  return openDialog({
    mode: "alert",
    title,
    message,
    okLabel: tr("common.ok"),
  }).then(() => undefined);
}

/** What a confirmation's buttons say. */
export interface ConfirmAction {
  /** What pressing it does: "Delete", "Import". Never "OK", which says nothing without the question. */
  ok: string;
  cancel?: string;
  /** For what cannot be undone: a delete, an overwrite. */
  danger?: boolean;
}

export function showConfirm(message: string, title: string, action: ConfirmAction): Promise<boolean> {
  return openDialog({
    mode: "confirm",
    title,
    message,
    danger: action.danger,
    okLabel: action.ok,
    cancelLabel: action.cancel ?? tr("common.cancel"),
  }).then((answer) => answer === true);
}

/** A question with two ways on, neither of which loses anything, and Cancel. The keyboard is on `ok`. */
export async function showChoice(message: string, title: string, choice: { ok: string; other: string }): Promise<"ok" | "other" | "cancel"> {
  const answer = await openDialog({ mode: "save", title, message, okLabel: choice.ok, otherLabel: choice.other });
  return answer === "other" ? "other" : answer ? "ok" : "cancel";
}

/**
 * Asked wherever going on would lose work that is not saved: Save, Don't save or Cancel. Escape, the
 * close button and a click outside are Cancel. Save has the keyboard, as the answer that loses nothing.
 */
export async function askToSave(message: string): Promise<SaveAnswer> {
  const answer = await openDialog({
    mode: "save",
    title: tr("common.unsavedChanges"),
    message,
    okLabel: tr("common.save"),
  });
  return answer === "other" ? "discard" : answer ? "save" : "cancel";
}

/**
 * Asks for a line of text, or several with `multiline`: the entered text on OK, null on
 * Cancel, Escape or the close button. `window.prompt()` is no use for this: a WKWebView
 * returns null from it on iOS and macOS, since JUCE's delegate never shows its panel.
 */
export async function showPrompt(
  message: string,
  defaultValue = "",
  options: { title?: string; okLabel?: string; cancelLabel?: string; multiline?: boolean } = {},
): Promise<string | null> {
  if (!dialogInput || !dialogTextarea) {
    console.warn("Dialog prompt fields not found; the prompt is treated as cancelled.");
    return null;
  }
  const field = options.multiline ? dialogTextarea : dialogInput;
  const ok = await openDialog({
    mode: "prompt",
    title: options.title ?? tr("app.enterAValue"),
    message,
    okLabel: options.okLabel ?? tr("common.ok"),
    cancelLabel: options.cancelLabel ?? tr("common.cancel"),
    defaultValue,
    multiline: options.multiline,
  });
  return ok ? field.value : null;
}

/** True while an alert, confirm or prompt is on screen; modals beneath it should leave the keyboard alone. */
export function isDialogOpen(): boolean {
  return Boolean(dialogModal && dialogModal.style.display !== "none");
}

export function initializeDialogModals(): void {
  dialogModal = document.getElementById("dialog-modal");
  dialogTitle = document.getElementById("dialog-title");
  dialogMessage = document.getElementById("dialog-message");
  dialogOkButton = document.getElementById("dialog-ok") as HTMLButtonElement | null;
  dialogCancelButton = document.getElementById("dialog-cancel") as HTMLButtonElement | null;
  dialogOtherButton = document.getElementById("dialog-other") as HTMLButtonElement | null;
  dialogCloseButton = document.getElementById("dialog-close") as HTMLButtonElement | null;
  dialogInput = document.getElementById("dialog-input") as HTMLInputElement | null;
  dialogTextarea = document.getElementById("dialog-textarea") as HTMLTextAreaElement | null;

  if (!dialogModal || !dialogOkButton || !dialogCancelButton) {
    console.warn("Dialog modal markup missing; alert/confirm fallbacks will be disabled.");
    return;
  }

  dialogOkButton.addEventListener("click", () => closeDialog(true));
  dialogCancelButton.addEventListener("click", () => closeDialog(false));
  dialogOtherButton?.addEventListener("click", () => closeDialog("other"));
  dialogCloseButton?.addEventListener("click", () => closeDialog(activeMode === "alert"));

  // Enter accepts a single-line prompt; in the textarea it starts a new line.
  dialogInput?.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      closeDialog(true);
    }
  });

  dialogModal.addEventListener("mousedown", (event) => {
    if (event.target === dialogModal) {
      closeDialog(activeMode === "alert");
    }
  });

  // Tab cycles through the dialog's own controls while it is open (even if focus moved to body).
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Tab" || !dialogModal || !isDialogOpen()) {
      return;
    }
    const controls = Array.from(dialogModal.querySelectorAll<HTMLElement>("button, input, textarea"))
      .filter((control) => control.style.display !== "none" && !(control as HTMLButtonElement).disabled);
    if (controls.length === 0) {
      return;
    }
    const first = controls[0];
    const last = controls[controls.length - 1];
    if (!dialogModal.contains(document.activeElement)) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    } else if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }, true);

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && isDialogOpen()) {
      // Handled in capture phase: no underlying modal, popover, or sheet may also react to this Escape.
      event.preventDefault();
      event.stopImmediatePropagation();
      closeDialog(false);
    }
  }, true);

  window.alert = (message?: string) => {
    void showAlert(String(message ?? ""));
  };

  window.confirm = (_message?: string) => {
    void showAlert("bug: window.confirm is disabled; use showConfirm() instead");
    return false;
  };

  window.prompt = (_message?: string) => {
    void showAlert("bug: window.prompt is disabled; use showPrompt() instead");
    return null;
  };
}
