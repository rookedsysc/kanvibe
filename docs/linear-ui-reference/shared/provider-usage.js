// The web previews use local example accounts. A supplied usage snapshot takes
// precedence, including missing values. Scheduled reset times are independent
// of the number of passes an account can use to reset a limit.
(() => {
  const providers = {
    claude: { name: "Claude", logo: "claude-color.svg" },
    codex: { name: "Codex", logo: "codex-color.svg" },
    gemini: { name: "Gemini", logo: "gemini-color.svg" },
    opencode: { name: "OpenCode", logo: "opencode.svg" },
  };
  const windows = { session: "5시간", weekly: "주간", monthly: "월간", model: "모델별" };
  const assetRoot = new URL("providers/", document.currentScript.src);
  const today = new Date();
  const nextSession = new Date(Math.ceil((today.getTime() + 1) / 18_000_000) * 18_000_000);
  const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  const nextWeek = new Date(
    today.getFullYear(),
    today.getMonth(),
    today.getDate() + 7 - (today.getDay() + 6) % 7,
  );
  const windowData = (kind, usedPercent, resetsAt, modelName) => ({
    kind,
    usedPercent,
    resetsAt,
    modelName,
  });
  const examples = {
    claude: {
      planName: "Max",
      resetPassesRemaining: 2,
      windows: [windowData("session", 64, nextSession), windowData("weekly", 38, nextWeek)],
    },
    codex: {
      planName: "Pro",
      resetPassesRemaining: 1,
      windows: [windowData("session", 28, nextSession), windowData("weekly", 73, nextWeek)],
    },
    gemini: {
      resetPassesRemaining: 0,
      windows: [windowData("model", 42, tomorrow, "Pro"), windowData("model", 17, tomorrow, "Flash")],
    },
  };
  const escape = (value) =>
    String(value ?? "").replace(
      /[&<>"']/g,
      (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]),
    );
  const shortTime = new Intl.DateTimeFormat("ko-KR", { hour: "numeric", minute: "2-digit" });
  const shortDate = new Intl.DateTimeFormat("ko-KR", { month: "short", day: "numeric" });

  function providerKey(name) {
    return String(name || "").trim().toLowerCase().split(/\s+/)[0];
  }
  function accountInfo(raw) {
    const a = typeof raw === "string" ? { id: raw, provider: raw } : raw;
    const key = providerKey(a.provider);
    const connected = (a.active ?? a.connected) !== false;
    const usage = Object.hasOwn(a, "usage") ? a.usage : connected ? examples[key] : null;
    return { id: a.id ?? a.accountId, name: a.name ?? a.label ?? "기본 계정", key, connected, usage };
  }
  function timeText(value) {
    if (value == null) return "";
    const date = new Date(value);
    if (!Number.isFinite(date.getTime())) return "";
    const day = date.toDateString() === today.toDateString() ? "오늘" : shortDate.format(date);
    return `<time datetime="${date.toISOString()}">${day} ${shortTime.format(date)} 초기화</time>`;
  }
  function sessionSummary(accounts, provider) {
    const rows = accounts.filter(Boolean).map(accountInfo)
      .filter(a => a.key === providerKey(provider) && a.connected);
    if (!rows.length) return { value: "미연결", description: "연결된 계정 없음" };
    let highest;
    for (const account of rows) {
      const usage = account.usage;
      if (!usage || (usage.status && usage.status !== "ok")) continue;
      const used = usage.windows?.find(w => w.kind === "session")?.usedPercent;
      if (!Number.isFinite(used)) continue;
      if (!highest || used > highest.used) highest = { used, name: account.name };
    }
    if (!highest) return { value: "—", description: "5시간 사용량 미확인" };
    const value = Math.round(Math.max(0, Math.min(100, highest.used))) + "%";
    const description = rows.length > 1
      ? `계정 중 가장 높은 5시간 사용률 · ${highest.name} ${value}`
      : `5시간 사용률 ${value}`;
    return { value, description };
  }
  function windowRow(item) {
    const label = item.modelName || windows[item.kind] || "사용량";
    const pct = item.usedPercent;
    if (typeof pct !== "number" || !Number.isFinite(pct)) return "";
    const value = Math.max(0, Math.min(100, pct));
    return `<div class="quota-window">
      <div class="quota-window-label"><span>${escape(label)}</span><strong>${
      Math.round(value)
    }<small>%</small></strong></div>
      <progress max="100" value="${value}" aria-label="${escape(label)} 사용률"></progress>
      ${timeText(item.resetsAt)}</div>`;
  }
  function passes(count) {
    const value = Number.isSafeInteger(count) && count >= 0
      ? `<strong>${count.toLocaleString("ko-KR")}<small>개</small></strong>`
      : '<span class="quota-unknown">미확인</span>';
    return `<div class="quota-passes"><span>잔여 리셋권</span>${value}</div>`;
  }
  function accountRow(account) {
    const { name, connected, usage } = account;
    const healthy = connected && usage && (!usage.status || usage.status === "ok");
    const meters = healthy ? (usage.windows || []).map(windowRow).join("") : "";
    return `<section class="quota-account" aria-label="${escape(name)}">
      <div class="quota-account-head"><div><h4>${escape(name)}</h4>${
      healthy && usage.planName ? "<span>" + escape(usage.planName) + "</span>" : ""
    }</div>
      ${passes(connected ? usage?.resetPassesRemaining : null)}</div>
      ${
      meters
        ? '<div class="quota-windows">' + meters + "</div>"
        : '<p class="quota-empty">' + (connected ? "사용량 정보 없음" : "계정 연결 필요") + "</p>"
    }</section>`;
  }
  function render({ accounts = [], accountId, provider, providerAction } = {}) {
    const normalized = accounts.filter(Boolean).map(accountInfo);
    const byAccount = accountId != null && accountId !== "";
    const byProvider = providerKey(provider);
    const visible = normalized.filter((a) =>
      (!byAccount || String(a.id) === String(accountId)) && (!byProvider || a.key === byProvider)
    );
    const keys = byAccount
      ? [...new Set(visible.map((a) => a.key))]
      : byProvider
      ? [byProvider]
      : [...new Set(["claude", "codex", "gemini", ...visible.map((a) => a.key)])];
    if (!keys.length) return '<p class="quota-empty">계정을 찾을 수 없습니다.</p>';
    const connectedCards = [], unconfigured = [];
    for (const key of keys) {
      const meta = Object.hasOwn(providers, key) ? providers[key] : { name: key };
      const rows = visible.filter((a) => a.key === key);
      const logo = meta.logo
        ? `<img width="30" height="30" alt="" src="${new URL(meta.logo, assetRoot).href}">`
        : "";
      const heading = `<header class="quota-heading">${logo}<h3>${escape(meta.name)}</h3>${providerAction?.(key, meta.name) || ""}</header>`;
      if (rows.length) {
        connectedCards.push(
          `<article class="quota-card" data-provider="${escape(key)}">${heading}${
            rows.map(accountRow).join("")
          }</article>`,
        );
      } else {
        unconfigured.push(
          `<article class="quota-card quota-compact" data-provider="${
            escape(key)
          }">${heading}<p class="quota-offline">연결된 계정 없음</p></article>`,
        );
      }
    }
    return `<div class="provider-usage"><p class="quota-caption">예시 계정 데이터</p>
      ${connectedCards.length ? '<div class="quota-grid">' + connectedCards.join("") + "</div>" : ""}
      ${unconfigured.length ? '<div class="quota-other">' + unconfigured.join("") + "</div>" : ""}</div>`;
  }
  window.ProviderUsage = { render, sessionSummary };
})();
