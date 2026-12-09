import 'package:flutter/material.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../chat_history/domain/chat_history.dart';
import '../../../chat_history/presentation/chat_transcript_rows.dart';

/// 세션 그래프 카드의 대화. pane 채팅과 같은 줄 위젯을 작게 줄여 그리고, 넘치면 위쪽을 잘라
/// 맨 아래까지 내린 채팅처럼 마지막 줄들이 보인다. 상태를 지켜보는 카드라 줄을 누를 수는 없다
class GraphTranscriptPreview extends StatelessWidget {
  const GraphTranscriptPreview({
    required this.messages,
    required this.provider,
    required this.taskId,
    this.sessionId,
    super.key,
  });

  /// 채팅 화면 대비 카드 안 대화의 크기
  static const scale = 0.72;

  /// 최신순 메시지
  final List<ChatMessage> messages;
  final String provider;
  final String taskId;
  final String? sessionId;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final rows = chatTranscriptRows(messages).reversed;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: theme.scaffoldBackgroundColor,
        borderRadius: BorderRadius.circular(5),
      ),
      child: ClipRect(
        child: messages.isEmpty
            ? Align(
                alignment: Alignment.bottomLeft,
                child: Padding(
                  padding: const EdgeInsets.all(6),
                  child: Text(
                    context.tr('출력을 확인할 수 없습니다.'),
                    style: theme.textTheme.labelSmall,
                  ),
                ),
              )
            : LayoutBuilder(
                builder: (context, constraints) {
                  final chatWidth = constraints.maxWidth / scale;
                  return OverflowBox(
                    alignment: Alignment.bottomLeft,
                    minWidth: chatWidth,
                    maxWidth: chatWidth,
                    minHeight: 0,
                    maxHeight: double.infinity,
                    child: Transform.scale(
                      scale: scale,
                      alignment: Alignment.bottomLeft,
                      child: IgnorePointer(
                        // pane 채팅 목록과 같은 여백이다. 오른쪽에 붙는 사용자 말풍선이 카드 가장자리에 잘리지 않는다
                        child: Padding(
                          padding: const EdgeInsets.fromLTRB(12, 8, 12, 8),
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              for (final row in rows)
                                row.render(
                                  provider: provider,
                                  taskId: taskId,
                                  sessionId: sessionId,
                                ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
      ),
    );
  }
}
