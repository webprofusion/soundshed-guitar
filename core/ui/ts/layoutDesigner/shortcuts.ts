/** The designer's keys. Those that are also letters or arrows stay out of the way of a field in use. */

export interface DesignerActions {
  save: () => void;
  undo: () => void;
  redo: () => void;
  cut: () => void;
  copy: () => void;
  paste: () => void;
  duplicate: () => void;
  remove: () => void;
  /** `coarse`: by a grid step in place of 1. */
  nudge: (dx: number, dy: number, coarse: boolean) => void;
  restack: (forward: boolean) => void;
  toggleGrid: () => void;
  togglePreview: () => void;
  zoomBy: (step: number) => void;
  fit: () => void;
  actualSize: () => void;
  goBack: () => void;
}

const NOT_TYPED_IN = new Set(["button", "checkbox", "color", "file", "radio", "range", "reset", "submit"]);

/** Whether keys typed at `target` go into it as text. */
export function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLInputElement && !NOT_TYPED_IN.has(target.type);
}

/** Whether `target` uses the arrows and letters itself: a menu of choices or a slider. */
function usesPlainKeys(target: EventTarget | null): boolean {
  return target instanceof HTMLSelectElement
    || (target instanceof HTMLInputElement && target.type === "range")
    || (target instanceof Element && target.closest(".layout-image-picker") !== null);
}

const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

/** Does what `event` asks for. False when it is not one of the designer's keys just now. */
export function runShortcut(event: KeyboardEvent, actions: DesignerActions): boolean {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const typing = isTypingTarget(event.target);

  if ((event.ctrlKey || event.metaKey) && !event.altKey) {
    if (key === "s") {
      actions.save();
      return true;
    }
    if (typing) return false;
    switch (key) {
      case "z": (event.shiftKey ? actions.redo : actions.undo)(); return true;
      case "y": actions.redo(); return true;
      case "x": actions.cut(); return true;
      case "c": actions.copy(); return true;
      case "v": actions.paste(); return true;
      case "d": actions.duplicate(); return true;
      default: return false;
    }
  }
  if (event.ctrlKey || event.metaKey || event.altKey || typing) return false;
  if (key === "Escape") {
    actions.goBack();
    return true;
  }
  if (usesPlainKeys(event.target)) return false;
  if (key in ARROWS) {
    const [dx, dy] = ARROWS[key];
    actions.nudge(dx, dy, event.shiftKey);
    return true;
  }
  switch (key) {
    case "Delete":
    case "Backspace": actions.remove(); return true;
    case "]": actions.restack(true); return true;
    case "[": actions.restack(false); return true;
    case "g": actions.toggleGrid(); return true;
    case "p": actions.togglePreview(); return true;
    case "+":
    case "=": actions.zoomBy(0.25); return true;
    case "-":
    case "_": actions.zoomBy(-0.25); return true;
    case "f": actions.fit(); return true;
    case "0": actions.actualSize(); return true;
    default: return false;
  }
}
