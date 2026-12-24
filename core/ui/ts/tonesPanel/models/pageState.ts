/**
 * What the Models & IRs page is showing, and what the modules around the page may ask of it.
 * Kept apart from the page so the row modules can name these without importing the page.
 */

import type { DetailsTab } from "../../resourceBrowser/libraryDetails.js";
import type { ResourceRow } from "../../resourceBrowser/resourceRow.js";
import type { VirtualList } from "../../resourceBrowser/virtualList.js";
import type { PackSection } from "../../resourceBrowser/libraryPacks.js";
import type { ListEntry } from "./list.js";
import type { KindOption, ModelsFilter, ModelsSource } from "./model.js";

/** What the page is showing. The row modules read it and ask for changes through `ModelsPageHost`. */
export interface PageState {
  source: ModelsSource;
  filter: ModelsFilter;
  /** The directory shown for a saved folder. */
  folderPath: string;
  selected: Set<string>;
  /** Where a shift-click's range starts. */
  anchorKey: string | null;
  highlightKey: string | null;
  expandedKey: string | null;
  /** Active tab inside the expanded row's details panel ("details" or "used-by"). */
  expandedTab: DetailsTab;
  /** The row whose "All metadata" is open. */
  allMetadataKey: string | null;
  /** Active tab ("models" or "details") inside each expanded pack group. */
  packSections: Map<string, PackSection>;
  entries: ListEntry[];
  rows: ResourceRow[];
  mode: "library" | "directory" | "index" | "all";
  tagCounts: Array<{ tag: string; count: number }>;
  kindOptions: KindOption[];
}

/** What the list's and the bulk bar's handlers may ask of the page. */
export interface ModelsPageHost {
  state: PageState;
  virtualList: VirtualList<ListEntry>;
  /** Recomputes what is listed and redraws. */
  draw(scrollTop?: number): void;
  /** Redraws the rows in view and the bulk bar; the listing is unchanged. */
  redrawRows(): void;
  /** Asks the engine again for what is listed, keeping the place. */
  reload(): void;
  setFilter(patch: Partial<ModelsFilter>): void;
  clearFilters(): void;
  /** Opens a directory of a saved folder. */
  openFolder(path: string, rootId?: string): void;
  addFolder(): void;
  togglePack(packKey: string, open: boolean): void;
  /** The list is near its end: fetch the next page if there is one. */
  nextPage(): void;
}