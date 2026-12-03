import 'package:flutter/material.dart';

import '../../../ai_sessions/presentation/session_graph.dart';
import '../../../task_detail/presentation/task_detail_screen.dart';
import '../../data/board_snapshot.dart';

class BoardSessionDestination extends StatelessWidget {
  const BoardSessionDestination({required this.snapshot, super.key});
  final BoardSnapshot snapshot;

  @override
  Widget build(BuildContext context) {
    return AgentSessionGraph(
      tasks: snapshot.allTasks.toList(),
      onOpenPane: (task, window, pane) {
        Navigator.of(context).push(
          MaterialPageRoute<void>(
            builder: (_) => TaskDetailScreen(
              task: task,
              initialWindowId: window,
              initialPaneId: pane,
            ),
          ),
        );
      },
    );
  }
}
