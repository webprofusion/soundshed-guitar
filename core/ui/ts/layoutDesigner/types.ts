/** The shapes the designer works in: what is selected, and the resources a control can be pointed at. */

export type SelectedElement =
  | { type: "control"; paramKey: string }
  | { type: "label"; id: string }
  | { type: "overlay"; id: string }
  | { type: "background"; layerIndex: number }
  /** The effect's own controls, one block on the layout (useDefaultControls). */
  | { type: "defaultControls" }
  /** The layout itself. */
  | null;

export interface LayoutResourceCandidate {
  controlKey: string;
  displayName: string;
  resourceType: string;
  resourceIndex: number;
  exposedResourceId?: string;
  allowBrowseFile?: boolean;
}
