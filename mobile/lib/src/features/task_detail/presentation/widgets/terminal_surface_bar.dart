import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_sizes.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../../chat_tabs/domain/chat_tab.dart';
import '../../../chat_tabs/presentation/chat_tab_view.dart';
import '../../domain/mirror_pane.dart';
import '../../../board/presentation/widgets/mobile_shell_theme.dart';

class TerminalSurfaceBar extends StatelessWidget {
  const TerminalSurfaceBar({
    this.branchLabel,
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
    this.chatTabs = const [],
    this.selectedChatTabId,
    this.onChatTabSelected,
    this.onChatTabClose,
    super.key,
  });

  final String? branchLabel;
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

  /// 데스크탑 New chat 탭. 터미널 탭 뒤에 이어 보인다
  final List<ChatTab> chatTabs;

  /// 고른 채팅 탭. 있으면 터미널 탭은 고르지 않은 것으로 그리고 pane 줄을 숨긴다
  final String? selectedChatTabId;
  final ValueChanged<ChatTab>? onChatTabSelected;
  final ValueChanged<ChatTab>? onChatTabClose;

  String _windowLabel(BuildContext context, MirrorTab tab, int index) {
    final name = tab.name;
    if (name.trim().isNotEmpty && name != '$index' && name != '${index + 1}') {
      return name;
    }
    return index == 0
        ? context.tr('작업 세션')
        : context.tr('셸 {index}', {'index': index + 1});
  }

  @override
  Widget build(BuildContext context) {
    final windows = surfaces.tabs.where((tab) => tab.panes.isNotEmpty);
    final window = windows.firstWhere((tab) => tab.panes.contains(selected));
    final isChatTabSelected = selectedChatTabId != null;
    return Material(
      color: AppColors.terminalChrome,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          LayoutBuilder(
            builder: (context, constraints) {
              final branch = branchLabel;
              return _Strip(
                key: const ValueKey('terminal-window-strip'),
                windowStrip: true,
                trailing: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      surfaces.sessionType.name,
                      style: TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 11,
                        fontWeight: FontWeight.bold,
                        color: context.shellHoverText,
                      ),
                    ),
                    if (constraints.maxWidth > 520 && branch != null) ...[
                      const SizedBox(width: 8),
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 150),
                        child: Text(
                          branch,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 11,
                            color: context.shellSecondary,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
                actions: [
                  Semantics(
                    identifier: 'create-terminal-tab',
                    child: IconButton(
                      tooltip: context.tr(
                        isCreating ? '터미널 추가 중…' : '터미널 탭 추가',
                      ),
                      onPressed: onCreate,
                      icon: isCreating
                          ? const SizedBox.square(
                              dimension: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : Icon(
                              Icons.add,
                              size: 16,
                              color: context.shellSecondary,
                            ),
                    ),
                  ),
                  if (windows.length > 1 && !isChatTabSelected)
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
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              )
                            : Icon(
                                Icons.close,
                                size: 15,
                                color: context.shellSecondary,
                              ),
                      ),
                    ),
                ],
                children: [
                  for (final (index, tab) in windows.indexed)
                    _Tab(
                      id: 'terminal-window-${tab.id}',
                      tooltip: tab.name.isEmpty
                          ? tab.id
                          : '${tab.name} (${tab.id})',
                      label: _windowLabel(context, tab, index),
                      selected: identical(window, tab) && !isChatTabSelected,
                      prefix: Icon(
                        Icons.terminal,
                        size: 14,
                        color: identical(window, tab) && !isChatTabSelected
                            ? context.shellHoverText
                            : context.shellSecondary,
                      ),
                      onTap: () => onWindowSelected(tab),
                    ),
                  for (final chatTab in chatTabs) ...[
                    _Tab(
                      id: 'chat-tab-${chatTab.id}',
                      tooltip: chatTab.provider.label,
                      label: chatTab.title.isEmpty
                          ? context.tr('새 채팅')
                          : chatTab.title,
                      selected: chatTab.id == selectedChatTabId,
                      prefix: Icon(
                        Icons.smart_toy_outlined,
                        size: 14,
                        color: chatTabProviderColor(chatTab.provider),
                      ),
                      onTap: () => onChatTabSelected?.call(chatTab),
                    ),
                    Semantics(
                      identifier: 'close-chat-tab-${chatTab.id}',
                      child: IconButton(
                        tooltip: context.tr('채팅 탭 닫기'),
                        onPressed: onChatTabClose == null
                            ? null
                            : () => onChatTabClose!(chatTab),
                        icon: Icon(
                          Icons.close,
                          size: 13,
                          color: context.shellSecondary,
                        ),
                      ),
                    ),
                  ],
                ],
              );
            },
          ),
          if (!isChatTabSelected)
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
                        pane.displayName,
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
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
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
  const _Strip({
    super.key,
    required this.children,
    required this.trailing,
    this.windowStrip = false,
    this.actions = const [],
  });
  final bool windowStrip;
  final List<Widget> actions;
  final List<Widget> children;
  final Widget trailing;

  @override
  Widget build(BuildContext context) => Container(
    height: AppSizes.minTouchTarget,
    color: windowStrip ? context.shellPanel : null,
    padding: windowStrip ? const EdgeInsets.symmetric(horizontal: 7) : null,
    foregroundDecoration: BoxDecoration(
      border: Border(
        bottom: BorderSide(
          color: windowStrip ? context.shellEdge : AppColors.borderStrong,
        ),
      ),
    ),
    child: Row(
      children: [
        Expanded(
          child: Row(
            children: [
              Flexible(
                fit: windowStrip ? FlexFit.loose : FlexFit.tight,
                child: SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  padding: windowStrip
                      ? EdgeInsets.zero
                      : const EdgeInsets.symmetric(horizontal: 5),
                  child: Row(spacing: windowStrip ? 3 : 0, children: children),
                ),
              ),
              ...actions,
            ],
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

  /// 고른 탭이 줄 밖으로 잘렸을 때만 가까운 끝에 맞춰 끌어온다. 다 보이는 탭을 고르면 줄이 움직이지 않아 손가락 아래 탭이 바뀌지 않는다
  void _reveal() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted && widget.selected) {
      final box = context.findRenderObject();
      if (box != null) {
        final position = Scrollable.of(context).position;
        position.ensureVisible(
          box,
          alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
        );
        position.ensureVisible(
          box,
          alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtStart,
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
              padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 5),
              decoration: BoxDecoration(
                color: widget.selected
                    ? context.shellHover
                    : Colors.transparent,
                borderRadius: BorderRadius.circular(5),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  widget.prefix,
                  const SizedBox(width: 5),
                  Flexible(
                    child: Text(
                      widget.label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 12,
                        color: widget.selected
                            ? context.shellHoverText
                            : context.shellSecondary,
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
