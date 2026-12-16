/**
 * The docked bulk bar of the Models & IRs page: what it offers for a selection, and what each of
 * its buttons does. It is only ever given rows that are listed.
 */

import { Features, isFeatureEnabled } from "../../featureFlags.js";
import { FOLDER_LOOKUP_BATCH } from "../../resourceBrowser/folderTone3000.js";
import { isRowAvailable, isRowInLibrary, type ResourceRow } from "../../resourceBrowser/resourceRow.js";
import {
  addRowsToLibrary, blendableIds, deleteRows, editRowsTags, favouriteRows, openBlendForResources, setRowsCategory,
} from "./actions.js";
import { filesToIdentify, identifyFiles } from "./tools.js";
import type { BulkModel } from "./view.js";
import { tr } from "../../i18n.js";

export function bulkModel(chosen: ResourceRow[], listed: number): BulkModel {
  return {
    selected: chosen.length,
    listed,
    categorisable: chosen.filter((row) => row.origin === "library" && !row.builtIn).length,
    toAdd: chosen.filter((row) => row.origin === "file" && !isRowInLibrary(row) && isRowAvailable(row)).length,
    toIdentify: filesToIdentify(chosen).length,
    identifyBatch: FOLDER_LOOKUP_BATCH,
    blendable: isFeatureEnabled(Features.BlendTools) ? blendableIds(chosen).length : 0,
    deletable: chosen.filter((row) => row.origin === "library" && !row.builtIn).length,
  };
}

export type BulkAction = "all" | "tags" | "category" | "favourite" | "add" | "identify" | "blend" | "delete" | "clear";

/**
 * Runs a bulk bar button on the selected rows. `changed` is called when what the rows show may
 * have changed; "all" and "clear" are the page's own and are not handled here.
 */
export async function runBulkAction(
  action: BulkAction,
  chosen: ResourceRow[],
  context: { knownTags: string[]; categories: string[]; changed: () => void },
): Promise<void> {
  if (!chosen.length) return;
  if (action === "tags") {
    if (await editRowsTags(chosen, context.knownTags)) context.changed();
  } else if (action === "category") {
    await setRowsCategory(chosen, context.categories);
  } else if (action === "favourite") {
    favouriteRows(chosen);
    context.changed();
  } else if (action === "add") {
    addRowsToLibrary(chosen);
    context.changed();
  } else if (action === "identify") {
    await identifyFiles(filesToIdentify(chosen), context.changed);
  } else if (action === "blend") {
    const ids = blendableIds(chosen);
    if (ids.length >= 2) openBlendForResources(tr("library.selected2", { count: ids.length }), "", ids);
  } else if (action === "delete") {
    await deleteRows(chosen);
  }
}
