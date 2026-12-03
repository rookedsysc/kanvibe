import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/constants/app_colors.dart';
import '../../application/board_sort_controller.dart';
import '../../domain/task_status.dart';

class BoardStatusFilter extends ConsumerWidget {
  const BoardStatusFilter({super.key, this.compact = false});
  final bool compact;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final selected = ref.watch(boardStatusesProvider);
    final controller = ref.read(boardStatusesProvider.notifier);
    final choices = <Widget>[];
    for (final status in [null, ...TaskStatus.values]) {
      final rank = status == null ? 0 : selected.indexOf(status) + 1;
      final active = status == null ? selected.isEmpty : rank > 0;
      final label = context.tr(switch (status) {
        null => '전체 작업',
        TaskStatus.todo => '할 일',
        TaskStatus.progress => '진행 중',
        TaskStatus.pending => '대기 중',
        TaskStatus.review => '검토 중',
        TaskStatus.done => '완료',
      });
      final activate = status == null
          ? controller.clear
          : () => controller.toggle(status);
      final palette = Theme.of(context).extension<AppPalette>()!;
      final style = TextButton.styleFrom(
        foregroundColor: active ? palette.textPrimary : palette.textSecondary,
        backgroundColor: active
            ? Theme.of(context).colorScheme.primaryContainer
                  .withValues(alpha: .45)
            : null,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(5),
          side: active
              ? BorderSide(color: palette.borderDefault)
              : BorderSide.none,
        ),
        textStyle: TextStyle(
          fontSize: 12,
          fontWeight: active ? FontWeight.w600 : FontWeight.w400,
        ),
        padding: EdgeInsets.symmetric(horizontal: compact ? 9 : 4),
        minimumSize: Size(compact ? 44 : 0, compact ? 44 : 34),
        tapTargetSize: compact
            ? MaterialTapTargetSize.padded
            : MaterialTapTargetSize.shrinkWrap,
      );
      final text = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(label),
          if (rank > 0)
            Padding(
              padding: const EdgeInsets.only(left: 3),
              child: Container(
                constraints: const BoxConstraints(minWidth: 15, minHeight: 15),
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: palette.bgSurface,
                  borderRadius: BorderRadius.circular(4),
                  border: Border.all(color: palette.borderDefault),
                ),
                child: Text(
                  '$rank',
                  style: const TextStyle(
                    fontSize: 9,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ),
        ],
      );
      choices.add(
        Semantics(
          key: ValueKey('status-filter-${status?.wireValue ?? 'all'}'),
          selected: active,
          label: rank == 0 ? label : '$label $rank',
          excludeSemantics: true,
          button: true,
          onTap: activate,
          child: compact
              ? MenuItemButton(
                  closeOnActivate: false,
                  style: style,
                  onPressed: activate,
                  leadingIcon: active ? const Icon(Icons.check) : null,
                  child: text,
                )
              : TextButton(style: style, onPressed: activate, child: text),
        ),
      );
    }
    if (compact) {
      return MenuAnchor(
        menuChildren: choices,
        builder: (context, menu, _) => TextButton.icon(
          onPressed: () => menu.isOpen ? menu.close() : menu.open(),
          icon: const Icon(Icons.filter_list),
          label: Text(context.tr('작업 상태')),
        ),
      );
    }
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: Row(children: choices),
    );
  }
}
