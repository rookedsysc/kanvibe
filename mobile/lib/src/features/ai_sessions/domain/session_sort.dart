enum SessionSortField { lastActivityAt, title, project, agent, status }

typedef SessionSortKey = ({SessionSortField field, bool descending});
typedef SessionSortValues = ({
  String id,
  String title,
  String project,
  String agent,
  String status,
  DateTime? lastActivityAt,
});

List<SessionSortKey> readSessionSort(Object? raw) {
  if (raw is! List) return const [];
  final seen = <SessionSortField>{};
  return List.unmodifiable([
    for (final item in raw.whereType<Map>())
      for (final field in SessionSortField.values)
        if (item['field'] == field.name && seen.add(field))
          (
            field: field,
            descending: switch (item['direction']) {
              'desc' => true,
              'asc' => false,
              _ => field == SessionSortField.lastActivityAt,
            },
          ),
  ]);
}

int _statusRank(String status) => switch (status) {
  'running' => 0,
  'idle' || 'waiting' => 1,
  'completed' => 2,
  'stopped' => 3,
  _ => 4,
};

int compareSessions(
  SessionSortValues left,
  SessionSortValues right,
  List<SessionSortKey> keys,
) {
  final hasActivity = keys.any(
    (key) => key.field == SessionSortField.lastActivityAt,
  );
  final effectiveKeys = hasActivity
      ? keys
      : [...keys, (field: SessionSortField.lastActivityAt, descending: true)];
  for (final key in effectiveKeys) {
    final int cmp;
    switch (key.field) {
      case SessionSortField.lastActivityAt:
        final a = left.lastActivityAt, b = right.lastActivityAt;
        if (a == null && b != null) return 1;
        if (a != null && b == null) return -1;
        cmp = a != null && b != null ? a.compareTo(b) : 0;
      case SessionSortField.title:
        cmp = left.title.compareTo(right.title);
      case SessionSortField.project:
        cmp = left.project.compareTo(right.project);
      case SessionSortField.agent:
        cmp = left.agent.compareTo(right.agent);
      case SessionSortField.status:
        cmp = _statusRank(left.status).compareTo(_statusRank(right.status));
    }
    if (cmp != 0) return key.descending ? -cmp : cmp;
  }
  final project = left.project.compareTo(right.project);
  if (project != 0) return project;
  final title = left.title.compareTo(right.title);
  return title != 0 ? title : left.id.compareTo(right.id);
}
