import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_sessions/application/ai_sessions_controller.dart';
import '../../../ai_sessions/application/running_ai_panes.dart';
import '../../../ai_sessions/domain/live_ai_session.dart';
import '../../../ai_sessions/domain/session_sort.dart';
import '../../../ai_sessions/presentation/live_ai_sessions_screen.dart';
import '../../../ai_sessions/presentation/session_sort_picker.dart';
import '../../../ai_sessions/presentation/widgets/ai_polling.dart';
import '../../data/board_snapshot.dart';
import '../../domain/board_task.dart';

class BoardSessionDestination extends ConsumerWidget {
  const BoardSessionDestination({required this.snapshot, super.key});
  final BoardSnapshot snapshot;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final panes = ref.watch(runningAiPanesProvider);
    final keys = ref.watch(sessionSortProvider).value ?? const [];
    return Column(
      children: [
        const Align(
          alignment: Alignment.centerRight,
          child: SessionSortPicker(),
        ),
        Expanded(
          child: panes.when(
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (_, _) =>
                _retry(context, () => ref.invalidate(runningAiPanesProvider)),
            data: (panes) => _sessionList(context, ref, panes, keys),
          ),
        ),
      ],
    );
  }

  Widget _sessionList(
    BuildContext context,
    WidgetRef ref,
    List<RunningAiPane> panes,
    List<SessionSortKey> keys,
  ) {
    final byPath = <String, List<RunningAiPane>>{};
    for (final pane in panes) {
      (byPath[pane.worktreePath] ??= []).add(pane);
    }
    final tasks = {
      for (final task in snapshot.allTasks)
        if (byPath.containsKey(task.worktreePath)) task.id: task,
    };
    if (tasks.isEmpty) return _empty(context);
    final provider = globalLiveSessionsProvider(
      jsonEncode(tasks.keys.toList()..sort()),
    );
    return AiPolling(
      interval: const Duration(seconds: 5),
      onRefresh: () {
        if (!ref.read(provider).isLoading) ref.invalidate(provider);
      },
      child: ref
          .watch(provider)
          .when(
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (_, _) => _retry(context, () => ref.invalidate(provider)),
            data: (groups) {
              final rows =
                  <
                    ({
                      SessionSortValues values,
                      BoardTask task,
                      LiveAiSession session,
                    })
                  >[];
              for (final group in groups) {
                final task = tasks[group.taskId];
                if (task == null) continue;
                for (final session in _sessionsWithPanes(
                  group.sessions,
                  byPath[task.worktreePath]!,
                )) {
                  rows.add((
                    task: task,
                    session: session,
                    values: session.sortValues(
                      taskId: task.id,
                      taskTitle: task.title,
                      project: task.projectName ?? task.projectId ?? '',
                    ),
                  ));
                }
              }
              rows.sort((a, b) => compareSessions(a.values, b.values, keys));
              return ListView.builder(
                itemCount: rows.length,
                itemBuilder: (context, index) {
                  final row = rows[index];
                  return ListTile(
                    key: ValueKey(row.values.id),
                    title: Text(row.task.title),
                    subtitle: Text(
                      [
                        row.session.provider,
                        if (row.session.terminalWindowId case final window?)
                          window,
                        context.tr(
                          row.session.state == 'running' ? '실행 중' : '대기 중',
                        ),
                      ].join(' · '),
                    ),
                    onTap: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => LiveAiSessionsScreen(
                          taskId: row.task.id,
                          project: row.values.project,
                        ),
                      ),
                    ),
                  );
                },
              );
            },
          ),
    );
  }

  Widget _empty(BuildContext context) =>
      Center(child: Text(context.tr('실행 중인 에이전트 세션이 없습니다.')));

  Widget _retry(BuildContext context, VoidCallback retry) => Center(
    child: TextButton(onPressed: retry, child: Text(context.tr('다시 시도'))),
  );
}

Iterable<LiveAiSession> _sessionsWithPanes(
  List<LiveAiSession> sessions,
  List<RunningAiPane> panes,
) sync* {
  final windows = <(String, String?, String)>{};
  final unnamed = <(String, String), int>{};
  for (final session in sessions) {
    final window = session.terminalWindowId;
    if (window == null) continue;
    if (session.terminalSessionName == null) {
      unnamed.update(
        (session.provider, window),
        (n) => n + 1,
        ifAbsent: () => 1,
      );
    } else {
      windows.add((session.provider, session.terminalSessionName, window));
    }
  }
  yield* sessions;
  // A legacy observation with no session name can account for only one pane.
  final ordered = unnamed.isEmpty
      ? panes
      : ([...panes]..sort(
          (a, b) => (a.sessionName ?? '').compareTo(b.sessionName ?? ''),
        ));
  for (final pane in ordered) {
    if (!windows.add((pane.provider, pane.sessionName, pane.windowId))) {
      continue;
    }
    final key = (pane.provider, pane.windowId);
    final remaining = unnamed[key] ?? 0;
    if (remaining > 0) {
      unnamed[key] = remaining - 1;
      continue;
    }
    yield LiveAiSession(
      provider: pane.provider,
      state: 'running',
      runningSubtasks: const [],
      terminalSessionName: pane.sessionName,
      terminalWindowId: pane.windowId,
    );
  }
}
