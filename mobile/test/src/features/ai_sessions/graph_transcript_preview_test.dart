import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/presentation/widgets/graph_transcript_preview.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_history.dart';

void main() {
  // 카드 높이를 넘는 대화는 맨 아래까지 내린 채팅처럼 최신 줄이 카드 안에 보이고, 오래된 줄은 위로 잘린다
  testWidgets(
    'an overflowing transcript shows its newest rows and clips the top',
    (tester) async {
      final newestFirst = [
        for (var index = 11; index >= 0; index--)
          ChatMessage(role: 'user', text: 'request $index'),
      ];
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                key: const ValueKey('card-body'),
                width: 220,
                height: 120,
                child: GraphTranscriptPreview(
                  messages: newestFirst,
                  provider: 'claude',
                  taskId: 'task',
                ),
              ),
            ),
          ),
        ),
      );

      final card = tester.getRect(find.byKey(const ValueKey('card-body')));
      final newest = tester.getRect(find.text('request 11'));
      final oldest = tester.getRect(find.text('request 0'));
      expect(card.contains(newest.center), isTrue);
      expect(newest.bottom, lessThanOrEqualTo(card.bottom));
      expect(oldest.bottom, lessThan(card.top));
    },
  );

  // 카드 안 대화도 pane 채팅처럼 좌우 여백을 둔다. 오른쪽에 붙는 사용자 말풍선과 "나" 라벨이 카드 가장자리에 잘리지 않는다
  testWidgets('user rows keep a margin inside the card edge', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: Center(
            child: SizedBox(
              key: ValueKey('card-body'),
              width: 220,
              height: 160,
              child: GraphTranscriptPreview(
                messages: [ChatMessage(role: 'user', text: 'request')],
                provider: 'claude',
                taskId: 'task',
              ),
            ),
          ),
        ),
      ),
    );

    final card = tester.getRect(find.byKey(const ValueKey('card-body')));
    final speaker = tester.getRect(find.text('나'));
    final request = tester.getRect(find.text('request'));
    expect(card.right - speaker.right, greaterThanOrEqualTo(6));
    expect(card.right - request.right, greaterThanOrEqualTo(6));
  });

  // 메시지가 없는 카드는 빈 칸 대신 확인할 수 없다는 안내를 보인다
  testWidgets('an empty transcript says there is nothing to show', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SizedBox(
            height: 120,
            child: GraphTranscriptPreview(
              messages: [],
              provider: 'claude',
              taskId: 'task',
            ),
          ),
        ),
      ),
    );

    expect(find.text('출력을 확인할 수 없습니다.'), findsOneWidget);
  });
}
