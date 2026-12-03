(() => {
  const apple = /Mac|iPhone|iPad/.test(navigator.platform);
  const keys = apple ? "⌘B" : "Ctrl+B";
  const tip = document.createElement("div");
  tip.className = "sidebar-tip";
  tip.id = "sidebar-control-tip";
  tip.setAttribute("popover", "manual");
  tip.setAttribute("role", "tooltip");
  let owner;

  function button(attrs, extraClass = "") {
    const label = /aria-expanded="true"/.test(attrs) ? "사이드바 닫기" : "사이드바 열기";
    return `<button type="button" class="sidebar-control ${extraClass}" ${attrs} aria-label="${label}" aria-keyshortcuts="${
      apple ? "Meta" : "Control"
    }+B"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2.4"/><path d="M9 4v16"/></svg></button>`;
  }
  function hide() {
    owner?.removeAttribute("aria-describedby");
    owner = null;
    tip.remove();
  }
  function show(el) {
    if (owner === el) return;
    hide();
    owner = el;
    tip.innerHTML = `<span>${el.getAttribute("aria-label")}</span><kbd>${keys}</kbd>`;
    el.setAttribute("aria-describedby", tip.id);
    document.body.append(tip);
    tip.showPopover?.();
    const bounds = el.getBoundingClientRect();
    const left = bounds.right + 8;
    tip.style.left = Math.min(innerWidth - tip.offsetWidth - 6, left) + "px";
    tip.style.top =
      (left + tip.offsetWidth <= innerWidth - 6
        ? bounds.y + (bounds.height - tip.offsetHeight) / 2
        : bounds.bottom + 4) + "px";
  }
  document.addEventListener("pointerover", (e) => {
    const el = e.target.closest(".sidebar-control");
    if (el && e.pointerType !== "touch") show(el);
  });
  document.addEventListener("focusin", (e) => {
    if (e.target.matches(".sidebar-control:focus-visible")) show(e.target);
  });
  for (const name of ["pointerout", "focusout"]) {
    document.addEventListener(name, (e) => {
      if (owner?.contains(e.target) && !owner.contains(e.relatedTarget)) hide();
    });
  }
  document.addEventListener("click", hide, true);
  window.addEventListener("resize", hide);
  window.addEventListener("hashchange", hide);
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      hide();
      return;
    }
    if (
      e.defaultPrevented || e.altKey || e.shiftKey || !(apple ? e.metaKey : e.ctrlKey) ||
      e.key.toLowerCase() !== "b" || e.isComposing || document.querySelector("dialog[open]") ||
      e.target.closest?.("input,textarea,select,[contenteditable]:not([contenteditable=false])")
    ) return;
    const el = [...document.querySelectorAll(".sidebar-control")].find((el) =>
      el.offsetWidth && !el.closest("[inert]")
    );
    if (el) {
      e.preventDefault();
      if (!e.repeat) el.click();
    }
  });
  window.SidebarToggle = { button };
})();
