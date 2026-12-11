import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/project_colors.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../../board/domain/board_task.dart';
import '../../../board/presentation/widgets/task_project_icon.dart';

class TerminalChromeHeader extends StatelessWidget {
  const TerminalChromeHeader({
    required this.task,
    this.boardLabel,
    this.returnToList = false,
    super.key,
  });

  final BoardTask task;
  final String? boardLabel;
  final bool returnToList;

  @override
  Widget build(BuildContext context) {
    final label = boardLabel;
    final project = task.projectName;
    final style = TextStyle(fontSize: 12, color: context.colors.textSecondary);
    return DefaultTextStyle(
      style: style,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      child: Row(
        children: [
          if (label != null) ...[
            Tooltip(
              message: MaterialLocalizations.of(context).backButtonTooltip,
              child: InkWell(
                key: returnToList ? const ValueKey('back-to-task-list') : null,
                onTap: Navigator.canPop(context)
                    ? () => Navigator.maybePop(context)
                    : null,
                child: Row(
                  children: [
                    Icon(
                      returnToList
                          ? Icons.arrow_back
                          : Icons.view_kanban_outlined,
                      size: 14,
                      color: style.color,
                    ),
                    const SizedBox(width: 5),
                    Text(context.tr(label)),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 8),
          ],
          if (project != null) ...[
            Flexible(
              child: Tooltip(
                message: project,
                child: Container(
                  constraints: const BoxConstraints(maxWidth: 100),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 5,
                    vertical: 2,
                  ),
                  decoration: BoxDecoration(
                    color: context.colors.bgSurface,
                    border: Border.all(color: context.colors.borderDefault),
                    borderRadius: BorderRadius.circular(5),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      SizedBox.square(
                        dimension: 14,
                        child: FittedBox(
                          child: TaskProjectIcon(
                            dataUrl: task.projectIconDataUrl,
                          ),
                        ),
                      ),
                      const SizedBox(width: 4),
                      Flexible(
                        child: Text(
                          project,
                          style: TextStyle(
                            color: projectNameColor(
                              project,
                              task.projectColor,
                              context.colors.bgSurface,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
            const SizedBox(width: 6),
          ],
          Expanded(
            flex: 2,
            child: Tooltip(
              message: task.branchName ?? task.title,
              child: Text(
                label == null ? task.branchName ?? task.title : task.title,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
