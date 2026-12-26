// For the made-up language `x-marked`, which puts ⟦…⟧ around every text that can be translated.

/** Runs in the page: takes the marks off as texts appear, so that scenarios find their words, and
 *  keeps what each text was like. `window.unmarked()` lists what is shown and had no marks. */
function watch() {
  const ATTRIBUTES = ["aria-label", "title", "placeholder", "label", "alt"];
  const marked = /⟦[^⟦⟧]*⟧/g;
  const without = (text) => {
    let next = text;
    for (let last = ""; last !== next; ) [last, next] = [next, next.replace(/⟦([^⟦⟧]*)⟧/g, "$1")];
    return next;
  };
  const texts = new WeakMap();
  const labels = new WeakMap();
  const clean = (value, kept, set) => {
    if (!value?.includes("⟦")) return kept;
    set(without(value));
    return value;
  };
  const text = (node) => texts.set(node, clean(node.nodeValue, texts.get(node), (v) => (node.nodeValue = v)));
  const label = (element, name) => {
    const own = labels.get(element) ?? {};
    own[name] = clean(element.getAttribute(name), own[name], (v) => element.setAttribute(name, v));
    labels.set(element, own);
  };
  const all = function* (root) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let node = root; node; node = walker.nextNode()) yield node;
  };
  const look = (root) => {
    for (const node of all(root)) {
      if (node.nodeType === Node.TEXT_NODE) text(node);
      else if (node.getAttribute) ATTRIBUTES.forEach((name) => node.hasAttribute(name) && label(node, name));
    }
  };
  new MutationObserver((changes) => {
    for (const change of changes) {
      if (change.type === "characterData") text(change.target);
      else if (change.type === "attributes") label(change.target, change.attributeName);
      else change.addedNodes.forEach(look);
    }
  }).observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRIBUTES });

  window.unmarked = () => {
    const found = new Set();
    const add = (now, before) => {
      let rest = before && without(before) === now ? before : now;
      for (let last = ""; last !== rest; ) [last, rest] = [rest, rest.replace(marked, " ")];
      rest = rest.replace(/\s+/g, " ").trim();
      if (/\p{L}{2}/u.test(rest)) found.add(rest);
    };
    for (const node of all(document.body)) {
      if (node.nodeType === Node.TEXT_NODE) {
        if (!node.parentElement?.closest("script, style")) add(node.nodeValue, texts.get(node));
      } else ATTRIBUTES.forEach((name) => node.hasAttribute(name) && add(node.getAttribute(name), labels.get(node)?.[name]));
    }
    return [...found];
  };
}

export const watchMarks = `(${watch})();`;
