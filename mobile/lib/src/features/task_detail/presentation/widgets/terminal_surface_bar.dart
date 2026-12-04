import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_sizes.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../domain/mirror_pane.dart';

class TerminalSurfaceBar extends StatelessWidget {
  const TerminalSurfaceBar({
    required this.surfaces,
    required this.selected,
    required this.onWindowSelected,
    required this.onSelected,
    required this.chatToggle,
    required this.isCreating,
    required this.closingTab,
    required this.onCreate,
    required this.onClose,
    required this.onWindowClose,
    required this.isClosingWindow,
    super.key,
  });

  final TaskSurfaces surfaces;
  final MirrorPane selected;
  final ValueChanged<MirrorTab> onWindowSelected;
  final ValueChanged<MirrorPane> onSelected;
  final Widget chatToggle;
  final bool isCreating;
  final ({String paneId, String? progressLabel})? closingTab;
  final VoidCallback? onCreate;
  final ValueChanged<MirrorPane>? onClose;
  final ValueChanged<MirrorTab>? onWindowClose;
  final bool isClosingWindow;

  @override
  Widget build(BuildContext context) {
    final windows = surfaces.tabs.where((tab) => tab.panes.isNotEmpty);
    final window = windows.firstWhere((tab) => tab.panes.contains(selected));
    return Material(
      color: AppColors.terminalChrome,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _Strip(
            key: const ValueKey('terminal-window-strip'),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Semantics(
                  identifier: 'create-terminal-tab',
                  child: IconButton(
                    tooltip: context.tr(isCreating ? '터미널 추가 중…' : '터미널 탭 추가'),
                    onPressed: onCreate,
                    icon: isCreating
                        ? const SizedBox.square(
                            dimension: 14,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(
                            Icons.add,
                            size: 16,
                            color: AppColors.textSecondary,
                          ),
                  ),
                ),
                if (windows.length > 1)
                  Semantics(
                    identifier: 'close-terminal-window-${window.id}',
                    child: IconButton(
                      tooltip: context.tr('현재 터미널 탭 닫기'),
                      onPressed: onWindowClose == null
                          ? null
                          : () => onWindowClose!(window),
                      icon: isClosingWindow
                          ? const SizedBox.square(
                              dimension: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(
                              Icons.close,
                              size: 15,
                              color: AppColors.textSecondary,
                            ),
                    ),
                  ),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  child: Text(
                    surfaces.sessionType.name,
                    style: const TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.bold,
                      color: AppColors.textPrimary,
                    ),
                  ),
                ),
              ],
            ),
            children: [
              for (final tab in windows)
                _Tab(
                  id: 'terminal-window-${tab.id}',
                  tooltip: tab.id,
                  label: tab.name.trim().isEmpty ? tab.id : tab.name,
                  selected: identical(window, tab),
                  prefix: const Icon(
                    Icons.terminal,
                    size: 13,
                    color: AppColors.textSecondary,
                  ),
                  onTap: () => onWindowSelected(tab),
                ),
            ],
          ),
          _Strip(
            key: const ValueKey('terminal-pane-strip'),
            trailing: chatToggle,
            children: [
              for (final (i, pane) in window.panes.indexed) ...[
                _Tab(
                  id: 'terminal-tab-${pane.id}',
                  tooltip: pane.id,
                  label:
                      (closingTab?.paneId == pane.id
                          ? closingTab?.progressLabel
                          : null) ??
                      (pane.command.trim().isEmpty
                          ? (pane.tabName.trim().isEmpty
                                ? 'pane'
                                : pane.tabName)
                          : pane.command),
                  prefix: Text(
                    '${i + 1} ·',
                    style: const TextStyle(
                      fontSize: 12,
                      color: AppColors.textSecondary,
                    ),
                  ),
                  selected: pane.id == selected.id,
                  onTap: () => onSelected(pane),
                ),
                Semantics(
                  identifier: 'close-terminal-tab-${pane.id}',
                  child: IconButton(
                    style: IconButton.styleFrom(
                      minimumSize: const Size.square(AppSizes.minTouchTarget),
                    ),
                    tooltip:
                        closingTab?.paneId == pane.id &&
                            closingTab?.progressLabel != null
                        ? context.tr(closingTab!.progressLabel!)
                        : context.tr('탭 닫기'),
                    onPressed: onClose == null ? null : () => onClose!(pane),
                    icon:
                        closingTab?.paneId == pane.id &&
                            closingTab?.progressLabel != null
                        ? Semantics(
                            label: context.tr(closingTab!.progressLabel!),
                            child: const SizedBox.square(
                              dimension: 12,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            ),
                          )
                        : Icon(
                            Icons.close,
                            size: 13,
                            color: onClose == null
                                ? AppColors.textMuted
                                : AppColors.textSecondary,
                          ),
                  ),
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }
}

class _Strip extends StatelessWidget {
  const _Strip({super.key, required this.children, required this.trailing});
  final List<Widget> children;
  final Widget trailing;

  @override
  Widget build(BuildContext context) => Container(
    height: AppSizes.minTouchTarget,
    foregroundDecoration: const BoxDecoration(
      border: Border(bottom: BorderSide(color: AppColors.borderStrong)),
    ),
    child: Row(
      children: [
        Expanded(
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 5),
            child: Row(children: children),
          ),
        ),
        trailing,
      ],
    ),
  );
}

class _Tab extends StatefulWidget {
  const _Tab({
    required this.id,
    required this.tooltip,
    required this.label,
    required this.prefix,
    required this.selected,
    required this.onTap,
  });
  final String id;
  final String tooltip;
  final String label;
  final Widget prefix;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_Tab> createState() => _TabState();
}

class _TabState extends State<_Tab> {
  @override
  void initState() {
    super.initState();
    if (widget.selected) _reveal();
  }

  @override
  void didUpdateWidget(_Tab oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.selected && (!oldWidget.selected || oldWidget.id != widget.id)) {
      _reveal();
    }
  }

  void _reveal() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted && widget.selected) {
      final box = context.findRenderObject();
      if (box != null) {
        Scrollable.of(context).position.ensureVisible(
          box,
          alignmentPolicy: ScrollPositionAlignmentPolicy.explicit,
          alignment: 0.5,
        );
      }
    }
  });

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: widget.id,
    selected: widget.selected,
    button: true,
    child: Tooltip(
      message: widget.tooltip,
      child: InkWell(
        onTap: widget.onTap,
        child: SizedBox(
          height: AppSizes.minTouchTarget,
          child: Center(
            child: Container(
              constraints: const BoxConstraints(maxWidth: 156),
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 5),
              decoration: BoxDecoration(
                color: widget.selected
                    ? AppColors.buttonNeutral
                    : Colors.transparent,
                borderRadius: BorderRadius.circular(5),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  widget.prefix,
                  const SizedBox(width: 4),
                  Flexible(
                    child: Text(
                      widget.label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 12,
                        color: widget.selected
                            ? AppColors.textPrimary
                            : AppColors.textSecondary,
                        fontWeight: widget.selected
                            ? FontWeight.w600
                            : FontWeight.normal,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
