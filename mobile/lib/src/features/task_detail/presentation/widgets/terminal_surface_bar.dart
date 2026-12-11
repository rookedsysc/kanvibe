import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_sizes.dart';
import '../../../../common/constants/app_theme.dart';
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
    required this.onOverviewOpened,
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

  /// 폰 한 줄 끝의 탭 개요 버튼. 모든 탭의 분할 모양을 담은 시트를 연다
  final VoidCallback onOverviewOpened;

  @override
  Widget build(BuildContext context) {
    final windows = surfaces.tabs.where((tab) => tab.panes.isNotEmpty);
    final window = windows.firstWhere((tab) => tab.panes.contains(selected));
    final isChatTabSelected = selectedChatTabId != null;
    return Material(
      color: AppColors.terminalChrome,
      child: LayoutBuilder(
        builder: (context, constraints) => isTabletLayout(constraints)
            ? _buildWindowAndPaneRows(
                context,
                constraints,
                windows,
                window,
                isChatTabSelected,
              )
            : _buildSingleRow(context, windows, window, isChatTabSelected),
      ),
    );
  }

  /// 폰은 세로 공간이 좁아 탭과 pane을 한 줄에 둔다. 지금 탭만 pane 칩을 펼치고 다른 탭은 이름과 pane 수로 접는다
  Widget _buildSingleRow(
    BuildContext context,
    Iterable<MirrorTab> windows,
    MirrorTab window,
    bool isChatTabSelected,
  ) => _Strip(
    key: const ValueKey('terminal-window-strip'),
    windowStrip: true,
    actions: [_buildCreateButton(context)],
    trailing: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!isChatTabSelected) chatToggle,
        _OverviewButton(
          windowCount: windows.length,
          onPressed: onOverviewOpened,
        ),
      ],
    ),
    children: [
      for (final (index, tab) in windows.indexed)
        if (identical(window, tab) && !isChatTabSelected)
          _CurrentWindowGroup(
            children: [
              _buildWindowTab(
                context,
                tab,
                index,
                isSelected: true,
                canClose: windows.length > 1,
              ),
              ..._buildPaneTabs(context, tab),
            ],
          )
        else
          _buildWindowTab(
            context,
            tab,
            index,
            isSelected: false,
            canClose: windows.length > 1,
            paneCount: tab.panes.length,
          ),
      ..._buildChatTabs(context),
    ],
  );

  /// 태블릿은 탭 줄 아래에 고른 탭의 pane 줄을 따로 둔다
  Widget _buildWindowAndPaneRows(
    BuildContext context,
    BoxConstraints constraints,
    Iterable<MirrorTab> windows,
    MirrorTab window,
    bool isChatTabSelected,
  ) {
    final branch = branchLabel;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        _Strip(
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
            _buildCreateButton(context),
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
                          child: CircularProgressIndicator(strokeWidth: 2),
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
              _buildWindowTab(
                context,
                tab,
                index,
                isSelected: identical(window, tab) && !isChatTabSelected,
                canClose: windows.length > 1,
              ),
            ..._buildChatTabs(context),
          ],
        ),
        // pane 줄은 앱 테마와 상관없이 어두운 터미널 배경 위에 그려지므로, 탭 글자색도 어두운 테마 값을 쓴다
        if (!isChatTabSelected)
          Theme(
            data: buildAppTheme(Brightness.dark),
            child: _Strip(
              key: const ValueKey('terminal-pane-strip'),
              trailing: chatToggle,
              children: _buildPaneTabs(context, window),
            ),
          ),
      ],
    );
  }

  Widget _buildCreateButton(BuildContext context) => Semantics(
    identifier: 'create-terminal-tab',
    child: IconButton(
      tooltip: context.tr(isCreating ? '터미널 추가 중…' : '터미널 탭 추가'),
      onPressed: onCreate,
      icon: isCreating
          ? const SizedBox.square(
              dimension: 14,
              child: CircularProgressIndicator(strokeWidth: 2),
            )
          : Icon(Icons.add, size: 16, color: context.shellSecondary),
    ),
  );

  /// [paneCount]를 주면 접힌 탭으로 보고 이름 뒤에 pane 수를 붙인다(pane이 하나면 붙이지 않는다).
  /// 탭 이름을 길게 누르면 그 탭을 pane째 닫는다. 칩의 닫기는 pane 하나만 닫으므로 누르는 대상을 이름과 칩으로 나눈다.
  /// 마지막 탭은 닫지 않는다
  Widget _buildWindowTab(
    BuildContext context,
    MirrorTab tab,
    int index, {
    required bool isSelected,
    required bool canClose,
    int? paneCount,
  }) => _Tab(
    id: 'terminal-window-${tab.id}',
    tooltip: tab.name.isEmpty ? tab.id : '${tab.name} (${tab.id})',
    label: terminalWindowLabel(context, tab, index),
    selected: isSelected,
    prefix: Icon(
      Icons.terminal,
      size: 14,
      color: isSelected ? context.shellHoverText : context.shellSecondary,
    ),
    suffix: paneCount != null && paneCount > 1
        ? Text(
            '$paneCount',
            style: const TextStyle(
              fontFamily: 'monospace',
              fontSize: 11,
              color: AppColors.textMuted,
            ),
          )
        : null,
    onTap: () => onWindowSelected(tab),
    onLongPress: canClose && onWindowClose != null && !isClosingWindow
        ? () => onWindowClose!(tab)
        : null,
    longPressHint: context.tr('탭 닫기'),
  );

  List<Widget> _buildChatTabs(BuildContext context) => [
    for (final chatTab in chatTabs) ...[
      _Tab(
        id: 'chat-tab-${chatTab.id}',
        tooltip: chatTab.provider.label,
        label: chatTab.title.isEmpty ? context.tr('새 채팅') : chatTab.title,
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
          icon: Icon(Icons.close, size: 13, color: context.shellSecondary),
        ),
      ),
    ],
  ];

  List<Widget> _buildPaneTabs(BuildContext context, MirrorTab window) => [
    for (final (i, pane) in window.panes.indexed) ...[
      _Tab(
        id: 'terminal-tab-${pane.id}',
        tooltip: pane.id,
        label:
            (closingTab?.paneId == pane.id
                ? closingTab?.progressLabel
                : null) ??
            pane.displayName(i + 1),
        // 이름 없는 pane은 라벨이 이미 `Pane N`이라 번호를 앞에 또 붙이지 않는다
        prefix: pane.name == null
            ? null
            : Text(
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
              closingTab?.paneId == pane.id && closingTab?.progressLabel != null
              ? context.tr(closingTab!.progressLabel!)
              : context.tr('탭 닫기'),
          onPressed: onClose == null ? null : () => onClose!(pane),
          icon:
              closingTab?.paneId == pane.id && closingTab?.progressLabel != null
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
  ];
}

/// 탭 줄과 탭 개요 시트가 같은 이름을 쓴다. 멀티플렉서가 붙인 번호 이름이면 순서로 이름을 짓는다
String terminalWindowLabel(BuildContext context, MirrorTab tab, int index) {
  final name = tab.name;
  if (name.trim().isNotEmpty && name != '$index' && name != '${index + 1}') {
    return name;
  }
  return index == 0
      ? context.tr('작업 세션')
      : context.tr('셸 {index}', {'index': index + 1});
}

/// 지금 탭과 그 pane 칩을 brand 틴트 상자로 묶어 다른 탭과 구분한다. 데스크톱 탭 바의 지금 탭 상자와 같은 색이다
class _CurrentWindowGroup extends StatelessWidget {
  const _CurrentWindowGroup({required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Container(
    key: const ValueKey('terminal-current-window-group'),
    padding: const EdgeInsets.only(right: 2),
    decoration: BoxDecoration(
      color: AppColors.brandSubtle,
      borderRadius: BorderRadius.circular(8),
    ),
    // 테두리가 칩 높이를 깎으면 닫기 버튼이 최소 터치 크기 아래로 줄어들어 위에 겹쳐 그린다
    foregroundDecoration: BoxDecoration(
      border: Border.all(color: AppColors.brandPrimary.withValues(alpha: 0.62)),
      borderRadius: BorderRadius.circular(8),
    ),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        // 상자 배경이 옅어도 지금 탭이 어디서 시작하는지 보이는 왼쪽 막대
        Container(
          width: 3,
          height: AppSizes.minTouchTarget,
          decoration: const BoxDecoration(
            color: AppColors.brandPrimary,
            borderRadius: BorderRadius.horizontal(left: Radius.circular(8)),
          ),
        ),
        const SizedBox(width: 2),
        ...children,
      ],
    ),
  );
}

/// iOS 탭 전환 버튼처럼 테두리 안에 탭 수를 보인다
class _OverviewButton extends StatelessWidget {
  const _OverviewButton({required this.windowCount, required this.onPressed});
  final int windowCount;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'terminal-tab-overview',
    child: IconButton(
      tooltip: context.tr('모든 터미널 탭 보기'),
      onPressed: onPressed,
      icon: Container(
        constraints: const BoxConstraints(minWidth: 22),
        height: 22,
        padding: const EdgeInsets.symmetric(horizontal: 4),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          border: Border.all(color: context.shellSecondary, width: 1.6),
          borderRadius: BorderRadius.circular(6),
        ),
        child: Text(
          '$windowCount',
          style: TextStyle(
            fontFamily: 'monospace',
            fontSize: 11,
            fontWeight: FontWeight.bold,
            color: context.shellHoverText,
          ),
        ),
      ),
    ),
  );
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
    this.prefix,
    required this.selected,
    required this.onTap,
    this.onLongPress,
    this.longPressHint,
    this.suffix,
  });
  final String id;
  final String tooltip;
  final String label;
  final Widget? prefix;
  final bool selected;
  final VoidCallback onTap;
  final VoidCallback? onLongPress;

  /// 스크린 리더가 길게 누르기 동작 이름으로 읽는다
  final String? longPressHint;

  /// 이름 뒤에 붙는 작은 표시. 접힌 탭의 pane 수에 쓴다
  final Widget? suffix;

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
    onLongPressHint: widget.onLongPress == null ? null : widget.longPressHint,
    child: Tooltip(
      message: widget.tooltip,
      // 길게 누르기를 쓰는 탭에서는 툴팁이 같은 손짓을 가로채지 않게 한다
      triggerMode: widget.onLongPress == null
          ? null
          : TooltipTriggerMode.manual,
      child: InkWell(
        onTap: widget.onTap,
        onLongPress: widget.onLongPress,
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
                  if (widget.prefix case final prefix?) ...[
                    prefix,
                    const SizedBox(width: 5),
                  ],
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
                  if (widget.suffix case final suffix?) ...[
                    const SizedBox(width: 5),
                    suffix,
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
