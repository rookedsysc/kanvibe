// The select remains the form control and focus target. Options are shown inside
// the current dialog's top layer so the menu works in modal and scrolling views.
(() => {
  const menu = document.createElement("div");
  menu.id = "preview-select-options";
  menu.className = "select-menu";
  menu.setAttribute("role", "listbox");
  menu.setAttribute("popover", "manual");
  let owner = null;
  let active = -1;
  let options = [];
  let typed = "";
  let lastTyped = 0;

  function isSingleSelect(element) {
    return element instanceof HTMLSelectElement && !element.multiple &&
      element.size <= 1 && !element.matches(":disabled");
  }

  function dismiss() {
    if (!owner) return;
    owner.setAttribute("aria-expanded", "false");
    owner.removeAttribute("aria-controls");
    owner.removeAttribute("aria-activedescendant");
    owner = null;
    if (menu.hidePopover && menu.matches(":popover-open")) menu.hidePopover();
    menu.remove();
    observer.disconnect();
    typed = "";
  }

  function position() {
    if (!owner) return;
    if (!owner.isConnected || !owner.getClientRects().length) {
      dismiss();
      return;
    }
    const bounds = owner.getBoundingClientRect();
    const inset = 8;
    const gap = 4;
    const viewport = window.visualViewport;
    const left = viewport?.offsetLeft ?? 0;
    const top = viewport?.offsetTop ?? 0;
    const width = viewport?.width ?? document.documentElement.clientWidth;
    const height = viewport?.height ?? window.innerHeight;
    if (bounds.bottom <= top || bounds.top >= top + height ||
        bounds.right <= left || bounds.left >= left + width) {
      dismiss();
      return;
    }
    const below = top + height - bounds.bottom - gap - inset;
    const above = bounds.top - top - gap - inset;
    const menuWidth = Math.min(width - 2 * inset, Math.max(124, bounds.width));
    menu.style.width = menuWidth + "px";
    const upwards = below < Math.min(menu.scrollHeight + 2, 240) && above > below;
    menu.style.maxHeight = Math.min(320, Math.max(44, upwards ? above : below)) + "px";
    menu.style.left = Math.max(left + inset, Math.min(bounds.left, left + width - inset - menuWidth)) + "px";
    menu.style.top = (upwards ? Math.max(top + inset, bounds.top - gap - menu.offsetHeight) : bounds.bottom + gap) + "px";
  }

  const observer = new MutationObserver(() => {
    if (!owner?.isConnected || owner.matches(":disabled") || owner.closest("dialog:not([open])")) dismiss();
  });

  function highlight(index) {
    const current = options[index];
    if (!current || current.matches(":disabled")) return;
    menu.children[active]?.classList.remove("is-active");
    active = index;
    const row = menu.children[index];
    row.classList.add("is-active");
    owner.setAttribute("aria-activedescendant", row.id);
    const top = row.offsetTop;
    if (top < menu.scrollTop) menu.scrollTop = top;
    else if (top + row.offsetHeight > menu.scrollTop + menu.clientHeight) {
      menu.scrollTop = top + row.offsetHeight - menu.clientHeight;
    }
  }

  function open(select) {
    dismiss();
    owner = select;
    active = -1;
    typed = "";
    options = Array.from(select.options).filter(option => !option.hidden);
    if (!options.some(option => !option.matches(":disabled"))) {
      dismiss();
      return;
    }
    menu.replaceChildren(...options.map((option, index) => {
      const row = document.createElement("div");
      row.id = "preview-option-" + index;
      row.dataset.index = index;
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(option.selected));
      row.setAttribute("aria-disabled", String(option.matches(":disabled")));
      row.textContent = option.label;
      return row;
    }));
    const label = select.getAttribute("aria-label") ||
      select.labels?.[0]?.innerText.split("\n")[0] || "옵션";
    menu.setAttribute("aria-label", label);
    (select.closest("dialog[open]") || document.body).append(menu);
    menu.showPopover?.();
    select.setAttribute("aria-haspopup", "listbox");
    select.setAttribute("aria-controls", menu.id);
    select.setAttribute("aria-expanded", "true");
    select.focus({ preventScroll: true });
    position();
    if (!owner) return;
    const selected = options.findIndex(option => option.selected && !option.matches(":disabled"));
    highlight(selected < 0 ? options.findIndex(option => !option.matches(":disabled")) : selected);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true,
      attributeFilter: ["open", "disabled"] });
  }

  function commit(index) {
    const select = owner;
    const option = options[index];
    if (!select || !option || option.matches(":disabled")) return;
    const changed = select.selectedIndex !== option.index;
    select.selectedIndex = option.index;
    dismiss();
    if (changed) {
      select.dispatchEvent(new Event("input", { bubbles: true }));
      select.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }

  function step(start, delta) {
    for (let i = start; i >= 0 && i < options.length; i += delta) {
      if (!options[i].matches(":disabled")) { highlight(i); break; }
    }
  }

  menu.addEventListener("pointermove", event => {
    if (event.pointerType === "touch") return;
    const row = event.target.closest("[data-index]");
    if (row && Number(row.dataset.index) !== active) highlight(Number(row.dataset.index));
  });

  // Cancel the operating system picker on pointer press. Handle the click so
  // dragging/scrolling past a select on a touchscreen doesn't open the menu.
  document.addEventListener("pointerdown", event => {
    const select = event.target;
    if (isSingleSelect(select) && event.button === 0) {
      if (event.pointerType !== "touch") event.preventDefault();
    } else if (owner && !menu.contains(select)) dismiss();
  }, true);
  document.addEventListener("mousedown", event => {
    if (event.button === 0 && (isSingleSelect(event.target) || menu.contains(event.target))) {
      event.preventDefault();
    }
  }, true);
  document.addEventListener("click", event => {
    if (isSingleSelect(event.target)) {
      event.preventDefault();
      event.stopPropagation();
      if (owner === event.target) dismiss();
      else open(event.target);
    } else if (menu.contains(event.target)) {
      event.preventDefault();
      event.stopPropagation();
      const row = event.target.closest("[data-index]");
      if (row) commit(Number(row.dataset.index));
    }
  }, true);

  document.addEventListener("keydown", event => {
    const select = event.target;
    if (!isSingleSelect(select) || event.ctrlKey || event.metaKey) return;
    const key = event.key;
    if (key === "Tab") { dismiss(); return; }
    if (key === "Escape" && !owner) return;
    const printable = key.length === 1 && !event.altKey && key !== " ";
    if (!printable && !["Enter", " ", "ArrowDown", "ArrowUp", "Home", "End", "Escape", "F4"].includes(key)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (key === "Escape" || (owner && (key === "F4" || (key === "ArrowUp" && event.altKey)))) {
      dismiss();
      return;
    }
    if (owner !== select) {
      open(select);
      if (!owner || ["Enter", " ", "ArrowDown", "ArrowUp", "F4"].includes(key)) return;
    }
    if (key === "Enter" || key === " ") commit(active);
    else if (key === "ArrowDown") step(active + 1, 1);
    else if (key === "ArrowUp") step(active - 1, -1);
    else if (key === "Home") step(0, 1);
    else if (key === "End") step(options.length - 1, -1);
    else if (printable) {
      const now = performance.now();
      typed = (now - lastTyped < 700 ? typed : "") + key.toLocaleLowerCase();
      lastTyped = now;
      const first = options.findIndex(option => !option.matches(":disabled") &&
        option.label.toLocaleLowerCase().startsWith(typed));
      if (first !== -1) highlight(first);
    }
  }, true);

  document.addEventListener("focusin", event => {
    if (owner && event.target !== owner && !menu.contains(event.target)) dismiss();
  });
  window.addEventListener("hashchange", dismiss);
  window.addEventListener("blur", dismiss);
  window.addEventListener("resize", position);
  window.visualViewport?.addEventListener("resize", position);
  document.addEventListener("scroll", event => {
    if (owner && event.target !== menu) position();
  }, true);
})();
