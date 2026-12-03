import 'package:flutter/material.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../data/board_snapshot.dart';
import '../../domain/board_task.dart';
import '../../domain/task_status.dart';
import 'board_status_filter.dart';
import 'done_pagination_control.dart';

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

  @override
  Widget build(BuildContext context) {
    final groups = {
      for (final group in snapshot.tasksByStatus.entries)
        group.key: group.value
            .where((task) => matches(task, query.text))
            .toList(),
    };
    final style = Theme.of(context).textTheme;
    return Column(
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
                  decoration: InputDecoration(
                    isDense: true,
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
                  !(groups.containsKey(TaskStatus.done) && snapshot.hasMoreDone)
              ? Center(child: Text(context.tr('표시할 작업이 없습니다.')))
              : ListView(
                  key: const PageStorageKey('list-task-rows'),
                  controller: scroll,
                  keyboardDismissBehavior:
                      ScrollViewKeyboardDismissBehavior.onDrag,
                  padding: const EdgeInsets.fromLTRB(12, 4, 12, 12),
                  children: [
                    for (final group in groups.entries)
                      if (group.value.isNotEmpty)
                        Container(
                          decoration: BoxDecoration(
                            border: Border(
                              left: BorderSide(
                                color: group.key.color,
                                width: 3,
                              ),
                            ),
                          ),
                          margin: const EdgeInsets.only(bottom: 8),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 10,
                                  vertical: 8,
                                ),
                                child: Text(
                                  '${context.tr(group.key.labelKey)}  ${group.value.length}',
                                  style: style.labelMedium,
                                ),
                              ),
                              for (final task in group.value)
                                Semantics(
                                  key: ValueKey('list-task-${task.id}'),
                                  identifier: 'list-task-${task.id}',
                                  selected: selectedId == task.id,
                                  child: ListTile(
                                    dense: true,
                                    selected: selectedId == task.id,
                                    focusNode: selectedId == task.id
                                        ? selectedFocus
                                        : null,
                                    contentPadding: const EdgeInsets.symmetric(
                                      horizontal: 10,
                                    ),
                                    title: Text(
                                      task.title,
                                      maxLines: 2,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                    subtitle: Text(
                                      [
                                        if (task.projectName case final name?)
                                          name,
                                        if (task.branchName case final branch?)
                                          branch,
                                      ].join(' · '),
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                    onTap: () => onSelect(task),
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
    );
  }
}
