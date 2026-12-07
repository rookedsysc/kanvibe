import 'package:flutter/material.dart';

import '../../../../common/constants/app_theme.dart';
import '../../../../common/constants/project_colors.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../data/board_snapshot.dart';
import '../../domain/board_task.dart';
import '../../domain/task_status.dart';
import 'board_status_filter.dart';
import 'done_pagination_control.dart';
import 'mobile_shell_theme.dart';
import 'task_unread_badge.dart';

class ListTaskRail extends StatelessWidget {
  const ListTaskRail({
    super.key,
    required this.snapshot,
    required this.query,
    required this.scroll,
    required this.selectedId,
    required this.selectedFocus,
    required this.onSelect,
    required this.onSearch,
    required this.sortButton,
  });

  final BoardSnapshot snapshot;
  final TextEditingController query;
  final ScrollController scroll;
  final String? selectedId;
  final FocusNode selectedFocus;
  final ValueChanged<BoardTask> onSelect;
  final VoidCallback onSearch;
  final Widget sortButton;

  static bool matches(BoardTask task, String query) {
    final term = query.trim().toLowerCase();
    return term.isEmpty ||
        [task.title, task.branchName, task.projectName].whereType<String>().any(
          (value) => value.toLowerCase().contains(term),
        );
  }

  Color _railColor(BuildContext context, TaskStatus status) {
    final dark = Theme.of(context).brightness == Brightness.dark;
    return switch (status) {
      TaskStatus.todo => context.shellMuted,
      TaskStatus.progress => const Color(0xffb99846),
      TaskStatus.pending =>
        dark ? const Color(0xffdba777) : const Color(0xff8b5826),
      TaskStatus.review => context.shellAccent,
      TaskStatus.done =>
        dark ? const Color(0xff72c7a7) : const Color(0xff287258),
    };
  }

