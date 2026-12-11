import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_history.dart';
import 'package:kanvibe_mobile/src/features/chat_history/presentation/chat_sub_agent_sheet.dart';
import 'package:kanvibe_mobile/src/features/chat_history/presentation/chat_timeline_rows.dart';
import 'package:kanvibe_mobile/src/features/chat_history/presentation/chat_transcript_rows.dart';

ChatMessage message(String role, String text, {Map<String, Object?>? notice}) =>
    ChatMessage.fromJson({
      'role': role,
      'text': text,
      'fullText': text,
      'notice': ?notice,
    });

/// 도구 호출. 시각이 없는 줄은 글로 가려지므로 호출마다 다른 글을 준다
ChatMessage tool(
  String name,
  Map<String, Object?> activity, {
  String status = 'completed',
}) => ChatMessage.fromJson({
  'role': 'tool',
  'text': '$name $status $activity',
  'fullText': '$name $status $activity',
  'toolName': name,
  'toolStatus': status,
  'toolActivity': activity,
});

ChatMessage todo(List<(String, String)> items) => tool('TaskCreate', {
  'kind': 'todo',
  'detail': {
    'type': 'todo',
    'items': [
      for (final (text, status) in items) {'text': text, 'status': status},
    ],
  },
});

ChatMessage agent({required bool isFinished, String status = 'completed'}) =>
    tool('Agent', status: status, {
      'kind': 'subAgent',
      'subject': '코드 조사',
      'detail': {
        'type': 'subAgent',
        'description': '코드 조사',
        'linkKey': 'toolu_1',
        'summary': {
          'toolCount': isFinished ? 4 : 2,
          'isFinished': isFinished,
          if (isFinished) 'lastAnswer': 'main.rs에 있습니다.',
          if (!isFinished) 'lastTool': 'Grep fn main',
        },
      },
    });

/// 실행 중 표시는 계속 돌아 `pumpAndSettle`이 끝나지 않으므로 정해진 시간만 흘린다
Future<void> settle(WidgetTester tester) async {
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 400));
}

/// 오래된 것부터 쓴 대화를 최신순 줄로 바꿔 그린다
Future<void> pumpTranscript(
  WidgetTester tester,
  List<ChatMessage> chronological, {
  OpenSubAgent? onOpenSubAgent,
}) async {
  final rows = chatTranscriptRows(chronological.reversed.toList());
  await tester.pumpWidget(
    MaterialApp(
      theme: buildAppTheme(),
      home: Scaffold(
        body: ListView(
          reverse: true,
          children: [
            for (final row in rows)
              row.render(
                provider: 'claude',
                taskId: 'task-1',
                sessionId: null,
                onOpenSubAgent: onOpenSubAgent,
              ),
          ],
        ),
      ),
    ),
  );
  await settle(tester);
}

