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
    final palette = context.colors;
    final choices = <Widget>[];
    String labelFor(TaskStatus? status) => context.tr(switch (status) {
      null => compact ? '모든 상태' : '전체 작업',
      TaskStatus.todo => '할 일',
      TaskStatus.progress => '진행 중',
      TaskStatus.pending => '대기 중',
      TaskStatus.review => '검토 중',
      TaskStatus.done => '완료',
    });
    for (final status in [null, ...TaskStatus.values]) {
      final rank = status == null ? 0 : selected.indexOf(status) + 1;
      final active = status == null ? selected.isEmpty : rank > 0;
      final label = labelFor(status);
      final activate = status == null
          ? controller.clear
          : () => controller.toggle(status);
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
          fontSize: 11,
          letterSpacing: 0,
          fontWeight: active ? FontWeight.w600 : FontWeight.w400,
        ),
        padding: EdgeInsets.symmetric(horizontal: compact ? 9 : 5),
        minimumSize: Size(compact ? 172 : 0, 34),
        maximumSize: Size(compact ? 172 : double.infinity, double.infinity),
        visualDensity: VisualDensity.standard,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );
      final text = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (status == null && active && !compact)
            const Icon(Icons.check, size: 10),
          if (compact)
            Text(label, style: const TextStyle(fontSize: 12, letterSpacing: 0))
          else
            Row(
              mainAxisSize: MainAxisSize.min,
              spacing: MediaQuery.textScalerOf(context).scale(3.125),
              children: [
                for (final word in label.split(' '))
                  Text(
                    word,
                    style: const TextStyle(fontSize: 11, letterSpacing: 0),
                  ),
              ],
            ),
          if (rank > 0 && !compact)
            Padding(
              padding: const EdgeInsets.only(left: 2),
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
                  trailingIcon: active
                      ? (rank == 0
                            ? const Icon(Icons.check, size: 14)
                            : Text('$rank'))
                      : null,
                  child: text,
                )
              : TextButton(style: style, onPressed: activate, child: text),
        ),
      );
    }
    if (compact) {
      return MenuAnchor(
        alignmentOffset: const Offset(0, 4),
        style: MenuStyle(
          backgroundColor: WidgetStatePropertyAll(
            Theme.of(context).brightness == Brightness.dark
                ? const Color(0xFF1B1C20)
                : palette.bgSurface,
          ),
          elevation: const WidgetStatePropertyAll(4),
          shape: WidgetStatePropertyAll(
            RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(6),
              side: BorderSide(color: palette.borderStrong),
            ),
          ),
          padding: const WidgetStatePropertyAll(EdgeInsets.all(5)),
          minimumSize: const WidgetStatePropertyAll(Size(182, 0)),
          maximumSize: const WidgetStatePropertyAll(Size(182, 320)),
        ),
        menuChildren: choices,
        builder: (context, menu, _) => OutlinedButton(
          key: const ValueKey('status-picker-trigger'),
          style: OutlinedButton.styleFrom(
            minimumSize: const Size(102, 36),
            padding: const EdgeInsets.symmetric(horizontal: 7),
            foregroundColor: palette.textPrimary,
            side: BorderSide(
              color: menu.isOpen
                  ? Theme.of(context).colorScheme.primary
                  : palette.borderStrong,
            ),
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(5),
            ),
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          ),
          onPressed: () => menu.isOpen ? menu.close() : menu.open(),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 5,
            children: [
              const Icon(Icons.monitor_heart_outlined, size: 14),
              Text(
                selected.isEmpty
                    ? labelFor(null)
                    : '${labelFor(selected.first)}${selected.length > 1 ? ' +${selected.length - 1}' : ''}',
                style: const TextStyle(fontSize: 12, letterSpacing: 0),
              ),
              const Icon(Icons.keyboard_arrow_down, size: 12),
            ],
          ),
        ),
      );
    }
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(children: choices),
    );
  }
}