  @override
  Widget build(BuildContext context) {
    final groups = {
      for (final group in snapshot.tasksByStatus.entries)
        group.key: group.value
            .where((task) => matches(task, query.text))
            .toList(),
    };
    final style = Theme.of(context).textTheme;
    return ColoredBox(
      color: _listBackgroundColor(context),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 10, 14, 10),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 18),
                  child: Text(context.tr('작업 검색'), style: style.labelSmall),
                ),
                const SizedBox(height: 6),
                SizedBox(
                  height: 40,
                  child: TextField(
                    key: const ValueKey('list-task-query'),
                    controller: query,
                    onChanged: (_) => onSearch(),
                    style: const TextStyle(fontSize: 13, height: 1.5),
                    decoration: InputDecoration(
                      isDense: true,
                      fillColor: context.shellSide,
                      hintText: context.tr('이름, 브랜치 또는 프로젝트'),
                      suffixIcon: query.text.isEmpty
                          ? null
                          : IconButton(
                              tooltip: context.tr('검색 지우기'),
                              icon: const Icon(Icons.close, size: 16),
                              onPressed: () {
                                query.clear();
                                onSearch();
                              },
                            ),
                    ),
                  ),
                ),
                const SizedBox(height: 6),
                Row(
                  children: [
                    const Expanded(
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: BoardStatusFilter(compact: true),
                      ),
                    ),
                    sortButton,
                  ],
                ),
              ],
            ),
          ),
          const Divider(height: 1),
          Expanded(
            child:
                groups.values.every((tasks) => tasks.isEmpty) &&
                    !(groups.containsKey(TaskStatus.done) &&
                        snapshot.hasMoreDone)
                ? Center(child: Text(context.tr('표시할 작업이 없습니다.')))
                : ListView(
                    key: const PageStorageKey('list-task-rows'),
                    controller: scroll,
                    keyboardDismissBehavior:
                        ScrollViewKeyboardDismissBehavior.onDrag,
                    padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
                    children: [
                      for (final group in groups.entries)
                        if (group.value.isNotEmpty)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 6),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                Padding(
                                  padding: const EdgeInsets.fromLTRB(
                                    4,
                                    8,
                                    4,
                                    4,
                                  ),
                                  child: ConstrainedBox(
                                    constraints: const BoxConstraints(
                                      minHeight: 24,
                                    ),
                                    child: Row(
                                      children: [
                                        Icon(
                                          Icons.circle_outlined,
                                          size: 12,
                                          color: group.key.color,
                                        ),
                                        const SizedBox(width: 6),
                                        Text(
                                          '${context.tr(group.key.labelKey)}  ${group.value.length}',
                                          style: style.labelMedium,
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                                DecoratedBox(
                                  decoration: BoxDecoration(
                                    border: Border(
                                      left: BorderSide(
                                        color: _railColor(context, group.key),
                                        width: 3,
                                      ),
                                    ),
                                  ),
                                  child: Padding(
                                    padding: const EdgeInsets.only(left: 3),
                                    child: Column(
                                      children: [
                                        for (final task in group.value)
                                          _taskRow(context, task),
                                      ],
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                      if (groups.containsKey(TaskStatus.done) &&
                          snapshot.hasMoreDone)
                        const DonePaginationControl(),
                    ],
                  ),
          ),
        ],
      ),
    );
  }

  Color _listBackgroundColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
      ? const Color(0xff151619)
      : Theme.of(context).colorScheme.surface;

  Widget _taskRow(BuildContext context, BoardTask task) {
    final selected = selectedId == task.id;
    final theme = Theme.of(context);
    final rowColor = selected
        ? theme.colorScheme.surfaceContainerHigh
        : _listBackgroundColor(context);
    final secondaryStyle = monoStyle(
      fontSize: 10,
      color: theme.colorScheme.onSurfaceVariant,
    );
    return Semantics(
      key: ValueKey('list-task-${task.id}'),
      identifier: 'list-task-${task.id}',
      button: true,
      selected: selected,
      child: Material(
        color: selected
            ? theme.colorScheme.surfaceContainerHigh
            : Colors.transparent,
        child: InkWell(
          focusNode: selected ? selectedFocus : null,
          onTap: () => onSelect(task),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 48),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 6),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(
                              child: Text(
                                task.title,
                                style: theme.textTheme.bodyMedium?.copyWith(
                                  fontSize: 13,
                                  height: 1.45,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                            TaskUnreadBadge(
                              taskId: task.id,
                              identifier: 'list-task-unread-${task.id}',
                              iconSize: 16,
                              leadingGap: 8,
                            ),
                          ],
                        ),
                        if (task.projectName != null ||
                            task.branchName != null) ...[
                          const SizedBox(height: 3),
                          Text.rich(
                            TextSpan(
                              children: [
                                if (task.projectName case final project?)
                                  TextSpan(
                                    text: project,
                                    style: TextStyle(
                                      color: projectNameColor(
                                        project,
                                        task.projectColor,
                                        rowColor,
                                      ),
                                    ),
                                  ),
                                if (task.projectName != null &&
                                    task.branchName != null)
                                  const TextSpan(text: ' · '),
                                if (task.branchName case final branch?)
                                  TextSpan(text: branch),
                              ],
                            ),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: secondaryStyle,
                          ),
                        ],
                        // 원격 작업만 머신 줄을 두어 로컬 작업의 행을 촘촘하게 유지한다
                        if (task.isRemote) ...[
                          const SizedBox(height: 3),
                          Semantics(
                            identifier: 'list-task-machine-${task.id}',
                            child: Row(
                              children: [
                                Icon(
                                  Icons.desktop_windows_outlined,
                                  size: 12,
                                  color: theme.colorScheme.onSurfaceVariant,
                                ),
                                const SizedBox(width: 5),
                                Expanded(
                                  child: Text(
                                    task.sshHost!,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: secondaryStyle,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(width: 8),
                  Icon(
                    Icons.chevron_right,
                    size: 16,
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
