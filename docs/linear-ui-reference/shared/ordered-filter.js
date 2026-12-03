// An empty selection means “all”. Removing and re-adding a value moves it to the end.
(() => {
  const escape = (value) =>
    String(value).replace(
      /[&<>"']/g,
      (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]),
    );
  function toggle(selected, value) {
    if (!value) return [];
    return selected.includes(value) ? selected.filter((item) => item !== value) : [...selected, value];
  }
  function summary({ options, selected, allLabel }) {
    const labels = selected.map((value) => options.find(([key]) => key === value)?.[1]).filter(Boolean);
    return labels.length
      ? labels[0] + (labels.length > 1 ? " 외 " + (labels.length - 1) + "개" : "")
      : allLabel;
  }
  function picker({ id, label, allLabel, options, selected = [] }) {
    const data = { label, allLabel, options, selected };
    return `<button type="button" class="ordered-filter" data-ordered-filter="${
      escape(id)
    }" data-filter-config="${
      escape(JSON.stringify(data))
    }" aria-haspopup="listbox" aria-expanded="false" aria-label="${
      escape(label + ", " + summary(data))
    }"><span>${
      escape(summary(data))
    }</span><svg aria-hidden="true" viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5"><path d="m4 6 4 4 4-4"/></svg></button>`;
  }
  const menu = document.createElement("div");
  menu.id = "ordered-filter-options";
  menu.className = "select-menu ordered-options";
  menu.setAttribute("popover", "manual");
  menu.setAttribute("role", "listbox");
  menu.setAttribute("aria-multiselectable", "true");
  let owner, data;

  function close(restore = false) {
    if (!owner) return;
    const trigger = owner;
    owner = null;
    trigger.setAttribute("aria-expanded", "false");
    trigger.removeAttribute("aria-controls");
    menu.remove();
    if (restore && trigger.isConnected) trigger.focus({ preventScroll: true });
  }
  function position() {
    if (!owner) return;
    if (!owner.isConnected || !owner.getClientRects().length) return close();
    const r = owner.getBoundingClientRect();
    const vp = window.visualViewport;
    const w = vp?.width ?? innerWidth, h = vp?.height ?? innerHeight;
    const x = vp?.offsetLeft ?? 0, y = vp?.offsetTop ?? 0;
    if (r.bottom <= y || r.top >= y + h) return close();
    const above = r.top - y - 12, below = h + y - r.bottom - 12;
    const lift = below < Math.min(menu.scrollHeight, 255) && above > below;
    const mw = Math.min(w - 16, Math.max(182, r.width));
    menu.style.width = mw + "px";
    menu.style.maxHeight = Math.min(320, Math.max(44, lift ? above : below)) + "px";
    menu.style.left = Math.max(x + 8, Math.min(r.x, x + w - 8 - mw)) + "px";
    menu.style.top = (lift ? r.top - menu.offsetHeight - 4 : r.bottom + 4) + "px";
  }
  function open(trigger, focusValue) {
    close();
    owner = trigger;
    data = JSON.parse(trigger.dataset.filterConfig);
    menu.setAttribute("aria-label", data.label);
    const rows = [["", data.allLabel], ...data.options];
    menu.innerHTML = rows.map(([value, label]) => {
      const rank = data.selected.indexOf(value);
      const chosen = value === "" ? !data.selected.length : rank >= 0;
      return `<button type="button" role="option" tabindex="-1" aria-selected="${chosen}" data-filter-value="${
        escape(value)
      }"><span>${escape(label)}</span>${
        chosen
          ? '<span class="filter-rank" aria-hidden="true">' + (rank < 0 ? "✓" : rank + 1) + "</span>"
          : ""
      }</button>`;
    }).join("");
    (trigger.closest("dialog[open]") || document.body).append(menu);
    menu.showPopover?.();
    trigger.setAttribute("aria-expanded", "true");
    trigger.setAttribute("aria-controls", menu.id);
    position();
    const wanted = focusValue ?? data.selected[0] ?? "";
    (menu.querySelector(`[data-filter-value="${CSS.escape(wanted)}"]`) || menu.firstElementChild)?.focus({
      preventScroll: true,
    });
    menu.querySelector(":focus")?.scrollIntoView({ block: "nearest" });
  }
  document.addEventListener("click", (e) => {
    const trigger = e.target.closest("[data-ordered-filter]");
    if (trigger) {
      e.preventDefault();
      e.stopPropagation();
      if (owner === trigger) close(true);
      else open(trigger);
      return;
    }
    const option = e.target.closest("[data-filter-value]");
    if (!owner || !menu.contains(option)) return;
    e.preventDefault();
    e.stopPropagation();
    const value = option.dataset.filterValue, id = owner.dataset.orderedFilter;
    const parent = owner.closest("dialog") || document;
    const values = toggle(data.selected, value);
    data.selected = values;
    owner.dataset.filterConfig = JSON.stringify(data);
    owner.firstElementChild.textContent = summary(data);
    owner.setAttribute("aria-label", data.label + ", " + summary(data));
    owner.dispatchEvent(
      new CustomEvent("ordered-filter-change", { bubbles: true, detail: { id, values: [...values] } }),
    );
    const fresh = parent.querySelector(`[data-ordered-filter="${CSS.escape(id)}"]`);
    if (fresh && fresh.getClientRects().length) open(fresh, value);
    else close();
  }, true);
  document.addEventListener("keydown", (e) => {
    if (!owner && e.target.matches("[data-ordered-filter]") && ["ArrowDown", "ArrowUp"].includes(e.key)) {
      e.preventDefault();
      e.stopPropagation();
      open(e.target);
      return;
    }
    if (!owner || !menu.contains(e.target)) return;
    const rows = [...menu.children], current = rows.indexOf(e.target);
    if (e.key === "Tab") {
      close(true);
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopImmediatePropagation();
      close(true);
      return;
    }
    const next = {
      ArrowDown: (current + 1) % rows.length,
      ArrowUp: (current + rows.length - 1) % rows.length,
      Home: 0,
      End: rows.length - 1,
    }[e.key];
    if (next !== undefined) {
      e.preventDefault();
      e.stopImmediatePropagation();
      rows[next].focus();
    } else if (["Enter", " "].includes(e.key)) e.stopPropagation();
  }, true);
  document.addEventListener("pointerdown", (e) => {
    if (owner && !menu.contains(e.target) && !owner.contains(e.target)) close();
  }, true);
  document.addEventListener("focusin", (e) => {
    if (owner && e.target !== owner && !menu.contains(e.target)) close();
  });
  document.addEventListener("scroll", (e) => {
    if (owner && e.target !== menu) position();
  }, true);
  document.addEventListener("close", () => {
    if (owner && (!owner.isConnected || owner.closest("dialog:not([open])"))) close();
  }, true);
  window.addEventListener("resize", position);
  window.visualViewport?.addEventListener("resize", position);
  window.addEventListener("hashchange", () => {
    if (owner && !owner.isConnected) close();
  });
  window.OrderedFilter = { toggle, picker };
})();
