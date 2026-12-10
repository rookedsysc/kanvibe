import 'dart:math' as math;

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../../board/presentation/widgets/mobile_shell_theme.dart';
import '../../domain/mirror_pane.dart';
import 'terminal_surface_bar.dart';

/// 분할 모양 카드의 높이. 좌우로 나뉜 pane 두 개가 이름과 명령을 두 줄씩 담을 만큼이다
const _minimapHeight = 132.0;
const _cellGap = 3.0;

/// iOS 시트처럼 아래에서 올라오며 뒤 화면을 줄여 밀어낸다. 알림 센터와 같은 방식으로 루트 내비게이터에 띄운다.
/// 시트는 연 순간의 탭 목록을 보인다. 고른 동작은 시트를 닫은 뒤 화면에 돌려주므로 확인 창은 터미널 화면 위에 뜬다
Future<void> showTerminalTabOverview(
  BuildContext context, {
  required TaskSurfaces surfaces,
  required String selectedPaneId,
  required ValueChanged<MirrorPane> onPaneSelected,
  required VoidCallback? onCreate,
  required ValueChanged<MirrorTab>? onWindowClose,
}) => Navigator.of(context, rootNavigator: true).push(
  CupertinoSheetRoute<void>(
    showDragHandle: true,
    scrollableBuilder: (_, scrollController) => TerminalTabOverviewSheet(
      scrollController: scrollController,
      surfaces: surfaces,
      selectedPaneId: selectedPaneId,
      onPaneSelected: onPaneSelected,
      onCreate: onCreate,
      onWindowClose: onWindowClose,
    ),
  ),
);

class TerminalTabOverviewSheet extends StatelessWidget {
  const TerminalTabOverviewSheet({
    required this.scrollController,
    required this.surfaces,
    required this.selectedPaneId,
    required this.onPaneSelected,
    required this.onCreate,
    required this.onWindowClose,
    super.key,
  });

  final ScrollController scrollController;
  final TaskSurfaces surfaces;
  final String selectedPaneId;
  final ValueChanged<MirrorPane> onPaneSelected;
  final VoidCallback? onCreate;
  final ValueChanged<MirrorTab>? onWindowClose;

  /// 시트를 먼저 닫고 동작을 넘긴다. 시트가 열린 채 확인 창이 뜨면 시트 뒤에 가려진다
  void _closeThen(BuildContext context, VoidCallback action) {
    Navigator.of(context).pop();
    action();
  }

