"use strict";

const SessionCanvas = (() => {
  const cameras = new Map();
  const gestures = new WeakMap();
  const home = () => ({ x: 12, y: 8, scale: 1 });
  const maxScale = 4;
  const fitIcon =
    '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M9 4H4v5m11-5h5v5M4 15v5h5m11-5v5h-5M8 9h8v6H8z"/></svg>';
  const minusIcon =
    '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M5 12h14"/></svg>';

  function camera(key) {
    if (!cameras.has(key)) cameras.set(key, home());
    return cameras.get(key);
  }
  function percent(state) {
    return Math.round(state.scale * 100) + "%";
  }
  function style(state) {
    return `--camera-x:${state.x}px;--camera-y:${state.y}px;--camera-scale:${state.scale};`;
  }
  function button(action, label, contents, disabled = false) {
    return `<button type="button" data-camera-action="${action}" aria-label="${esc(label)}" title="${esc(label)}"${disabled ? " disabled" : ""}>${contents}</button>`;
  }
  function render(key, graph, empty) {
    const firstView = !cameras.has(key);
    const state = camera(key);
    if (firstView && graph && matchMedia("(max-width: 760px)").matches) {
      // The first live pane is the useful starting point on a narrow screen.
      queueMicrotask(() => {
        const canvas = document.querySelector(
          `.sbCanvas[data-camera="${CSS.escape(key)}"]`,
        );
        if (canvas) action(canvas, "reset");
      });
    }
    const help = "canvas-help-" + encodeURIComponent(key);
    return `<div class="sbAtlas" data-sb-key="atlas">
      <div class="sbCanvas" data-sb-key="viewport" data-camera="${esc(key)}" style="${style(state)}" role="region" tabindex="0" aria-label="세션 그래프 캔버스" aria-describedby="${esc(help)}">
        ${graph || `<p class="sbEmpty" data-sb-key="empty">${esc(empty)}</p>`}
      </div>
      <div class="sbCameraBar" data-sb-key="camera-bar">
        <span class="sbGestureHint" aria-hidden="true"><span>드래그로 이동</span><i>·</i><span class="sbWheelHint">휠로 확대·축소</span><span class="sbPinchHint">두 손가락으로 확대·축소</span></span>
        <span class="sbCameraHelp" id="${esc(help)}">드래그 또는 방향키로 이동합니다. 휠, 핀치 또는 더하기와 빼기 키로 확대하거나 축소합니다. Home 키로 전체를 맞추고 0 키로 초기 위치와 배율을 복원합니다. Tab 키로 그래프의 작업과 세션을 탐색합니다.</span>
        <div class="sbCameraActions" role="group" aria-label="캔버스 배율">
          ${button("out", "축소 (−)", minusIcon)}
          ${button("reset", "초기 위치와 100% 배율 복원 (0)", percent(state))}
          ${button("in", "확대 (+)", icon("plus", 16))}
          ${button("fit", "그래프 전체 맞춤 (Home)", fitIcon, !graph)}
        </div>
      </div></div>`;
  }
  function paint(canvas) {
    const state = camera(canvas.dataset.camera);
    canvas.setAttribute("style", style(state));
    const reset = canvas.parentElement.querySelector(
      '[data-camera-action="reset"]',
    );
    if (reset.textContent !== percent(state))
      reset.textContent = percent(state);
  }
  function fitScale(canvas, tree) {
    return Math.min(
      (canvas.clientWidth - 24) / tree.offsetWidth,
      (canvas.clientHeight - 24) / tree.offsetHeight,
    );
  }
  function zoom(canvas, scale, anchor, destination = anchor) {
    const state = camera(canvas.dataset.camera);
    const tree = canvas.querySelector(".sbTree");
    const minScale = tree ? Math.min(0.12, fitScale(canvas, tree)) : 0.12;
    const next = Math.min(maxScale, Math.max(minScale, scale));
    const ratio = next / state.scale;
    state.x = destination.x - (anchor.x - state.x) * ratio;
    state.y = destination.y - (anchor.y - state.y) * ratio;
    state.scale = next;
    paint(canvas);
  }
  function pan(canvas, dx, dy) {
    const state = camera(canvas.dataset.camera);
    state.x += dx;
    state.y += dy;
    paint(canvas);
  }
  function action(canvas, name) {
    const state = camera(canvas.dataset.camera);
    const center = { x: canvas.clientWidth / 2, y: canvas.clientHeight / 2 };
    if (name === "fit") {
      const tree = canvas.querySelector(".sbTree");
      if (!tree) return;
      state.scale = Math.min(1, fitScale(canvas, tree));
      state.x = center.x - (tree.offsetWidth * state.scale) / 2;
      state.y = center.y - (tree.offsetHeight * state.scale) / 2;
    } else if (name === "reset") {
      const origin = home();
      if (
        canvas.clientWidth < 500 &&
        matchMedia("(max-width: 760px)").matches
      ) {
        const tree = canvas.querySelector(".sbTree");
        const pane = [...canvas.querySelectorAll(".sbPane")].find(
          (el) => el.offsetWidth,
        );
        if (pane)
          origin.x -=
            (pane.getBoundingClientRect().left -
              tree.getBoundingClientRect().left) /
            state.scale;
      }
      Object.assign(state, origin);
    } else {
      zoom(canvas, state.scale * (name === "in" ? 1.25 : 0.8), center);
      return;
    }
    paint(canvas);
  }
  function local(canvas, e) {
    const rect = canvas.getBoundingClientRect();
    return {
      x: e.clientX - rect.left - canvas.clientLeft,
      y: e.clientY - rect.top - canvas.clientTop,
    };
  }
  function midpoint(a, b) {
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  }
  const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);

  // Each pointer keeps its previous position so a pinch can translate and scale together.
  function gesturesOf(canvas) {
    if (!gestures.has(canvas))
      gestures.set(canvas, { points: new Map(), moved: false });
    return gestures.get(canvas);
  }
  document.addEventListener("pointerdown", (e) => {
    const canvas = e.target.closest(".sbCanvas");
    if (!canvas || e.button !== 0 || e.altKey) return;
    const gesture = gesturesOf(canvas);
    if (!gesture.points.size) gesture.moved = false;
    const control = e.target.closest(
      "[data-camera-no-pan], a, button, input, select, textarea, summary",
    );
    if (
      e.pointerType !== "touch" &&
      (control || e.target.closest(".sbOutput, .sbChatPreview"))
    )
      return;
    const point = local(canvas, e);
    gesture.points.set(e.pointerId, {
      at: point,
      start: point,
      reserved: !!control,
    });
    if (gesture.points.size > 1) {
      gesture.moved = true;
      for (const [id, tracked] of gesture.points) {
        tracked.reserved = false;
        canvas.setPointerCapture(id);
      }
    } else if (!control) canvas.setPointerCapture(e.pointerId);
  });
  document.addEventListener("pointermove", (e) => {
    const canvas = e.target.closest?.(".sbCanvas");
    const gesture = canvas && gestures.get(canvas);
    const point = gesture?.points.get(e.pointerId);
    if (!point || point.reserved) return;
    const next = local(canvas, e);
    if (!gesture.moved && distance(point.start, next) < 5) return;
    gesture.moved = true;
    canvas.classList.add("sbDragging");
    const other = [...gesture.points.values()].find((other) => other !== point);
    if (other) {
      const ratio =
        distance(next, other.at) / Math.max(1, distance(point.at, other.at));
      zoom(
        canvas,
        camera(canvas.dataset.camera).scale * ratio,
        midpoint(point.at, other.at),
        midpoint(next, other.at),
      );
    } else {
      pan(canvas, next.x - point.at.x, next.y - point.at.y);
    }
    point.at = next;
  });
  function endPointer(e) {
    const canvas = e.target.closest?.(".sbCanvas");
    if (
      e.type === "lostpointercapture" &&
      canvas?.hasPointerCapture(e.pointerId)
    )
      return;
    const gesture = canvas && gestures.get(canvas);
    if (!gesture?.points.delete(e.pointerId)) return;
    if (!gesture.points.size) canvas.classList.remove("sbDragging");
  }
  document.addEventListener("pointerup", endPointer);
  document.addEventListener("pointercancel", endPointer);
  document.addEventListener("lostpointercapture", endPointer);
  document.addEventListener("dragstart", (e) => {
    if (
      e.target.closest?.(".sbCanvas") &&
      !e.target.closest("[data-camera-no-pan], a, .sbOutput, .sbChatPreview") &&
      !e.altKey
    )
      e.preventDefault();
  });
  document.addEventListener(
    "click",
    (e) => {
      const canvas = e.target.closest?.(".sbCanvas");
      if (canvas && e.detail && gestures.get(canvas)?.moved) {
        e.preventDefault();
        e.stopImmediatePropagation();
        return;
      }
      const control = e.target.closest?.("[data-camera-action]");
      if (control)
        action(
          control.closest(".sbAtlas").querySelector(".sbCanvas"),
          control.dataset.cameraAction,
        );
    },
    true,
  );
  document.addEventListener(
    "wheel",
    (e) => {
      const canvas = e.target.closest?.(".sbCanvas");
      if (!canvas || (e.target.closest("[data-camera-no-pan]") && !e.ctrlKey))
        return;
      e.preventDefault();
      const unit =
        e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? canvas.clientHeight : 1;
      if (
        e.shiftKey ||
        (!e.ctrlKey && Math.abs(e.deltaX) > Math.abs(e.deltaY))
      ) {
        pan(
          canvas,
          -(e.deltaX || e.deltaY) * unit,
          e.shiftKey ? 0 : -e.deltaY * unit,
        );
      } else {
        const exponent = Math.max(
          -1,
          Math.min(1, -e.deltaY * unit * (e.ctrlKey ? 0.008 : 0.002)),
        );
        zoom(
          canvas,
          camera(canvas.dataset.camera).scale * Math.exp(exponent),
          local(canvas, e),
        );
      }
    },
    { passive: false },
  );

  let tabNavigation = false;
  document.addEventListener(
    "pointerdown",
    () => {
      tabNavigation = false;
    },
    true,
  );
  document.addEventListener(
    "keydown",
    (e) => {
      tabNavigation = e.key === "Tab";
      const canvas = e.target.closest?.(".sbCanvas");
      if (
        !canvas ||
        e.ctrlKey ||
        e.altKey ||
        e.metaKey ||
        e.defaultPrevented ||
        e.target.closest("[data-camera-no-pan]")
      )
        return;
      const step = e.shiftKey ? 180 : 55;
      switch (e.key) {
        case "ArrowLeft":
          pan(canvas, step, 0);
          break;
        case "ArrowRight":
          pan(canvas, -step, 0);
          break;
        case "ArrowUp":
          pan(canvas, 0, step);
          break;
        case "ArrowDown":
          pan(canvas, 0, -step);
          break;
        case "+":
        case "=":
          action(canvas, "in");
          break;
        case "-":
          action(canvas, "out");
          break;
        case "0":
          action(canvas, "reset");
          break;
        case "Home":
          action(canvas, "fit");
          break;
        default:
          return;
      }
      e.preventDefault();
      e.stopPropagation();
    },
    true,
  );
  document.addEventListener("focusin", (e) => {
    const canvas = e.target.closest?.(".sbCanvas");
    if (!tabNavigation || !canvas || e.target === canvas) return;
    tabNavigation = false;
    const box = canvas.getBoundingClientRect(),
      node = e.target.getBoundingClientRect();
    const offset = (start, end, min, max) =>
      start < min ? min - start : end > max ? max - end : 0;
    const dx = offset(node.left, node.right, box.left + 8, box.right - 8);
    const dy = offset(node.top, node.bottom, box.top + 8, box.bottom - 8);
    if (dx || dy) pan(canvas, dx, dy);
  });
  return { render };
})();
