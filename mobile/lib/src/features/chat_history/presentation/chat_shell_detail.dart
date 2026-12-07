import 'package:flutter/material.dart';
import 'package:flutter_highlight/themes/atom-one-dark.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_theme.dart';
import '../domain/chat_history.dart';
import 'shell_command_highlight.dart';

/// 셸 도구 카드를 펼친 본문. 실행한 명령을 `$ 명령`으로 터미널처럼 칠하고, 그 아래에 결과를 그대로 둔다.
/// 채팅 코드 블록과 같은 어두운 터미널 바탕을 써서 명령과 결과를 대화 글과 구분한다
class ChatShellDetail extends StatelessWidget {
  const ChatShellDetail({
    required this.activity,
    required this.fullText,
    super.key,
  });

  final ChatToolActivity activity;

  /// 결과 위치(`outputStart`)가 가리키는 메시지 전체 글
  final String fullText;

  @override
  Widget build(BuildContext context) {
    final primary = monoStyle(fontSize: 12, color: AppColors.textPrimary);
    final prompt = monoStyle(fontSize: 12, color: AppColors.textMuted);
    final output = activity
        .outputOf(fullText)
        .replaceFirst(RegExp(r'^\n+'), '')
        .replaceFirst(RegExp(r'\n+$'), '');
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: AppColors.terminalChrome,
        borderRadius: BorderRadius.circular(6),
      ),
      child: SelectableText.rich(
        TextSpan(
          style: primary,
          children: [
            for (final (index, command) in activity.commands.indexed) ...[
              if (index > 0) const TextSpan(text: '\n'),
              TextSpan(text: r'$ ', style: prompt),
              for (final span in highlightShellCommand(
                command.replaceFirst(RegExp(r'\n+$'), ''),
              ))
                TextSpan(
                  text: span.text,
                  style: span.highlightClass == null
                      ? null
                      : atomOneDarkTheme[span.highlightClass!.themeClassName],
                ),
            ],
            if (output.isNotEmpty) TextSpan(text: '\n\n$output'),
          ],
        ),
      ),
    );
  }
}