  @override
  Widget build(BuildContext context) {
    final windows = surfaces.tabs.where((tab) => tab.panes.isNotEmpty).toList();
    final paneCount = windows.fold(0, (sum, tab) => sum + tab.panes.length);
    final canCloseWindow = onWindowClose != null && windows.length > 1;
    return Material(
      color: context.shellPanel,
      child: Column(
        children: [
          _OverviewNavigationBar(
            onCreate: onCreate == null
                ? null
                : () => _closeThen(context, onCreate!),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 10),
            child: Align(
              alignment: Alignment.centerLeft,
              child: Text(
                context.tr('탭 {tabs}개 · pane {panes}개', {
                  'tabs': windows.length,
                  'panes': paneCount,
                }),
                style: TextStyle(fontSize: 13, color: context.shellSecondary),
              ),
            ),
          ),
          Expanded(
            child: ListView.separated(
              controller: scrollController,
              // 시트는 화면 아래 끝까지 닿으므로 마지막 카드가 홈 표시줄에 가리지 않게 아래 안전 영역을 더한다
              padding: EdgeInsets.fromLTRB(
                12,
                0,
                12,
                20 + MediaQuery.paddingOf(context).bottom,
              ),
              physics: const AlwaysScrollableScrollPhysics(),
              itemCount: windows.length,
              separatorBuilder: (_, _) => const SizedBox(height: 12),
              itemBuilder: (context, index) => _WindowCard(
                window: windows[index],
                label: terminalWindowLabel(context, windows[index], index),
                selectedPaneId: selectedPaneId,
                onPaneSelected: (pane) =>
                    _closeThen(context, () => onPaneSelected(pane)),
                onClose: canCloseWindow
                    ? () => _closeThen(
                        context,
                        () => onWindowClose!(windows[index]),
                      )
                    : null,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// iOS 내비게이션 막대처럼 왼쪽에 추가, 가운데 제목, 오른쪽에 완료를 둔다
class _OverviewNavigationBar extends StatelessWidget {
  const _OverviewNavigationBar({required this.onCreate});
  final VoidCallback? onCreate;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 52,
    child: Row(
      children: [
        Expanded(
          child: Align(
            alignment: Alignment.centerLeft,
            child: Semantics(
              identifier: 'terminal-overview-create',
              child: TextButton.icon(
                onPressed: onCreate,
                icon: const Icon(Icons.add, size: 18),
                label: Text(context.tr('새 탭')),
              ),
            ),
          ),
        ),
        Text(
          context.tr('터미널 탭'),
          style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w600),
        ),
        Expanded(
          child: Align(
            alignment: Alignment.centerRight,
            child: Semantics(
              identifier: 'terminal-overview-done',
              child: TextButton(
                onPressed: () => Navigator.of(context).pop(),
                child: Text(
                  context.tr('완료'),
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
              ),
            ),
          ),
        ),
      ],
    ),
  );
}

class _WindowCard extends StatelessWidget {
  const _WindowCard({
    required this.window,
    required this.label,
    required this.selectedPaneId,
    required this.onPaneSelected,
    required this.onClose,
  });

  final MirrorTab window;
  final String label;
  final String selectedPaneId;
  final ValueChanged<MirrorPane> onPaneSelected;
  final VoidCallback? onClose;

  @override
  Widget build(BuildContext context) {
    final isCurrent = window.panes.any((pane) => pane.id == selectedPaneId);
    return Semantics(
      identifier: 'terminal-overview-window-${window.id}',
      selected: isCurrent,
      container: true,
      child: Container(
        padding: const EdgeInsets.fromLTRB(8, 4, 8, 8),
        decoration: BoxDecoration(
          color: AppColors.taskDockBackground,
          borderRadius: BorderRadius.circular(14),
          border: Border.all(
            color: isCurrent ? AppColors.brandPrimary : context.shellEdge,
            width: isCurrent ? 2 : 1,
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              height: 40,
              child: Row(
                children: [
                  const SizedBox(width: 4),
                  Icon(Icons.terminal, size: 14, color: context.shellSecondary),
                  const SizedBox(width: 6),
                  Flexible(
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  const SizedBox(width: 6),
                  Text(
                    context.tr('pane {count}개', {'count': window.panes.length}),
                    style: const TextStyle(
                      fontSize: 11,
                      color: AppColors.textMuted,
                    ),
                  ),
                  const Spacer(),
                  if (onClose != null)
                    Semantics(
                      identifier: 'close-terminal-window-${window.id}',
                      child: IconButton(
                        tooltip: context.tr('터미널 탭 닫기'),
                        onPressed: onClose,
                        icon: Icon(
                          Icons.close,
                          size: 16,
                          color: context.shellSecondary,
                        ),
                      ),
                    ),
                ],
              ),
            ),
            SizedBox(
              height: _minimapHeight,
              child: _PaneMinimap(
                window: window,
                selectedPaneId: selectedPaneId,
                onPaneSelected: onPaneSelected,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// 데스크탑의 분할 배치를 줄여 그린다. 좌표가 없는 세션은 pane을 위아래로 같은 높이로 쌓는다
class _PaneMinimap extends StatelessWidget {
  const _PaneMinimap({
    required this.window,
    required this.selectedPaneId,
    required this.onPaneSelected,
  });

  final MirrorTab window;
  final String selectedPaneId;
  final ValueChanged<MirrorPane> onPaneSelected;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: AppColors.terminalBg,
      borderRadius: BorderRadius.circular(8),
    ),
    child: LayoutBuilder(
      builder: (context, constraints) {
        final cells = paneMinimapRects(window.panes, constraints.biggest);
        return Stack(
          children: [
            for (final (index, pane) in window.panes.indexed)
              Positioned.fromRect(
                rect: cells[index].deflate(_cellGap),
                child: _PaneCell(
                  pane: pane,
                  number: index + 1,
                  isSelected: pane.id == selectedPaneId,
                  onTap: () => onPaneSelected(pane),
                ),
              ),
          ],
        );
      },
    ),
  );
}

/// pane 좌표를 [area] 크기로 줄인 칸 목록. 좌표가 하나라도 비어 있으면 위아래로 같은 높이로 쌓는다
@visibleForTesting
List<Rect> paneMinimapRects(List<MirrorPane> panes, Size area) {
  final right = panes.fold(
    0,
    (edge, pane) => math.max(edge, pane.left + pane.width),
  );
  final bottom = panes.fold(
    0,
    (edge, pane) => math.max(edge, pane.top + pane.height),
  );
  final hasLayout =
      right > 0 &&
      bottom > 0 &&
      panes.every((pane) => pane.width > 0 && pane.height > 0);
  if (!hasLayout) {
    final rowHeight = area.height / panes.length;
    return [
      for (var index = 0; index < panes.length; index++)
        Rect.fromLTWH(0, rowHeight * index, area.width, rowHeight),
    ];
  }
  final scaleX = area.width / right;
  final scaleY = area.height / bottom;
  return [
    for (final pane in panes)
      Rect.fromLTWH(
        pane.left * scaleX,
        pane.top * scaleY,
        pane.width * scaleX,
        pane.height * scaleY,
      ),
  ];
}

/// pane 칸. 첫 줄은 pane 이름, 사용자가 이름을 붙였으면 둘째 줄에 실행 명령을 보인다
class _PaneCell extends StatelessWidget {
  const _PaneCell({
    required this.pane,
    required this.number,
    required this.isSelected,
    required this.onTap,
  });

  final MirrorPane pane;
  final int number;
  final bool isSelected;
  final VoidCallback onTap;

  /// 붙인 이름이 있고 실행 명령이 그 이름과 다를 때만 명령을 따로 보인다
  String? get _commandLine {
    final command = pane.command.trim();
    if (command.isEmpty || command == pane.displayName) return null;
    return command;
  }

  @override
  Widget build(BuildContext context) {
    final command = _commandLine;
    return Semantics(
      identifier: 'terminal-overview-pane-${pane.id}',
      selected: isSelected,
      button: true,
      child: Material(
        color: isSelected ? AppColors.brandSubtle : const Color(0xff1e2129),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(6),
          side: BorderSide(
            color: isSelected
                ? AppColors.brandPrimary
                : const Color(0xff2c2f38),
            width: isSelected ? 1.5 : 1,
          ),
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(8, 6, 8, 6),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Text(
                      '$number',
                      style: TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 11,
                        color: isSelected
                            ? const Color(0xff9cc2ff)
                            : AppColors.textMuted,
                      ),
                    ),
                    const SizedBox(width: 6),
                    Flexible(
                      child: Text(
                        pane.displayName,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 12,
                          fontWeight: FontWeight.w600,
                          color: isSelected
                              ? AppColors.textPrimary
                              : AppColors.textSecondary,
                        ),
                      ),
                    ),
                  ],
                ),
                if (command != null) ...[
                  const SizedBox(height: 3),
                  Flexible(
                    child: Text(
                      command,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 10,
                        height: 1.4,
                        color: AppColors.textMuted,
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
