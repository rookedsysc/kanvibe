// fixture가 나눠 이름을 붙인 pane의 ID와 데스크톱 tmux가 실제로 가진 이름을 받는다
const response = http.get(`${PROBE_API_FROM_HOST}/split-pane`);
if (response.status !== 200) {
  throw new Error(`split pane probe 실패: HTTP ${response.status}`);
}
const state = json(response.body);
if (!state.paneId || state.title !== SPLIT_PANE_TITLE) {
  throw new Error(`이름 붙인 분할 pane이 없음: ${response.body}`);
}
output.splitPaneId = state.paneId;
