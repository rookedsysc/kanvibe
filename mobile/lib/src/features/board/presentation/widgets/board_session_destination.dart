import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_sessions/application/running_ai_panes.dart';
import '../../../ai_sessions/presentation/live_ai_sessions_screen.dart';
import '../../data/board_snapshot.dart';

class BoardSessionDestination extends ConsumerWidget {
  const BoardSessionDestination({required this.snapshot, super.key});
  final BoardSnapshot snapshot;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tasksByPath = {
      for (final task in snapshot.allTasks)
        if (task.worktreePath != null) task.worktreePath!: task,
    };
    return ref
        .watch(runningAiPanesProvider)
        .when(
          loading: () => const Center(child: CircularProgressIndicator()),
          error: (_, _) => Center(
            child: TextButton(
              onPressed: () => ref.invalidate(runningAiPanesProvider),
              child: Text(context.tr('다시 시도')),
            ),
          ),
          data: (panes) {
            final visible = panes.where(
              (pane) => tasksByPath.containsKey(pane.worktreePath),
            );
            if (visible.isEmpty) {
              return Center(child: Text(context.tr('실행 중인 에이전트 세션이 없습니다.')));
            }
            return ListView(
              children: [
                for (final pane in visible)
                  ListTile(
                    title: Text(tasksByPath[pane.worktreePath]!.title),
                    subtitle: Text('${pane.provider} · ${pane.windowId}'),
                    onTap: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => LiveAiSessionsScreen(
                          taskId: tasksByPath[pane.worktreePath]!.id,
                        ),
                      ),
                    ),
                  ),
              ],
            );
          },
        );
  }
}
