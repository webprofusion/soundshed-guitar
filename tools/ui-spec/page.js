// The outline browser's behaviour. tools/ui-spec.mjs puts this in docs/ui-spec/index.html.
(() => {
  const tree = document.getElementById("tree");
  const search = document.getElementById("search");
  const count = document.getElementById("count");
  const crumbs = document.getElementById("crumbs");
  const none = document.getElementById("none");
  const nodes = [...tree.querySelectorAll(".node")];

  const parentOf = (node) => node.parentElement.closest(".node");
  const titleOf = (node) => node.querySelector(":scope > .row > .title").textContent;
  const levelOf = (node) => Number(/\bl(\d)\b/.exec(node.className)[1]);
  const isOpen = (node) => node.getAttribute("aria-expanded") === "true";
  const setOpen = (node, open) => {
    if (node.hasAttribute("aria-expanded")) { node.setAttribute("aria-expanded", String(open)); }
  };
  const openParents = (node) => {
    for (let up = parentOf(node); up; up = parentOf(up)) { setOpen(up, true); }
  };

  // An entry's own words: its row and fields, not its children's.
  const ownParts = (node) => [
    node.querySelector(":scope > .row > .title"),
    node.querySelector(":scope > .row > .summary"),
    node.querySelector(":scope > .body > dl"),
  ].filter(Boolean);
  const ownText = new Map(nodes.map((node) => [node, ownParts(node).map((part) => part.textContent).join(" ").toLowerCase()]));

  let current = null;
  function setCurrent(node, takeFocus = true) {
    current?.classList.remove("current");
    if (current) { current.tabIndex = -1; }
    current = node;
    node.classList.add("current");
    node.tabIndex = 0;
    if (takeFocus) {
      node.focus({ preventScroll: true });
      node.querySelector(":scope > .row").scrollIntoView({ block: "nearest" });
    }
  }

  // Focus: show one entry on its own, with its path above.
  function showOnly(node) {
    nodes.forEach((each) => each.classList.remove("within", "path"));
    tree.classList.toggle("focused", Boolean(node));
    crumbs.hidden = !node;
    crumbs.replaceChildren();
    if (!node) { return; }
    const path = [];
    for (let up = parentOf(node); up; up = parentOf(up)) { path.unshift(up); up.classList.add("path"); }
    [node, ...node.querySelectorAll(".node")].forEach((each) => each.classList.add("within"));
    setOpen(node, true);
    const link = (text, target) => {
      const anchor = document.createElement("a");
      anchor.href = "#";
      anchor.textContent = text;
      anchor.addEventListener("click", (event) => { event.preventDefault(); showOnly(target); setCurrent(target ?? node); });
      return anchor;
    };
    crumbs.append(link("All areas", null), ...path.map((each) => link(titleOf(each), each)));
  }

  // Search: every word must be in the entry or in the titles above it, with one at least in the entry itself.
  let openBefore = null;
  function clearMarks() {
    tree.querySelectorAll("mark").forEach((mark) => {
      const parent = mark.parentNode;
      mark.replaceWith(mark.textContent);
      parent.normalize();
    });
  }
  function markWords(node, words) {
    const pattern = new RegExp(words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|"), "gi");
    for (const part of ownParts(node)) {
      const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
      const texts = [];
      while (walker.nextNode()) { texts.push(walker.currentNode); }
      for (const text of texts) {
        const pieces = [];
        let last = 0;
        for (const match of text.data.matchAll(pattern)) {
          const mark = document.createElement("mark");
          mark.textContent = match[0];
          pieces.push(text.data.slice(last, match.index), mark);
          last = match.index + match[0].length;
        }
        if (pieces.length) { text.replaceWith(...pieces, text.data.slice(last)); }
      }
    }
  }
  function runSearch() {
    const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    clearMarks();
    nodes.forEach((node) => node.classList.remove("hit", "above", "under"));
    tree.classList.toggle("searching", words.length > 0);
    if (!words.length) {
      if (openBefore) { nodes.forEach((node) => setOpen(node, openBefore.has(node))); }
      openBefore = null;
      count.textContent = "";
      none.hidden = true;
      return;
    }
    openBefore ??= new Set(nodes.filter(isOpen));
    showOnly(null);
    const titlesAbove = new Map();
    let hits = 0;
    for (const node of nodes) {
      const parent = parentOf(node);
      const above = parent ? titlesAbove.get(parent) : "";
      titlesAbove.set(node, `${above} ${titleOf(node).toLowerCase()}`);
      const own = ownText.get(node);
      const hit = words.some((word) => own.includes(word)) && words.every((word) => own.includes(word) || above.includes(word));
      setOpen(node, false);
      if (!hit) { continue; }
      hits += 1;
      node.classList.add("hit");
      node.querySelectorAll(".node").forEach((each) => each.classList.add("under"));
      for (let up = parent; up; up = parentOf(up)) { up.classList.add("above"); setOpen(up, true); }
      if (words.length > 1 || words[0].length > 1) { markWords(node, words); }
      const inFields = node.querySelector(":scope > .body > dl");
      if (inFields && words.some((word) => inFields.textContent.toLowerCase().includes(word))) { setOpen(node, true); }
    }
    count.textContent = `${hits} ${hits === 1 ? "entry" : "entries"}`;
    none.hidden = hits > 0;
    scrollTo(0, 0);
  }
  let searchTimer = 0;
  search.addEventListener("input", () => { clearTimeout(searchTimer); searchTimer = setTimeout(runSearch, 150); });
  search.addEventListener("keydown", (event) => {
    if (event.key === "Escape") { search.value = ""; runSearch(); }
    if (event.key === "ArrowDown" || event.key === "Enter") {
      const first = nodes.find((node) => node.classList.contains("hit")) ?? visible()[0];
      if (first) { event.preventDefault(); setCurrent(first); }
    }
  });

  const visible = () => nodes.filter((node) => node.querySelector(":scope > .row").offsetParent !== null);

  tree.addEventListener("click", (event) => {
    const row = event.target.closest(".row");
    if (!row || event.target.closest("a")) { return; }
    const node = row.parentElement;
    if (event.target.closest(".focus")) { search.value = ""; runSearch(); showOnly(node); setCurrent(node); return; }
    if (String(getSelection())) { return; }
    setOpen(node, !isOpen(node));
    setCurrent(node);
    history.replaceState(null, "", `#${node.id}`);
  });

  document.addEventListener("keydown", (event) => {
    if (event.target === search || event.ctrlKey || event.metaKey || event.altKey) { return; }
    if (event.key === "/") { event.preventDefault(); search.focus(); search.select(); return; }
    if (event.key === "Escape") { showOnly(null); if (current) { setCurrent(current); } return; }
    const node = event.target.closest?.(".node");
    if (!node || event.target !== node) { return; }
    const shown = visible();
    const index = shown.indexOf(node);
    const moves = {
      ArrowDown: () => shown[index + 1],
      ArrowUp: () => shown[index - 1],
      Home: () => shown[0],
      End: () => shown.at(-1),
      ArrowRight: () => {
        if (node.getAttribute("aria-expanded") === "false") { setOpen(node, true); return node; }
        return node.querySelector(".node");
      },
      ArrowLeft: () => {
        if (isOpen(node)) { setOpen(node, false); return node; }
        return parentOf(node);
      },
      Enter: () => { setOpen(node, !isOpen(node)); return node; },
      " ": () => { setOpen(node, !isOpen(node)); return node; },
      f: () => { showOnly(node); return node; },
    };
    const move = moves[event.key];
    if (!move) { return; }
    event.preventDefault();
    const next = move();
    if (next) { setCurrent(next); }
  });

  document.querySelector(".levels").addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (!button) { return; }
    const level = Number(button.dataset.level);
    nodes.forEach((node) => setOpen(node, levelOf(node) <= level));
  });

  function goToHash() {
    const node = document.getElementById(decodeURIComponent(location.hash.slice(1)));
    if (!node?.classList.contains("node")) { return; }
    search.value = "";
    runSearch();
    showOnly(null);
    openParents(node);
    setOpen(node, true);
    setCurrent(node);
    node.querySelector(":scope > .row").scrollIntoView({ block: "center" });
  }
  window.addEventListener("hashchange", goToHash);

  setCurrent(nodes[0], false);
  goToHash();
})();