void main() {
  test('새 필드가 없는 예전 데스크탑 응답은 알림도 상세도 없이 지금처럼 읽힌다', () {
    final old = ChatMessage.fromJson({
      'role': 'tool',
      'fullText': 'x',
      'toolName': 'WebFetch',
      'toolActivity': {'kind': 'search', 'subject': 'docs'},
    });
    expect(old.notice, isNull);
    expect(old.toolActivity?.kind, ChatToolKind.search);
    expect(old.toolActivity?.detail, isNull);
    final rows = chatTranscriptRows([old, old, message('user', '찾아')]);
    expect(rows.map((row) => row.messages.length), [2, 1]);
    expect(rows.first.todoItems, isNull);
  });

  testWidgets('압축은 구분선, 알림은 단계 이름과 함께, 중단은 흐린 한 줄로 보인다', (tester) async {
    await pumpTranscript(tester, [
      message('user', '작업해'),
      message(
        'system',
        'Conversation compacted',
        notice: {
          'type': 'compaction',
          'trigger': 'auto',
          'preTokens': 302586,
          'postTokens': 34542,
        },
      ),
      message(
        'system',
        'Fast mode is on',
        notice: {'type': 'message', 'level': 'info'},
      ),
      message(
        'system',
        'Fell back to Sonnet',
        notice: {'type': 'message', 'level': 'warning'},
      ),
      message(
        'system',
        'API Error: 529',
        notice: {'type': 'message', 'level': 'error'},
      ),
      message(
        'user',
        '[Request interrupted by user]',
        notice: {'type': 'interrupted'},
      ),
    ]);
    expect(find.text('자동 압축 · 303k → 35k'), findsOneWidget);
    expect(find.bySemanticsLabel('안내: Fast mode is on'), findsOneWidget);
    expect(find.bySemanticsLabel('경고: Fell back to Sonnet'), findsOneWidget);
    expect(find.bySemanticsLabel('오류: API Error: 529'), findsOneWidget);
    expect(find.text('사용자가 중단함'), findsOneWidget);
    expect(find.text('[Request interrupted by user]'), findsNothing);
  });

  testWidgets('할 일은 처음 한 번만 전체 카드, 그 뒤는 누르면 펼쳐지는 변화 한 줄이다', (tester) async {
    await pumpTranscript(tester, [
      message('user', '작업해'),
      todo([('write', 'pending')]),
      todo([('write', 'pending'), ('test', 'pending')]),
      todo([('write', 'pending'), ('test', 'pending'), ('document', 'pending')]),
      tool('Bash', {
        'kind': 'shell',
        'subject': 'make',
        'commands': ['make'],
      }),
      todo([
        ('write', 'completed'),
        ('test', 'inProgress'),
        ('document', 'pending'),
      ]),
    ]);
    expect(find.text('할 일 0/3'), findsOneWidget, reason: '이어진 세 호출은 카드 하나');
    expect(find.text('할 일 0/1'), findsNothing);
    final change = find.text("'write' 끝남 · 'test' 시작 · 할 일 1/3");
    expect(change, findsOneWidget);
    expect(find.text('할 일 1/3'), findsNothing);
    await tester.tap(change);
    await tester.pumpAndSettle();
    expect(find.text('할 일 1/3'), findsOneWidget);
  });

  testWidgets('승인을 기다리는 계획은 펼쳐져 있고, 끝난 계획은 접혀 있다', (tester) async {
    Map<String, Object?> plan(String text) => {
      'kind': 'plan',
      'detail': {'type': 'plan', 'plan': text},
    };
    await pumpTranscript(tester, [
      message('user', '계획 세워'),
      tool('ExitPlanMode', plan('끝난 계획 본문')),
      message('assistant', '다시 세웁니다.'),
      tool('ExitPlanMode', plan('기다리는 계획 본문'), status: 'running'),
    ]);
    expect(find.bySemanticsLabel('계획 · 승인 대기'), findsOneWidget);
    expect(find.textContaining('기다리는 계획 본문'), findsOneWidget);
    expect(find.textContaining('끝난 계획 본문'), findsNothing);
    await tester.tap(find.bySemanticsLabel('계획'));
    await settle(tester);
    expect(find.textContaining('끝난 계획 본문'), findsOneWidget);
  });

  testWidgets('하위 에이전트 카드는 상태를 보이고, 전체 보기는 호출 열쇠로 대화를 연다', (tester) async {
    final opened = <(String, String)>[];
    await pumpTranscript(
      tester,
      [
        message('user', '조사해'),
        agent(isFinished: true),
        message('assistant', '하나 더 봅니다.'),
        agent(isFinished: false, status: 'running'),
      ],
      onOpenSubAgent: (linkKey, title) => opened.add((linkKey, title)),
    );
    expect(
      find.bySemanticsLabel('코드 조사 · 실행 중 · 도구 2개 · Grep fn main'),
      findsOneWidget,
    );
    final finished = find.bySemanticsLabel('코드 조사 · 끝남 · 도구 4개');
    expect(finished, findsOneWidget);
    expect(find.textContaining('main.rs에 있습니다.'), findsNothing);
    await tester.tap(find.text('끝남 · 도구 4개'));
    await settle(tester);
    expect(find.textContaining('main.rs에 있습니다.'), findsOneWidget);
    await tester.tap(find.text('하위 대화 전체 보기').first);
    expect(opened, [('toolu_1', '코드 조사')]);
  });

  testWidgets('묶음 요약은 웹 호출 수를 따로 센다', (tester) async {
    await pumpTranscript(tester, [
      message('user', '찾아'),
      tool('WebFetch', {
        'kind': 'web',
        'detail': {'type': 'web', 'url': 'https://docs.rs/gpui/latest'},
      }),
      tool('Read', {'kind': 'read', 'subject': 'a.rs', 'path': 'a.rs'}),
    ]);
    expect(find.textContaining('웹 1번'), findsOneWidget);
  });

  testWidgets('하위 대화 시트는 오래된 것부터 보이고, 읽지 못하면 찾지 못했다고 알린다', (tester) async {
    Future<void> open(Future<List<ChatMessage>> Function() load) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: buildAppTheme(),
          home: Builder(
            builder: (context) => TextButton(
              onPressed: () => showChatSubAgentSheet(
                context,
                title: '코드 조사',
                provider: 'claude',
                load: load,
              ),
              child: const Text('열기'),
            ),
          ),
        ),
      );
      await tester.tap(find.text('열기'));
      await tester.pumpAndSettle();
    }

    await open(
      () async => [
        message('assistant', '두 번째 답'),
        message('user', '첫 번째 질문'),
      ],
    );
    expect(find.text('코드 조사'), findsOneWidget);
    final first = tester.getTopLeft(find.textContaining('첫 번째 질문'));
    final second = tester.getTopLeft(find.textContaining('두 번째 답'));
    expect(first.dy, lessThan(second.dy));
    await tester.tap(find.byTooltip('닫기'));
    await tester.pumpAndSettle();
    expect(find.text('코드 조사'), findsNothing);

    await open(() async => throw StateError('older desktop'));
    expect(find.text('하위 대화 기록을 찾지 못했습니다'), findsOneWidget);
  });
}
