/**
 * "Add mapping" under the MIDI and key mappings: a list of everything that can be controlled, and
 * Learn, which waits for the control or key to give it. The list of mappings above it is
 * automationPanel.ts's; so that a redraw of it never closes an open choice, this has a host of its own.
 */

import { mountTargetList } from "./automationTargetList.js";
import { buildTargetOptions, deriveLabel } from "./automationTargets.js";
import { postMessage } from "./bridge.js";
import { tr, trHtml } from "./i18n.js";
import { countCustomSlots, findSlotForAddress, nextCustomSlotId } from "./midiMapping.js";
import { showNotification } from "./notifications.js";
import { uiState } from "./state.js";

export interface AddMapping {
  /** Puts the button back, and shuts the choice if it was open. */
  close: () => void;
}

/** The slot that controls `address`, made for it when there is none yet. Null when there is no room for one. */
function slotFor(address: string): string | null {
  const slots = uiState.automation?.slots ?? [];
  const existing = findSlotForAddress(slots, address);
  if (existing) {
    return existing.slotId;
  }
  const maxCustomSlots = uiState.automation?.maxCustomSlots ?? 16;
  if (countCustomSlots(slots) >= maxCustomSlots) {
    showNotification(tr("midi.midiLearnUnavailable"), tr("midi.allCustomSlotsAreIn", { maxCustomSlots }));
    return null;
  }
  const slotId = nextCustomSlotId(slots);
  postMessage({ type: "setAutomationSlot", slotId, label: deriveLabel(address, uiState.automation?.registry ?? []), address });
  return slotId;
}

/**
 * Draws the button into `host`. `learn` starts learning on the slot chosen: the engine takes messages in
 * order, so a slot made here is there by then.
 */
export function bindAddMapping(host: HTMLElement | null, learn: (slotId: string) => void): AddMapping {
  const close = (): void => {
    if (!host) return;
    host.innerHTML = `<button class="automation-add-slot" type="button" data-add="open">${trHtml("midi.addMapping")}</button>`;
  };

  const open = (): void => {
    if (!host) return;
    // The name the mapping will have in the list, which for a default slot can differ from its target's.
    const slots = uiState.automation?.slots ?? [];
    const options = buildTargetOptions(uiState.automation?.registry ?? [])
      .map((option) => ({ ...option, label: findSlotForAddress(slots, option.address)?.label || option.label }));
    host.innerHTML = `
      <div class="automation-target-editor automation-add-mapping">
        <div class="automation-target-field">
          <span>${trHtml("midi.whatShouldItControl")}</span>
          <div class="automation-target-picker"></div>
        </div>
        <div class="automation-target-actions">
          <button class="automation-target-cancel" type="button" data-add="close">${trHtml("common.cancel")}</button>
        </div>
      </div>`;
    mountTargetList(host.querySelector<HTMLElement>(".automation-target-picker")!, options, "", (address) => {
      const slotId = slotFor(address);
      // Closed first: the next key goes to a key learn, not to this button.
      close();
      if (slotId) learn(slotId);
    });
    host.querySelector("input")?.focus();
  };

  host?.addEventListener("click", (event) => {
    const action = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-add]")?.dataset.add;
    if (action === "open") {
      open();
    } else if (action === "close") {
      close();
      host.querySelector("button")?.focus();
    }
  });

  close();
  return { close };
}
