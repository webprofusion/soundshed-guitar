/** Page parts (ui-components/*.html) as the built page has them: with their text and icons filled in. */

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const load = createRequire(import.meta.url);
const { applyIcons } = load("../scripts/shared-icons.js") as { applyIcons: (html: string) => string };
const { applyStrings } = load("../scripts/shared-strings.js") as { applyStrings: (html: string) => string };

/** `file` is its path under ui-components, such as "modals/dialog-modal.html". */
export function readPagePart(file: string): string {
  return applyIcons(applyStrings(readFileSync(join(__dirname, "..", "ui-components", file), "utf8")));
}
