/**
 * The settings flyout behind the chevron beside a control bar knob's readout: the noise gate's
 * (gateSettings.ts) and Transpose's (transposeSettings.ts). It opens under its trigger, one at a
 * time, and closes on a press outside or Escape. Styles: css/gate-settings.css.
 */

const VIEWPORT_MARGIN = 8;

export interface SettingsFlyoutOptions {
  triggerId: string;
  flyoutId: string;
  /** Builds or refreshes the content. False when it cannot yet, which leaves the flyout closed. */
  prepare(): boolean;
}

export interface SettingsFlyout {
  element(): HTMLElement | null;
  isOpen(): boolean;
  close(): void;
  /** Binds the trigger and the ways to close. Once, after the page is there. */
  bind(): void;
}

let openFlyout: SettingsFlyout | null = null;

export function createSettingsFlyout(options: SettingsFlyoutOptions): SettingsFlyout {
  const element = (): HTMLElement | null => document.getElementById(options.flyoutId);
  const trigger = (): HTMLElement | null => document.getElementById(options.triggerId);
  const isOpen = (): boolean => Boolean(element() && !element()!.hidden);

  const showOpen = (open: boolean): void => {
    trigger()?.setAttribute("aria-expanded", String(open));
    trigger()?.closest(".control-bar")?.classList.toggle("has-open-settings-flyout", open);
  };

  /**
   * Centres the flyout on its trigger, then pulls it back inside the window. Laid
   * out against its offset parent, the same way the input-calibration menu is.
   */
  const position = (): void => {
    const flyout = element();
    const anchor = trigger();
    const offsetParent = flyout?.offsetParent;
    if (!flyout || !anchor || !(offsetParent instanceof HTMLElement)) {
      return;
    }

    const parentRect = offsetParent.getBoundingClientRect();
    const triggerRect = anchor.getBoundingClientRect();
    const width = flyout.offsetWidth;

    const centeredLeft = triggerRect.left + (triggerRect.width / 2) - parentRect.left - (width / 2);
    const minLeft = VIEWPORT_MARGIN - parentRect.left;
    const maxLeft = window.innerWidth - VIEWPORT_MARGIN - parentRect.left - width;
    flyout.style.left = `${Math.round(Math.min(Math.max(centeredLeft, minLeft), Math.max(minLeft, maxLeft)))}px`;
  };

  const close = (): void => {
    const flyout = element();
    if (flyout) {
      flyout.hidden = true;
    }
    showOpen(false);
    if (openFlyout === self) {
      openFlyout = null;
    }
  };

  const open = (): void => {
    const flyout = element();
    if (!flyout || !options.prepare()) {
      return;
    }
    openFlyout?.close();
    openFlyout = self;
    flyout.hidden = false;
    position();
    showOpen(true);
  };

  const bind = (): void => {
    trigger()?.addEventListener("click", () => (isOpen() ? close() : open()));

    document.addEventListener("mousedown", (event) => {
      if (!isOpen() || !(event.target instanceof Node)) {
        return;
      }
      if (element()?.contains(event.target) || trigger()?.contains(event.target)) {
        return;
      }
      close();
    });

    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && isOpen()) {
        close();
        event.stopPropagation();
      }
    });

    window.addEventListener("resize", () => {
      if (isOpen()) {
        position();
      }
    });
  };

  const self: SettingsFlyout = { element, isOpen, close, bind };
  return self;
}
