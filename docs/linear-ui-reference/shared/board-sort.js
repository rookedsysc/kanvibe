// Field order, missing-value placement and the updated-time tie breaker follow
// kanvibe-domain/board_sort.rs and kanvibe-app/views/board/task_filters.rs.
(() => {
  const taskFields = {
    priority: ["우선순위", "높은 순", "낮은 순"],
    createdAt: ["생성일", "오래된 순", "최신순"],
    updatedAt: ["수정일", "오래된 순", "최신순"],
    title: ["제목", "가나다순", "역순"],
    project: ["프로젝트", "가나다순", "역순"],
  };
  // Field metadata is [label, ascending label, descending label, optional initial direction].
  const editors = new Map();
  function define(
    name,
    { fields, fallback, defaultHint, compareText = new Intl.Collator("ko").compare, compareTies },
  ) {
    function normalize(keys) {
      const result = [];
      for (const key of Array.isArray(keys) ? keys : []) {
        if (!key || !Object.hasOwn(fields, key.field)) continue;
        if (!result.some(({ field }) => field === key.field)) {
          result.push({ field: key.field, direction: key.direction === "desc" ? "desc" : "asc" });
        }
      }
      return result;
    }

    function order(tasks, keys, valueOf) {
      const rankedKeys = normalize(keys);
      if (!rankedKeys.some(({ field }) => field === fallback.field)) rankedKeys.push(fallback);
      return [...tasks].sort((left, right) => {
        for (const { field, direction } of rankedKeys) {
          const a = valueOf(left, field);
          const b = valueOf(right, field);
          if (a == null || b == null) {
            if (a == null && b == null) continue;
            return a == null ? 1 : -1;
          }
          const difference = typeof a === "number" && typeof b === "number"
            ? a - b
            : compareText(String(a), String(b));
          if (difference) return direction === "desc" ? -difference : difference;
        }
        return compareTies ? compareTies(left, right) : 0;
      });
    }

    function editorRows(keys) {
      const unselected = Object.keys(fields).filter((field) => !keys.some((key) => key.field === field));
      const rows = keys.map(({ field, direction }, index) => {
        const [name, asc, desc] = fields[field];
        return `<li data-sort-field="${field}">
        <span class="sort-rank" aria-hidden="true">${index + 1}</span>
        <span class="sort-name">${name}</span>
        <select aria-label="${name} 정렬 방향" data-sort-direction>
          <option value="asc" ${direction === "asc" ? "selected" : ""}>${asc}</option>
          <option value="desc" ${direction === "desc" ? "selected" : ""}>${desc}</option>
        </select>
        <div class="sort-actions">
          <button type="button" data-sort-move="-1" aria-label="${name} 순서 올리기" title="순서 올리기" ${
          index === 0 ? "disabled" : ""
        }>↑</button>
          <button type="button" data-sort-move="1" aria-label="${name} 순서 내리기" title="순서 내리기" ${
          index === keys.length - 1 ? "disabled" : ""
        }>↓</button>
          <button type="button" data-sort-remove aria-label="${name} 기준 삭제" title="기준 삭제">×</button>
        </div>
      </li>`;
      });
      const add = unselected.length
        ? `<select data-sort-add aria-label="정렬 기준 추가">
      <option value="" selected disabled>＋ 기준 추가</option>
      ${unselected.map((field) => `<option value="${field}">${fields[field][0]}</option>`).join("")}
    </select>`
        : "";
      return `<p class="sort-hint">${
        keys.length ? "위에서부터 적용하며, 값이 같으면 다음 기준으로 정렬합니다." : defaultHint
      }</p>
      <ol class="sort-rules" aria-label="정렬 우선순위">${rows.join("")}</ol>
      <div class="sort-footer">${add}${
        keys.length ? '<button type="button" data-sort-reset>기본 순서로</button>' : ""
      }</div>`;
    }

    function editor(keys) {
      return `<div class="sort-editor" data-sort-editor="${name}">${editorRows(normalize(keys))}</div>`;
    }

    editors.set(name, { editorRows, fields });
    return { normalize, order, editor, read };
  }

  function read(container) {
    return Array.from(container.querySelectorAll("[data-sort-field]"), (row) => ({
      field: row.dataset.sortField,
      direction: row.querySelector("[data-sort-direction]").value,
    }));
  }

  document.addEventListener("change", (event) => {
    const select = event.target.closest("[data-sort-add]");
    if (!select?.value) return;
    const container = select.closest("[data-sort-editor]");
    const keys = read(container);
    const model = editors.get(container.dataset.sortEditor);
    if (
      !model || !Object.hasOwn(model.fields, select.value) ||
      keys.some((key) => key.field === select.value)
    ) return;
    keys.push({ field: select.value, direction: model.fields[select.value][3] || "asc" });
    container.innerHTML = model.editorRows(keys);
    container.querySelector("[data-sort-field]:last-child select")?.focus();
  });

  document.addEventListener("click", (event) => {
    const button = event.target.closest("[data-sort-editor] button");
    if (!button || button.disabled) return;
    const container = button.closest("[data-sort-editor]");
    const keys = read(container);
    const row = button.closest("[data-sort-field]");
    let focusSelector = "[data-sort-add]";
    if (button.hasAttribute("data-sort-reset")) {
      keys.length = 0;
    } else if (row) {
      const index = keys.findIndex(({ field }) => field === row.dataset.sortField);
      if (button.hasAttribute("data-sort-remove")) {
        keys.splice(index, 1);
      } else {
        const next = index + Number(button.dataset.sortMove);
        if (next < 0 || next >= keys.length) return;
        [keys[index], keys[next]] = [keys[next], keys[index]];
        focusSelector = `[data-sort-field="${row.dataset.sortField}"] select`;
      }
    }
    container.innerHTML = editors.get(container.dataset.sortEditor).editorRows(keys);
    container.querySelector(focusSelector)?.focus();
  });
  window.BoardSort = {
    ...define("board", {
      fields: taskFields,
      fallback: { field: "updatedAt", direction: "desc" },
      defaultHint: "기본 순서는 최근 수정순입니다.",
    }),
    define,
  };
})();
