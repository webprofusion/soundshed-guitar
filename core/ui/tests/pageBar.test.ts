/** The phone's page bar borrows the page's own controls: they must come back where they were. */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { buttonChoices, closeAfter, menuButton, openBarPanel, openPageBar, searchField, type PageBarSpec } from "../ts/pageBar/bar.js";
import { closePopupMenu, openPopupMenu } from "../ts/popupMenu.js";

const PAGE = `<section id="page"><div class="tools"><input id="find" type="text"><button id="go">Go</button></div>`
  + `<ul id="folders"><li data-folder-id="a"><button class="open">Leads</button><button class="more">⋯</button></li></ul></section>`;

const spec: PageBarSpec = {
  id: "test",
  label: "Test",
  host: "#page",
  watches: "#folders",
  fill(bar) {
    searchField(bar, "#find");
    const folder = menuButton(bar.lead, "Folders", () => undefined);
    return () => folder.show(document.querySelector("#folders .open")?.textContent ?? "");
  },
};

const press = (selector: string): void => document.querySelector<HTMLElement>(selector)!.click();

beforeEach(() => {
  document.body.innerHTML = PAGE;
});
afterEach(() => closePopupMenu());

describe("page bar", () => {
  it("holds the page's field and gives it back in its place", () => {
    const before = document.body.innerHTML;
    const bar = openPageBar(spec);
    expect(document.querySelector("#page")?.firstElementChild?.id).toBe("page-bar-test");
    expect(document.querySelector("#find")?.closest(".page-bar-search")).not.toBeNull();
    bar?.close();
    expect(document.body.innerHTML).toBe(before);
  });

  it("follows what it shows of the page", async () => {
    openPageBar(spec);
    const label = document.querySelector(".page-bar-lead .models-menu-btn-label");
    expect(label?.textContent).toBe("Leads");
    document.querySelector("#folders .open")!.textContent = "Cleans";
    await vi.waitFor(() => expect(label?.textContent).toBe("Cleans"));
  });

  it("clears the page's own field", () => {
    openPageBar(spec);
    const field = document.querySelector<HTMLInputElement>("#find")!;
    const heard = vi.fn();
    field.addEventListener("input", heard);
    field.value = "amp";
    press(".page-bar-clear");
    expect(field.value).toBe("");
    expect(heard).toHaveBeenCalledOnce();
  });

  it("offers only the buttons the page shows", () => {
    document.body.innerHTML = `<button class="t active">Presets</button><button class="t" hidden>Review</button><button class="t">Packs</button>`;
    expect(buttonChoices(".t").map(({ label, shown }) => [label, shown])).toEqual([["Presets", true], ["Packs", false]]);
  });
});

describe("a bar's panel", () => {
  function openFolders(): void {
    openBarPanel({
      anchor: document.querySelector<HTMLElement>("#go")!,
      label: "Folders",
      build(panel) {
        panel.borrow("#folders");
        closeAfter(panel, "[data-folder-id]");
      },
    });
  }

  it("closes after a choice and gives the tree back", () => {
    openFolders();
    expect(document.querySelector(".page-panel #folders")).not.toBeNull();
    press("#folders .open");
    expect(document.querySelector(".page-panel")).toBeNull();
    expect(document.querySelector("#folders")?.parentElement?.id).toBe("page");
  });

  it("leaves the menu open that a row in it opened", () => {
    openFolders();
    const more = document.querySelector<HTMLElement>("#folders .more")!;
    more.addEventListener("click", () => void openPopupMenu({ anchor: more, label: "Folder", items: [{ id: "x", label: "Rename" }] }));
    more.click();
    expect(document.querySelector(".page-panel")).toBeNull();
    expect(document.querySelector(".popup-menu [data-menu-id=x]")).not.toBeNull();
    expect(document.querySelector("#go")?.getAttribute("aria-expanded")).toBe("true");
  });
});
