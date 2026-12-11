import '../domain/board_project.dart';
import '../domain/board_task.dart';
import '../domain/task_status.dart';

/// 한 번의 조회로 받은 보드 전체.
///
/// 데스크탑과 같은 조회를 쓰므로 정렬(최근 수정 순)과 done 페이지 크기가 데스크탑과 같다.
class BoardSnapshot {
  const BoardSnapshot({
    required this.tasksByStatus,
    this.projects = const [],
    this.doneTotal = 0,
    this.doneLimit = 20,
  });

  final Map<TaskStatus, List<BoardTask>> tasksByStatus;
  final int doneTotal;
  final int doneLimit;
  List<BoardTask> get allTasks =>
      tasksByStatus.values.expand((tasks) => tasks).toList();
  bool get hasMoreDone => tasksIn(TaskStatus.done).length < doneTotal;

  BoardSnapshot withTasks(
    Map<TaskStatus, List<BoardTask>> tasks, {
    int? doneTotal,
  }) => BoardSnapshot(
    tasksByStatus: tasks,
    projects: projects,
    doneTotal: doneTotal ?? this.doneTotal,
    doneLimit: doneLimit,
  );

  /// 데스크탑에 등록된 프로젝트. 태스크 생성 화면이 고를 대상으로 쓴다
  final List<BoardProject> projects;

  /// 새 태스크를 만들 수 있는 프로젝트. worktree 프로젝트에서 또 worktree를 치면 안 된다
  List<BoardProject> get creatableProjects =>
      projects.where((project) => !project.isWorktree).toList();

  List<BoardTask> tasksIn(TaskStatus status) =>
      tasksByStatus[status] ?? const [];

  bool get isEmpty => tasksByStatus.values.every((tasks) => tasks.isEmpty);

  List<String> get desktopHosts => <String>{
    for (final project in projects)
      if (project.sshHost != null) project.sshHost!,
    for (final tasks in tasksByStatus.values)
      for (final task in tasks)
        if (task.sshHost != null) task.sshHost!,
  }.toList()..sort();

  static String _desktopKey(String? sshHost) =>
      sshHost == null ? 'local' : 'ssh:$sshHost';

  /// 보드에 없는 호스트를 고른 값은 빼서, 사라진 호스트 때문에 보드가 비지 않게 한다
  Set<String> _activeDesktops(Set<String> selected) => selected.intersection({
    'local',
    for (final host in desktopHosts) _desktopKey(host),
  });

  /// 고른 데스크톱의 메인 프로젝트. 데스크톱을 고르지 않았으면 전체다
  List<BoardProject> projectsOnDesktops(Set<String> selected) {
    final active = _activeDesktops(selected);
    if (active.isEmpty) return creatableProjects;
    return creatableProjects
        .where((project) => active.contains(_desktopKey(project.sshHost)))
        .toList();
  }

  BoardSnapshot filterByDesktops(Set<String> selected) {
    final active = _activeDesktops(selected);
    if (active.isEmpty) return this;
    final projectHosts = {
      for (final project in projects) project.id: project.sshHost,
    };
    return BoardSnapshot(
      tasksByStatus: {
        for (final entry in tasksByStatus.entries)
          entry.key: entry.value.where((task) {
            final host = task.sshHost ?? projectHosts[task.projectId];
            return active.contains(_desktopKey(host));
          }).toList(),
      },
      projects: projects,
    );
  }

  BoardSnapshot filterByProjectIds(Set<String>? selectedIds) {
    if (selectedIds == null) return this;
    if (selectedIds.isEmpty) {
      return withTasks({
        for (final status in tasksByStatus.keys) status: [],
      }, doneTotal: 0);
    }
    final selectedProjects = creatableProjects
        .where((project) => selectedIds.contains(project.id))
        .toList();
    if (selectedProjects.isEmpty) return this;

    final includedIds = <String>{};
    for (final selected in selectedProjects) {
      includedIds.add(selected.id);
      final repoPath = selected.repoPath;
      if (repoPath == null) continue;
      includedIds.addAll(
        projects
            .where(
              (project) =>
                  project.sshHost == selected.sshHost &&
                  (project.repoPath?.startsWith('${repoPath}__worktrees') ??
                      false),
            )
            .map((project) => project.id),
      );
    }

    return BoardSnapshot(
      tasksByStatus: {
        for (final entry in tasksByStatus.entries)
          entry.key: entry.value
              .where((task) => includedIds.contains(task.projectId))
              .toList(),
      },
      projects: projects,
      doneTotal: doneTotal,
      doneLimit: doneLimit,
    );
  }

  /// 데스크탑 `getTasksByStatus()` 응답을 화면이 쓰는 모양으로 바꾼다.
  /// 프로젝트 이름은 별도 목록으로 오므로 여기서 태스크에 붙여 준다.
  static BoardSnapshot fromJson(Map<String, dynamic> json) {
    final projects = _readList(json['projects'])
        .whereType<Map<String, dynamic>>()
        .map(BoardProject.fromJson)
        .whereType<BoardProject>()
        .toList();
    final projectNamesById = {
      for (final project in projects) project.id: project.name,
    };

    final projectColorsById = {
      for (final project in projects)
        if (project.color != null) project.id: project.color!,
    };
    final projectIconsById = {
      for (final project in projects)
        if (project.iconDataUrl != null) project.id: project.iconDataUrl!,
    };
    final rawTasks = json['tasks'];
    final tasksByStatus = <TaskStatus, List<BoardTask>>{};

    for (final status in TaskStatus.values) {
      final entries = rawTasks is Map
          ? _readList(rawTasks[status.wireValue])
          : const [];
      tasksByStatus[status] = entries
          .whereType<Map<String, dynamic>>()
          .map(
            (entry) => BoardTask.fromJson(
              entry,
              projectNamesById,
              projectColorsById: projectColorsById,
              projectIconsById: projectIconsById,
            ),
          )
          .whereType<BoardTask>()
          .toList();
    }

    return BoardSnapshot(
      tasksByStatus: tasksByStatus,
      projects: projects,
      doneTotal: json['doneTotal'] is int
          ? json['doneTotal'] as int
          : (tasksByStatus[TaskStatus.done]?.length ?? 0),
      doneLimit: json['doneLimit'] is int ? json['doneLimit'] as int : 20,
    );
  }

  /// 목록이 아닌 값이 오면 그 칸만 비운다. 응답 한 곳이 어긋났다고 보드 전체를 못 그리면 안 된다
  static List<dynamic> _readList(Object? value) =>
      value is List<dynamic> ? value : const [];
}
