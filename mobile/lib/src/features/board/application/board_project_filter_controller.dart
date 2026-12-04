import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/providers.dart';
import '../data/board_snapshot.dart';
import '../data/board_project_filter_store.dart';
import 'board_desktop_filter_controller.dart';
import 'board_pagination_controller.dart';
import 'board_sort_controller.dart';
import '../domain/board_view_options.dart';
import '../domain/task_status.dart';

final boardProjectFilterStoreProvider = Provider<BoardProjectFilterStore>(
  (ref) => BoardProjectFilterStore(),
);

final boardProjectFilterProvider =
    NotifierProvider.family<BoardProjectFilterController, Set<String>?, String>(
      BoardProjectFilterController.new,
    );

/// 기기 저장소가 실패해도 보드는 메모리의 선택으로 계속 사용할 수 있다.
class BoardProjectFilterController extends Notifier<Set<String>?> {
  BoardProjectFilterController(this._connectionId);

  final String _connectionId;
  int _revision = 0;
  Future<void> _pendingSave = Future.value();

  @override
  Set<String>? build() {
    _restore(++_revision);
    return null;
  }

  Future<void> _restore(int revision) async {
    try {
      final selected = await ref
          .read(boardProjectFilterStoreProvider)
          .read(_connectionId);
      if (ref.mounted && revision == _revision) state = selected;
    } catch (error) {
      debugPrint('프로젝트 필터 복원 실패: $error');
    }
  }

  Future<void> _save(Set<String>? selected) {
    ++_revision;
    state = selected;
    final store = ref.read(boardProjectFilterStoreProvider);
    _pendingSave = _pendingSave
        .then((_) => store.write(_connectionId, selected))
        .catchError((Object error) {
          debugPrint('프로젝트 필터 저장 실패: $error');
        });
    return _pendingSave;
  }

  Future<void> toggleProject(
    String projectId, {
    Iterable<String> allIds = const [],
  }) {
    final complete = allIds.toSet();
    final selected = {...?state};
    if (state == null) selected.addAll(complete);
    if (!selected.remove(projectId)) selected.add(projectId);
    return _save(
      complete.isNotEmpty && selected.containsAll(complete)
          ? null
          : Set.unmodifiable(selected),
    );
  }

  Future<void> showProject(String projectId) =>
      _save(Set.unmodifiable({projectId}));

  bool allProjectsSelected(Iterable<String> ids) {
    final selection = state;
    return selection == null ||
        (ids.isNotEmpty && ids.every(selection.contains));
  }

  Future<void> toggleAllProjects(Iterable<String> ids) =>
      _save(allProjectsSelected(ids) ? const <String>{} : null);

  /// 데스크톱 필터를 바꾸면 다른 데스크톱 프로젝트의 선택을 지워, 숨은 선택이 보드를 비우지 않게 한다
  Future<void> retainProjectsOnDesktops(
    BoardSnapshot snapshot,
    Set<String> desktops,
  ) async {
    final visibleIds = {
      for (final project in snapshot.projectsOnDesktops(desktops)) project.id,
    };
    final selection = state;
    if (selection == null || selection.every(visibleIds.contains)) return;
    final retained = selection.intersection(visibleIds);
    await _save(retained.isEmpty ? null : Set.unmodifiable(retained));
  }
}

final filteredBoardProvider = Provider<AsyncValue<BoardSnapshot>>((ref) {
  final initial = ref.watch(boardProvider);
  final pagination = ref.watch(boardPaginationProvider);
  // 새로고침이 실패해도 이미 받은 카드는 그대로 보인다. 실패는 보드 화면이 카드 위에 따로 알린다
  final board = pagination.hasValue && !pagination.isLoading
      ? AsyncData(pagination.requireValue.snapshot)
      : initial.hasValue
      ? AsyncData(initial.requireValue)
      : initial;
  final connectionId = ref.watch(
    connectionControllerProvider.select(
      (value) => value.value?.activeConnection?.id,
    ),
  );
  if (connectionId == null) return board;
  final selected = ref.watch(boardProjectFilterProvider(connectionId));
  final desktops = ref.watch(boardDesktopFilterProvider(connectionId));
  final kind = ref.watch(boardTaskKindProvider);
  final statuses = ref.watch(boardStatusesProvider);
  final sort = ref.watch(boardSortProvider).value ?? const [];
  return board.whenData((snapshot) {
    final filtered = snapshot
        .filterByDesktops(desktops)
        .filterByProjectIds(selected);
    return filtered.withTasks({
      for (final status in statuses.isEmpty ? TaskStatus.values : statuses)
        status: sortBoardTasks(
          filtered
              .tasksIn(status)
              .where(
                (task) =>
                    kind == BoardTaskKind.all ||
                    (kind == BoardTaskKind.project) ==
                        isProjectRoot(task, snapshot.projects),
              )
              .toList(),
          sort,
          snapshot.allTasks,
          snapshot.projects,
        ),
    });
  });
});
