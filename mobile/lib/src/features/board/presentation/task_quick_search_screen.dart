import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/project_colors.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../application/task_search_provider.dart';
import 'widgets/mobile_shell_theme.dart';
import '../domain/board_task.dart';
import '../domain/board_view_options.dart';

Future<BoardTask?> showTaskQuickSearch(BuildContext context) =>
    showDialog<BoardTask>(
      context: context,
      requestFocus: false,
      builder: (_) => LayoutBuilder(
        builder: (context, viewport) => ShellDialog(
          maxWidth: 620,
          maxHeight: 178.5 + viewport.maxHeight * .53,
          child: const TaskQuickSearchScreen(),
        ),
      ),
    );

class TaskQuickSearchScreen extends ConsumerStatefulWidget {
  const TaskQuickSearchScreen({super.key});
  @override
  ConsumerState<TaskQuickSearchScreen> createState() =>
      _TaskQuickSearchScreenState();
}

class _TaskQuickSearchScreenState extends ConsumerState<TaskQuickSearchScreen> {
  String _query = '';
  final _queryController = TextEditingController();
  @override
  void dispose() {
    _queryController.dispose();
    super.dispose();
  }

  String? _openingTaskId;
  String? _failure;

  Future<void> _open(BoardTask task) async {
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (connection == null || _openingTaskId != null) return;
    setState(() {
      _openingTaskId = task.id;
      _failure = null;
    });
    try {
      final payload = await ref
          .read(desktopClientProvider)
          .fetchTask(connection, task.id);
      if (!mounted ||
          ref.read(connectionControllerProvider).value?.activeId !=
              connection.id) {
        return;
      }
      final current = payload == null
          ? null
          : BoardTask.fromJson(payload, const {});
      if (current == null) {
        setState(() {
          _failure = '태스크가 삭제되었거나 더 이상 존재하지 않습니다.';
          _openingTaskId = null;
        });
        return;
      }
      Navigator.of(context).pop(current);
    } catch (_) {
      if (mounted &&
          ref.read(connectionControllerProvider).value?.activeId ==
              connection.id) {
        setState(() {
          _openingTaskId = null;
          _failure = '태스크를 열지 못했습니다. 잠시 후 다시 시도해주세요.';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tasks = ref.watch(taskSearchProvider);
    // 검색 응답에는 프로젝트 색이 없어 이미 받은 보드의 프로젝트 색으로 이름을 칠한다
    final projectColorsById = {
      for (final project in ref.watch(boardProvider).value?.projects ?? [])
        project.id: ?project.color,
    };
    ref.listen(
      connectionControllerProvider.select((value) => value.value?.activeId),
      (previous, next) {
        if (previous != next) {
          _query = '';
          _queryController.clear();
          _openingTaskId = null;
          _failure = null;
        }
      },
    );
    return Material(
      color: context.shellPanel,
      child: Column(
        children: [
          SizedBox(
            height: 69,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 7, 0),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      context.tr('빠른 검색'),
                      style: const TextStyle(
                        fontSize: 16,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  const CloseButton(),
                ],
              ),
            ),
          ),
          Divider(height: 1, color: context.shellEdge),
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 18, 18, 26),
            child: Semantics(
              identifier: 'task-search-query',
              child: SizedBox(
                height: 42,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: context.shellEdge),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 8,
                      vertical: 3,
                    ),
                    child: Row(
                      children: [
                        Icon(Icons.search, size: 16, color: context.shellMuted),
                        const SizedBox(width: 8),
                        Expanded(
                          child: TextField(
                            controller: _queryController,
                            style: const TextStyle(fontSize: 13),
                            decoration: InputDecoration(
                              hintText: context.tr('작업 이름, 프로젝트 또는 브랜치'),
                              isDense: true,
                              contentPadding: const EdgeInsets.symmetric(
                                horizontal: 8,
                                vertical: 8,
                              ),
                              filled: false,
                              border: InputBorder.none,
                              enabledBorder: InputBorder.none,
                            ),
                            onChanged: (value) =>
                                setState(() => _query = value),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
          if (_failure != null)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: AppSizes.p16),
              child: Text(
                context.tr(_failure!),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
          Expanded(
            child: tasks.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (_, _) => Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(context.tr('태스크 목록을 불러오지 못했습니다.')),
                    TextButton(
                      onPressed: () => ref.invalidate(taskSearchProvider),
                      child: Text(context.tr('다시 시도')),
                    ),
                  ],
                ),
              ),
              data: (all) {
                final scores = {
                  for (final task in all)
                    task.id: ?fuzzyTaskScore(task, _query),
                };
                final matches =
                    all.where((task) => scores.containsKey(task.id)).toList()
                      ..sort((a, b) => scores[a.id]!.compareTo(scores[b.id]!));
                if (matches.isEmpty) {
                  return Center(child: Text(context.tr('검색 결과가 없습니다.')));
                }
                return ListView.separated(
                  padding: const EdgeInsets.symmetric(horizontal: 18),
                  itemCount: matches.length,
                  separatorBuilder: (_, _) =>
                      Divider(height: 1, color: context.shellEdge),
                  itemBuilder: (context, index) {
                    final task = matches[index];
                    return InkWell(
                      key: ValueKey('search-${task.id}'),
                      onTap: _openingTaskId == null ? () => _open(task) : null,
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(minHeight: 52),
                        child: Row(
                          children: [
                            const SizedBox(width: 10),
                            const Icon(Icons.view_kanban_outlined, size: 16),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text.rich(
                                TextSpan(
                                  children: [
                                    TextSpan(text: task.title),
                                    if (task.projectName case final project?)
                                      TextSpan(
                                        text: ' · $project',
                                        style: TextStyle(
                                          color: projectNameColor(
                                            project,
                                            projectColorsById[task.projectId] ??
                                                task.projectColor,
                                            context.shellPanel,
                                          ),
                                        ),
                                      ),
                                  ],
                                ),
                                style: const TextStyle(fontSize: 13),
                              ),
                            ),
                            if (_openingTaskId == task.id)
                              const SizedBox(
                                width: 16,
                                height: 16,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              )
                            else
                              Icon(
                                Icons.chevron_right,
                                size: 16,
                                color: context.shellMuted,
                              ),
                          ],
                        ),
                      ),
                    );
                  },
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
