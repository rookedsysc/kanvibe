"use strict";

// Linear's live panes and read-only session history use this same renderer.
const LinearChat = (() => {
  const logos = {
    Codex: "codex-color.svg",
    Claude: "claude-color.svg",
    Gemini: "gemini-color.svg",
    OpenCode: "opencode.svg",
  };
  const statuses = {
    completed: ["완료", "check"],
    failed: ["실패", "x"],
    running: ["실행 중", "clock"],
    canceled: ["취소", "x"],
    unknown: ["기록", "clock"],
  };
  const expanded = new Map();
  const time = new Intl.DateTimeFormat("ko-KR", {
    hour: "2-digit",
    minute: "2-digit",
  });
  function valueText(value) {
    if (typeof value === "string") return value;
    return JSON.stringify(value, null, 2) ?? "";
  }
  function searchText(message) {
    const call = message.toolCall;
    return call
      ? [
          message.text,
          call.name,
          call.summary,
          valueText(call.args),
          valueText(call.output),
          statuses[call.status]?.[0],
        ].join(" ")
      : message.text;
  }
  function logo(name) {
    return Object.hasOwn(logos, name)
      ? `<img alt="" width="18" height="18" src="../shared/providers/${logos[name]}">`
      : icon("chat", 16);
  }
  function toolCall(message) {
    if (message.toolCall && typeof message.toolCall === "object")
      return message.toolCall;
    const text = String(message.text || "");
    return {
      name: "도구 실행",
      summary: text.split("\n")[0].replaceAll("`", ""),
      status: "unknown",
      output: text,
      markdown: true,
    };
  }
  function keyFor(task, message, group) {
    const id = message.toolCall?.id || task.messages.indexOf(message);
    return [
      task.id,
      message.historySession || "",
      group ? "group" : "call",
      id,
    ].join("/");
  }
  function detailsAttrs(key, defaultOpen) {
    const show = expanded.has(key) ? expanded.get(key) : defaultOpen;
    return `data-chat-detail="${esc(key)}"${show ? " open" : ""}`;
  }
  function statusInfo(status) {
    return Object.hasOwn(statuses, status)
      ? statuses[status]
      : statuses.unknown;
  }
  function toolRow(task, message) {
    const call = toolCall(message),
      [label, symbol] = statusInfo(call.status);
    const status = Object.hasOwn(statuses, call.status)
      ? call.status
      : "unknown";
    const args = call.args == null ? "" : valueText(call.args);
    const output = call.output ?? message.text;
    const result =
      output == null || output === ""
        ? '<span class="lc-no-output">기록된 결과 없음</span>'
        : call.markdown
          ? PaneDesk.messageHTML(valueText(output))
          : `<pre>${esc(valueText(output))}</pre>`;
    return `<details class="lc-tool" ${detailsAttrs(keyFor(task, message, false), false)}><summary>
      <span class="lc-tool-label"><code>${esc(call.name || "도구 실행")}</code><span class="lc-action-label">${esc(call.summary)}</span></span>
      <span class="lc-state" data-status="${status}">${icon(symbol, 12)}${label}</span><span class="lc-chevron">${icon("arrow", 13)}</span>
      </summary><div class="lc-tool-body"><span>인자</span>${args ? `<pre>${esc(args)}</pre>` : "<small>기록된 인자 없음</small>"}<span>결과</span>${result}</div></details>`;
  }
  function toolGroup(task, calls) {
    const hasFailure = calls.some((m) => toolCall(m).status === "failed");
    const running = calls.filter(
      (m) => toolCall(m).status === "running",
    ).length;
    const overview = running
      ? running + "건 실행 중"
      : hasFailure
        ? "실패 포함"
        : "";
    const names = [
      ...new Set(calls.map((m) => toolCall(m).name || "도구 실행")),
    ]
      .slice(0, 3)
      .join(" · ");
    return `<section class="lc-tools" aria-label="도구 실행"><details class="lc-tool-group" ${detailsAttrs(keyFor(task, calls[0], true), calls.length <= 4)}><summary>
      ${icon("terminal", 15)}<b>도구 실행 ${calls.length}건</b><small class="lc-group-names">${esc(names)}</small>${overview ? `<small class="lc-group-state">${esc(overview)}</small>` : ""}<span class="lc-chevron">${icon("arrow", 13)}</span>
      </summary><div class="lc-runs">${calls.map((m) => toolRow(task, m)).join("")}</div></details></section>`;
  }
  function messageHTML(message, agent) {
    const role = LinearHistory.messageRole(message),
      mine = role === "user";
    const name = message.who || (mine ? "나" : agent);
    const stamp = new Date(message.timestamp);
    const clock =
      message.timestamp && Number.isFinite(stamp.getTime())
        ? `<time datetime="${esc(stamp.toISOString())}">${esc(time.format(stamp))}</time>`
        : "";
    return `<article class="pd-message ${mine ? "pd-mine" : "pd-reply"} lc-message" data-role="${esc(role)}"><header>
      ${mine ? "" : `<span class="lc-logo">${logo(role === "assistant" ? (Object.hasOwn(logos, name) ? name : agent) : "")}</span>`}<b>${esc(name)}</b>${clock}</header>${PaneDesk.messageHTML(message.text)}</article>`;
  }
  function transcript(task, { agent, title, summary, messages }) {
    if (!messages.length)
      return `<div class="pd-thread pd-start lc-empty"><div><span class="lc-start-logo">${logo(agent)}</span><h2>${esc(agent)}와 대화</h2><p>${esc(title)}</p>${summary ? `<p class="pd-context">${esc(summary)}</p>` : ""}</div></div>`;
    const content = [];
    let calls = [];
    function flush() {
      if (calls.length) {
        content.push(toolGroup(task, calls));
        calls = [];
      }
    }
    for (const message of messages) {
      if (message.toolCall || LinearHistory.messageRole(message) === "tool")
        calls.push(message);
      else {
        flush();
        content.push(messageHTML(message, agent));
      }
    }
    flush();
    return `<div class="pd-thread lc-thread" role="log" aria-label="${esc(agent)} 대화"><div class="pd-messages">${content.join("")}</div></div>`;
  }
  function composer({ agent, label, paneNumber, draft }) {
    return `<form class="pd-form lc-composer"><textarea rows="1" aria-label="${esc(label + " 메시지")}" placeholder="${esc(agent)}에게 메시지 보내기" autocomplete="off">${esc(draft)}</textarea>
      <div class="lc-compose-bar"><span class="lc-compose-provider">${logo(agent)}<span>${esc(agent)}</span></span><span class="lc-keyhint">Shift + Enter 줄바꿈</span><button type="submit" class="pd-icon lc-send" ${draft.trim() ? "" : "disabled"} aria-label="Pane ${paneNumber} 메시지 보내기" title="메시지 보내기"><svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5m-6 7 6-7 6 7"/></svg></button></div></form>`;
  }
  document.addEventListener("input", (event) => {
    const input = event.target;
    if (input.matches(".lc-composer textarea"))
      input.form.querySelector(".lc-send").disabled = !input.value.trim();
  });
  document.addEventListener(
    "toggle",
    (event) => {
      if (
        event.target.matches?.("details[data-chat-detail]") &&
        event.target.isConnected
      )
        expanded.set(event.target.dataset.chatDetail, event.target.open);
    },
    true,
  );

  const boardFile = "crates/kanvibe-app/src/views/board/board_model.rs";
  const mobileFile =
    "mobile/lib/src/features/connection/presentation/connection_screen.dart";
  const examples = {
    128: {
      prompt: "카드를 진행 중으로 옮기면 어느 열이 바뀌나요?",
      intro: "카드 이동 처리와 예시 트레이스를 함께 살펴볼게요.",
      calls: [
        {
          name: "Read",
          summary: "board_model.rs 읽기",
          args: { path: boardFile, start: 27, end: 40 },
          output:
            "column_mut(…) → &mut Vec<KanbanTask>\nTodo → tasks.todo\nProgress → tasks.progress",
        },
        {
          name: "Search",
          summary: "카드 이동 계획 찾기",
          args: { query: "DragMovePlan", path: boardFile },
          output: "DragMovePlan\n  original_index\n  target_status\n  original",
        },
        {
          name: "Read",
          summary: "이전 트레이스 조회",
          status: "failed",
          args: { path: "board-render.previous.trace" },
          output: "파일 없음 · board-render.previous.trace",
        },
        {
          name: "Trace",
          summary: "상태 변경 전후 비교",
          args: { from: "todo", to: "progress" },
          output: {
            removed: { todo: 1 },
            added: { progress: 1 },
            unchanged: ["pending", "review", "done"],
          },
        },
      ],
      reply:
        "**할 일**에서 카드 하나가 빠지고 **진행 중**에 같은 카드가 추가됩니다. 예시 트레이스에서 대기·검토·완료 열은 그대로였습니다.",
    },
    127: {
      prompt: "모바일에서 연결 코드를 다시 입력해야 할 때 어디로 돌아가나요?",
      intro: "연결 화면과 저장된 데스크톱 목록을 따라가 보겠습니다.",
      calls: [
        {
          name: "Read",
          summary: "연결 화면 확인",
          args: { path: mobileFile },
          output: "connection_screen.dart\n데스크톱 연결 · 연결 정보 입력",
        },
        {
          name: "Read",
          summary: "저장된 연결 자료 확인",
          args: {
            path: "mobile/lib/src/features/connection/domain/saved_connections.dart",
          },
          output: "saved_connections.dart\n저장된 데스크톱 연결",
        },
      ],
      reply:
        "모바일의 **기기 연결**에서 데스크톱을 고른 뒤 새 코드를 입력하면 됩니다. 기존 연결은 데스크톱 목록에서 다시 확인할 수 있습니다.",
    },
  };
  function seedExamples(task) {
    const example = examples[task.id];
    if (!example || task.chatToolExampleVersion === 1) return false;
    const noteIndex = task.messages.findIndex((m) => m.attachment === "note");
    const note = task.messages[noteIndex];
    const session =
      note && task.chatSessions.find((s) => s.id === note.historySession);
    if (!session) return false;
    const previousFirst = task.messages.find(
      (m) =>
        m.historySession === session.id &&
        LinearHistory.messageRole(m) === "user",
    );
    if (previousFirst && !session.title)
      session.title = previousFirst.text.split("\n")[0];
    const prior = task.messages.find(
      (m) => m.historySession === session.id && m.timestamp,
    );
    const firstInputAt = Date.parse(prior?.timestamp);
    const start = Number.isFinite(firstInputAt)
      ? firstInputAt - 60000
      : (Date.parse(task.createdAt) || Date.UTC(2025, 10, 12)) + 181000;
    const run = (call, i) => ({
      status: "completed",
      ...call,
      id: "example-" + task.id + "-" + i,
    });
    const batch = [
      { role: "user", who: "나", text: example.prompt },
      { role: "assistant", who: session.agent, text: example.intro },
      ...example.calls.map((call, i) => ({
        role: "tool",
        who: "도구",
        text: call.summary,
        toolCall: run(call, i),
      })),
      { role: "assistant", who: session.agent, text: example.reply },
    ].map((m, i) => ({
      ...m,
      historySession: session.id,
      paneId: session.paneId,
      timestamp: new Date(start + i * 6000).toISOString(),
    }));
    task.messages.splice(noteIndex + 1, 0, ...batch);
    const trace = task.messages.find(
      (m) =>
        !m.toolCall &&
        m.role === "tool" &&
        m.text.startsWith("`board-render.trace`") &&
        task.chatSessions.some(
          (s) =>
            s.id === m.historySession &&
            s.title === "보드 상태 변경의 렌더링 범위 확인",
        ),
    );
    if (trace)
      trace.toolCall = {
        id: "example-old-trace",
        name: "Trace",
        summary: "보드 변경 기록 읽기",
        args: { source: "board-render.trace" },
        status: "completed",
        output: trace.text,
        markdown: true,
      };
    task.chatToolExampleVersion = 1;
    return true;
  }
  return { transcript, composer, searchText, seedExamples };
})();
