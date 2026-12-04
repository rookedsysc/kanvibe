import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/presentation/live_ai_sessions_screen.dart';

import 'package:kanvibe_mobile/src/features/board/data/board_snapshot.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/widgets/board_session_destination.dart';

import '../ai_accounts/ai_test_support.dart';

Map<String, dynamic> live() => {
  'success': true,
  'liveSessions': {
    'taskId': 'task-1',
    'isRemote': false,
    'sessions': [
      {
        'provider': 'claude',
        'sessionId': 's1',
        'currentTask': 'Fix mobile',
        'state': 'running',
        'runningSubtasks': [
          {'id': 'sub', 'name': 'Explore'},
        ],
        'terminalWindow': {'windowId': '@3', 'windowName': 'Agent'},
      },
    ],
  },
};
void main() {
  testWidgets('전역 세션의 상태 및 최근 활동 정렬을 작업 화면과 공유한다', (tester) async {
    FlutterSecureStorage.setMockInitialValues({});
    const snapshot = BoardSnapshot(
      tasksByStatus: {
        TaskStatus.progress: [
          BoardTask(
            id: 'task-1',
            title: 'Active task',
            status: TaskStatus.progress,
            worktreePath: '/active',
            projectName: 'Project',
          ),
          BoardTask(
            id: 'hidden',
            title: 'Inactive task',
            status: TaskStatus.progress,
            worktreePath: '/other',
          ),
        ],
      },
    );
    final requests = <String>[];
    final client = AiStreamClient((request) async {
      requests.add(request.url.path);
      if (request.url.path.endsWith('/running-panes')) {
        return aiResponse({
          'panes': [
            {
              'provider': 'claude',
              'worktreePath': '/active',
              'sessionName': 'A',
              'windowId': '@3',
            },
            {
              'provider': 'claude',
              'worktreePath': '/active',
              'sessionName': 'C',
              'windowId': '@3',
            },
            {
              'provider': 'gemini',
              'worktreePath': '/active',
              'sessionName': 'B',
              'windowId': '@3',
            },
          ],
        });
      }
      final data = live();
      final sessions = (data['liveSessions'] as Map)['sessions'] as List;
      (sessions.first as Map)['lastActiveAt'] = '2026-11-13T01:00:00Z';
      sessions.add({
        'provider': 'codex',
        'state': 'idle',
        'sessionId': 'idle1',
        'currentTask': 'Recent idle',
        'lastActiveAt': '2026-11-13T02:00:00Z',
      });
      return aiResponse(data);
    });
    final container = await mountAi(
      tester,
      const Scaffold(body: BoardSessionDestination(snapshot: snapshot)),
      client,
    );
    await tester.pumpAndSettle();
    List<String> order() => tester
        .widgetList<ListTile>(find.byType(ListTile))
        .map((row) => (row.subtitle! as Text).data!.split(' · ').first)
        .toList();
    expect(order(), ['codex', 'claude', 'claude', 'gemini']);
    Future<void> tap(Finder finder) async {
      await tester.tap(finder);
      await tester.pumpAndSettle();
    }

    await tap(find.byTooltip('세션 정렬'));
    await tap(find.byTooltip('정렬 기준 추가'));
    await tap(find.text('세션 상태'));
    await tap(find.text('적용'));
    expect(order(), ['claude', 'claude', 'gemini', 'codex']);
    expect(requests.any((r) => r.contains('hidden')), isFalse);
    await tap(find.byType(ListTile).first);
    expect(
      tester.getTopLeft(find.text('Fix mobile')).dy,
      lessThan(tester.getTopLeft(find.text('Recent idle')).dy),
    );
    final stored = await const FlutterSecureStorage().read(
      key: 'kanvibe_session_sort_v1',
    );
    expect(stored, '[{"field":"status","direction":"asc"}]');
    await tester.pumpWidget(const SizedBox());
    container.dispose();
    await tester.pump();
  });

  testWidgets('같은 에이전트에서는 최근 활동을 보조 기준으로 사용한다', (tester) async {
    FlutterSecureStorage.setMockInitialValues({
      'kanvibe_session_sort_v1': '[{"field":"agent","direction":"asc"}]',
    });
    final result = live();
    final sessions = (result['liveSessions'] as Map)['sessions'] as List;
    final older = sessions.single as Map<String, Object>;
    sessions
      ..clear()
      ..addAll(<Map<String, Object>>[
        {
          ...older,
          'currentTask': 'Alpha',
          'lastActiveAt': '2026-11-13T00:00:00Z',
        },
        {
          ...older,
          'sessionId': 's2',
          'currentTask': 'Zulu',
          'lastActiveAt': '2026-11-13T00:01:00Z',
        },
      ]);
    final client = AiStreamClient((_) async => aiResponse(result));
    await mountAi(tester, const LiveAiSessionsScreen(taskId: 'task-1'), client);
    await tester.pumpAndSettle();

    double rowPosition(String title) => tester.getTopLeft(find.text(title)).dy;
    expect(rowPosition('Zulu'), lessThan(rowPosition('Alpha')));

    Future<void> tap(Finder target) async {
      await tester.tap(target);
      await tester.pumpAndSettle();
    }

    await tap(find.byTooltip('세션 정렬'));
    await tap(find.byTooltip('정렬 기준 추가'));
    await tap(find.text('최근 활동'));
    await tap(find.byTooltip('최근 활동 정렬 방향'));
    await tap(find.text('오래된 순'));
    await tap(find.text('적용'));
    expect(rowPosition('Alpha'), lessThan(rowPosition('Zulu')));
  });

  testWidgets('세션 정렬은 최근 활동과 세션 상태 방향을 적용한다', (tester) async {
    FlutterSecureStorage.setMockInitialValues({});
    final client = AiStreamClient((_) async => aiResponse(live()));
    await mountAi(tester, const LiveAiSessionsScreen(taskId: 'task-1'), client);
    Future<void> tap(Finder target) async {
      await tester.tap(target);
      await tester.pumpAndSettle();
    }

    await tap(find.byTooltip('세션 정렬'));
    await tap(find.byTooltip('정렬 기준 추가'));
    expect(find.text('우선순위'), findsNothing);
    await tap(find.text('최근 활동'));
    expect(find.text('최신순'), findsOneWidget);
    await tap(find.byTooltip('정렬 기준 추가'));
    await tap(find.text('세션 상태'));
    await tap(find.byTooltip('세션 상태 정렬 방향'));
    await tap(find.text('대기 우선'));
    await tap(find.text('적용'));
    await tap(find.byTooltip('세션 정렬'));
    expect(find.text('대기 우선'), findsOneWidget);
    expect(find.text('최신순'), findsOneWidget);
    await tap(find.byTooltip('닫기'));
  });

  testWidgets('실행 목록·하위 작업과 window 선택을 표시한다', (tester) async {
    String? window;
    final client = AiStreamClient((_) async => aiResponse(live()));
    await mountAi(
      tester,
      LiveAiSessionsScreen(
        taskId: 'task-1',
        onSelectWindow: (value) => window = value,
      ),
      client,
    );
    expect(find.text('Fix mobile'), findsOneWidget);
    expect(find.text('Explore'), findsOneWidget);
    expect(find.text('1개 세션 · 1개 실행 중'), findsOneWidget);
    await tester.tap(find.text('터미널 열기 · Agent'));
    expect(window, '@3');
  });
  testWidgets('호출 그래프는 중첩 Agent와 시간 막대를 표시한다', (tester) async {
    final client = AiStreamClient(
      (request) async => aiResponse(
        request.url.path.endsWith('live-ai-sessions')
            ? live()
            : {
                'success': true,
                'graph': {
                  'provider': 'claude',
                  'sessionId': 's1',
                  'startedAt': '2026-11-13T00:00:00Z',
                  'readAt': '2026-11-13T00:01:00Z',
                  'roots': [
                    {
                      'id': 'root',
                      'agentType': 'worker',
                      'task': 'Root task',
                      'startedAt': '2026-11-13T00:00:00Z',
                      'endedAt': null,
                      'children': [
                        {
                          'id': 'child',
                          'agentType': 'Explore',
                          'task': 'Nested task',
                          'skill': 'search',
                          'startedAt': '2026-11-13T00:00:10Z',
                          'endedAt': '2026-11-13T00:00:30Z',
                          'children': [],
                        },
                      ],
                    },
                  ],
                },
              },
      ),
    );
    await mountAi(tester, const LiveAiSessionsScreen(taskId: 'task-1'), client);
    await tester.tap(find.text('호출 그래프'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text('Agent 호출 그래프'), findsOneWidget);
    expect(find.text('Nested task'), findsOneWidget);
    expect(find.text('Skill · search'), findsOneWidget);
    expect(find.text('완료 · 20초'), findsOneWidget);
  });
  testWidgets('빈 세션 목록과 새로고침을 제공한다', (tester) async {
    var requests = 0;
    final client = AiStreamClient((_) async {
      requests++;
      return aiResponse({
        'success': true,
        'liveSessions': {'taskId': 'task-1', 'isRemote': false, 'sessions': []},
      });
    });
    await mountAi(tester, const LiveAiSessionsScreen(taskId: 'task-1'), client);
    expect(find.textContaining('AI 세션이 없습니다'), findsOneWidget);
    await tester.tap(find.byTooltip('새로고침'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(requests, 2);
  });
  testWidgets('백그라운드에서는 폴링을 멈추고 복귀 시 갱신한다', (tester) async {
    var requests = 0;
    final client = AiStreamClient((_) async {
      requests++;
      return aiResponse(live());
    });
    await mountAi(tester, const LiveAiSessionsScreen(taskId: 'task-1'), client);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump(const Duration(seconds: 4));
    expect(requests, 1);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(requests, 2);
  });
}
