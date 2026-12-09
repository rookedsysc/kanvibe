import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/l10n/app_localizations.dart';
import '../domain/chat_tab.dart';
import '../../../common/constants/app_theme.dart';

/// 탭 줄의 `+`로 만들 탭
enum NewTabKind { shell, chat }

/// 셸 탭과 새 채팅 가운데 무엇을 만들지 고른다. 고르지 않고 닫으면 null이다
Future<NewTabKind?> showNewTabKindSheet(BuildContext context) =>
    showModalBottomSheet<NewTabKind>(
      context: context,
      showDragHandle: true,
      builder: (sheetContext) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Semantics(
              identifier: 'new-tab-shell',
              child: ListTile(
                leading: const Icon(Icons.terminal),
                title: Text(sheetContext.tr('셸 탭')),
                onTap: () => Navigator.of(sheetContext).pop(NewTabKind.shell),
              ),
            ),
            Semantics(
              identifier: 'new-tab-chat',
              child: ListTile(
                leading: const Icon(Icons.smart_toy_outlined),
                title: Text(sheetContext.tr('새 채팅')),
                subtitle: Text(sheetContext.tr('터미널 없이 Claude·Codex와 대화합니다')),
                onTap: () => Navigator.of(sheetContext).pop(NewTabKind.chat),
              ),
            ),
          ],
        ),
      ),
    );

/// 채팅 탭을 닫기 전에 묻는다. 닫으면 데스크탑이 CLI를 멈추고, 응답 중이면 그 응답도 멈춘다
Future<bool> confirmChatTabClose(BuildContext context, ChatTab tab) async {
  final isConfirmed = await showDialog<bool>(
    context: context,
    builder: (dialogContext) => AlertDialog(
      backgroundColor: context.colors.bgSurface,
      title: Text(
        dialogContext.tr(tab.isWorking ? '응답을 만드는 중입니다' : '채팅 탭을 닫을까요?'),
      ),
      content: Text(
        dialogContext.tr(
          tab.isWorking
              ? '탭을 닫으면 지금 응답을 멈춥니다. 닫을까요?'
              : 'CLI를 멈추고 탭을 닫습니다. 대화 기록은 채팅 History에 남습니다.',
        ),
      ),
      actions: [
        OutlinedButton(
          style: dialogCancelButtonStyle(context),
          onPressed: () => Navigator.of(dialogContext).pop(false),
          child: Text(dialogContext.tr('취소')),
        ),
        TextButton(
          onPressed: () => Navigator.of(dialogContext).pop(true),
          style: TextButton.styleFrom(foregroundColor: AppColors.statusError),
          child: Text(dialogContext.tr('닫기')),
        ),
      ],
    ),
  );
  return isConfirmed ?? false;
}
