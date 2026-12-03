import '../../board/domain/board_task.dart';

class SessionPaneBinding {
  const SessionPaneBinding(
    this.task,
    this.paneId,
    this.windowId,
    this.provider, {
    this.windowName,
  });
  final BoardTask task;
  final String paneId, windowId, provider;
  final String? windowName;
  (String, String, String) get key => (task.id, paneId, provider);
}

class SessionGraphSnapshot {
  const SessionGraphSnapshot(this.bindings);
  final List<SessionPaneBinding> bindings;

  factory SessionGraphSnapshot.fromJson(Map<String, dynamic> data) {
    final projects = (data['projects'] as List)
        .whereType<Map<String, dynamic>>();
    final names = {
      for (final p in projects) p['id'] as String: p['name'] as String,
    };
    final icons = {
      for (final p in projects)
        if (p['iconDataUrl'] is String)
          p['id'] as String: p['iconDataUrl'] as String,
    };
    final tasks = <String, BoardTask>{};
    for (final raw
        in (data['tasks'] as List).whereType<Map<String, dynamic>>()) {
      final task = BoardTask.fromJson(raw, names, projectIconsById: icons);
      if (task != null) tasks[task.id] = task;
    }
    final bindings = <SessionPaneBinding>[];
    for (final raw
        in (data['bindings'] as List).whereType<Map<String, dynamic>>()) {
      final task = tasks[raw['taskId']];
      final pane = raw['pane'] as Map;
      final paneId = pane['paneId'];
      if (task != null && paneId is String && paneId.isNotEmpty) {
        bindings.add(
          SessionPaneBinding(
            task,
            paneId,
            pane['windowId'] as String,
            pane['provider'] as String,
            windowName: pane['windowName'] as String?,
          ),
        );
      }
    }
    return SessionGraphSnapshot(bindings);
  }
}
