import 'package:flutter/rendering.dart' show RenderParagraph;
import 'package:kanvibe_mobile/src/features/board/presentation/task_quick_search_screen.dart';

import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:kanvibe_mobile/src/features/notifications/application/notification_inbox_controller.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_command.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/board_screen.dart';
import 'package:kanvibe_mobile/src/features/connection/presentation/desktop_connections_screen.dart';

import '../../../support/fake_desktop.dart';
import '../../../support/fake_notification_inbox.dart';

Map<String, dynamic> boardWith({
  List<Map<String, dynamic>> progress = const [],
}) => {
  'projects': [
    {'id': 'p1', 'name': 'kanvibe'},
  ],
  'tasks': {
    'todo': [
      {'id': 't1', 'title': '할 일 하나', 'status': 'todo', 'projectId': 'p1'},
    ],
    'progress': progress,
    'pending': [],
    'review': [],
    'done': [],
  },
};

void main() {
  testWidgets('방향키로 옆 카드에 이동하면 헤더 문맥과 Enter로 여는 작업이 함께 바뀐다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(
      board: boardWith(
        progress: [
          {
            'id': 't2',
            'title': '다음 카드',
            'status': 'progress',
            'projectId': 'p1',
          },
        ],
      ),
    );
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    final card = find
        .ancestor(of: find.text('할 일 하나'), matching: find.byType(InkWell))
        .first;
    tester.widget<InkWell>(card).focusNode!.requestFocus();
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus?.debugLabel, 't2');
    expect(
      find.descendant(
        of: find.byType(AppBar),
        matching: find.textContaining('다음 카드'),
      ),
      findsOneWidget,
    );
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(
      tester.widget<TaskDetailScreen>(find.byType(TaskDetailScreen)).task.id,
      't2',
    );
  });

  testWidgets('상태 선택 순위와 렌더된 그룹 순서는 다시 추가한 순서를 따른다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(
      board: boardWith(
        progress: [
          {
            'id': 't2',
            'title': '진행 중 작업',
            'status': 'progress',
            'projectId': 'p1',
          },
        ],
      ),
    );
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    Future<void> toggle(String value) async {
      await tester.tap(find.byKey(ValueKey('status-filter-$value')));
      await tester.pumpAndSettle();
    }

    await toggle('todo');
    await toggle('progress');
    final rankedChip = tester.getRect(
      find.byKey(const ValueKey('status-filter-todo')),
    );
    final sort = tester.getRect(find.byTooltip('보드 정렬'));
    expect(sort, const Rect.fromLTWH(345, 45.5, 39, 34));
    expect(rankedChip.center.dy, sort.center.dy);
    expect(find.bySemanticsLabel('할 일 1'), findsOneWidget);
    expect(find.bySemanticsLabel('진행 중 2'), findsOneWidget);
    expect(
      tester.getTopLeft(find.byKey(const ValueKey('board-heading-todo'))).dx,
      lessThan(
        tester
            .getTopLeft(find.byKey(const ValueKey('board-heading-progress')))
            .dx,
      ),
    );
    await toggle('todo');
    await toggle('todo');
    expect(find.bySemanticsLabel('진행 중 1'), findsOneWidget);
    expect(find.bySemanticsLabel('할 일 2'), findsOneWidget);
    expect(
      tester
          .getTopLeft(find.byKey(const ValueKey('board-heading-progress')))
          .dx,
      lessThan(
        tester.getTopLeft(find.byKey(const ValueKey('board-heading-todo'))).dx,
      ),
    );
    await toggle('all');
    expect(find.byKey(const ValueKey('board-heading-review')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('nav-list')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('status-picker-trigger')));
    await tester.pumpAndSettle();
    expect(
      tester.getRect(find.byKey(const ValueKey('status-filter-todo'))),
      const Rect.fromLTWH(19, 203, 172, 34),
    );
  });

  testWidgets('휴대폰 목록 위에서 검색을 닫으면 같은 목록에 돌아온다', (tester) async {
    const size = Size(320, 568);
    await tester.binding.setSurfaceSize(size);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      wrapWithApp(
        const BoardScreen(),
        client: FakeDesktopClient(board: boardWith()),
        size: size,
      ),
    );
    await tester.pumpAndSettle();
    final boardTitle = find.descendant(
      of: find.byType(AppBar),
      matching: find.text('칸반'),
    );
    expect(
      tester.renderObject<RenderParagraph>(boardTitle).didExceedMaxLines,
      isFalse,
    );
    await tester.tap(find.byKey(const ValueKey('nav-list')));
    await tester.pumpAndSettle();
    final listTitle = find.descendant(
      of: find.byType(AppBar),
      matching: find.text('리스트'),
    );
    expect(tester.getSize(listTitle).width, greaterThanOrEqualTo(40));
    expect(find.byTooltip('새 태스크'), findsNothing);
    await tester.tap(find.byTooltip('전체 태스크 검색'));
    await tester.pumpAndSettle();
    expect(find.byType(Dialog), findsOneWidget);
    expect(find.text('빠른 검색'), findsOneWidget);
    expect(tester.testTextInput.isVisible, isFalse);
    final searchDialog = find.byType(TaskQuickSearchScreen);
    expect(
      tester.getSize(searchDialog).height,
      closeTo(178.5 + size.height * .53, 1),
    );
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.byType(Dialog), findsNothing);
    expect(find.text('할 일 하나'), findsOneWidget);
    expect(find.byKey(const ValueKey('nav-list')), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  for (final tab in ['kanban', 'list']) {
    testWidgets('세션으로 전환하면 $tab 보드 검색과 키보드가 닫힌다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      await tester.pumpWidget(
        wrapWithApp(
          const BoardScreen(),
          client: FakeDesktopClient(
            board: boardWith(
              progress: const [
                {
                  'id': 't2',
                  'title': '진행 중 작업',
                  'status': 'progress',
                  'projectId': 'p1',
                },
              ],
            ),
          ),
          size: phoneSize,
        ),
      );
      await tester.pumpAndSettle();

      final boardTab = find.byKey(ValueKey('nav-$tab'));
      await tester.tap(boardTab);
      await tester.pumpAndSettle();
      if (tab == 'kanban') {
        tester.state<ScaffoldState>(find.byType(Scaffold).first).openDrawer();
        await tester.pumpAndSettle();
        await tester.tap(find.text('현재 보드에서 찾기'));
        await tester.pumpAndSettle();
      }
      void expectSearchResult() {
        if (tab == 'kanban') {
          expect(find.text('1/1'), findsOneWidget);
        } else {
          expect(find.text('할 일 하나'), findsNothing);
          expect(
            find.byWidgetPredicate((w) => w is Text && w.data == '진행 중 작업'),
            findsOneWidget,
          );
        }
      }

      final searchField = find.byType(TextField);
      await tester.enterText(searchField, '진행 중 작업');
      await tester.pumpAndSettle();
      expectSearchResult();
      expect(tester.testTextInput.isVisible, isTrue);
      final resultBefore = tester.getTopLeft(
        find.byWidgetPredicate((w) => w is Text && w.data == '진행 중 작업'),
      );

      await tester.tap(find.byKey(const ValueKey('nav-sessions')));
      await tester.pumpAndSettle();
      expect(searchField, findsNothing);
      expect(find.text('1/1'), findsNothing);
      expect(find.byTooltip('다음 결과'), findsNothing);
      expect(tester.testTextInput.isVisible, isFalse);

      await tester.tap(boardTab);
      await tester.pumpAndSettle();
      expect(
        tester
            .getTopLeft(
              find.byWidgetPredicate((w) => w is Text && w.data == '진행 중 작업'),
            )
            .dx,
        closeTo(resultBefore.dx, 1),
      );
      expect(tester.widget<TextField>(searchField).controller!.text, '진행 중 작업');
      expectSearchResult();
      expect(tester.testTextInput.isVisible, isFalse);
    });
  }

  for (final size in [const Size(320, 844), phoneSize, tabletSize]) {
    testWidgets('변경량이 있는 카드의 배지는 제목 옆에, PR은 오른쪽 아래에 둔다: $size', (tester) async {
      await tester.binding.setSurfaceSize(size);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      final client = FakeDesktopClient(
        board: {
          'projects': [],
          'tasks': {
            'todo': [
              {
                'id': 'layout-task',
                'title': '레이아웃 확인',
                'status': 'todo',
                'agentType': 'claude',
                'branchName': 'feat/long-branch-name-for-wrapping',
                'prUrl': 'https://github.com/example/repo/pull/1',
              },
            ],
            'progress': [],
            'pending': [],
            'review': [],
            'done': [],
          },
        },
      );
      client.onJsonRequest = (method, segments, query, body) async => {
        if (segments.join('/') == 'diff-stats')
          'stats': {
            'layout-task': {'fileCount': 3, 'additions': 12, 'deletions': 4},
          },
      };
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: size),
      );
      await tester.pumpAndSettle();
      expect(find.text('3 파일  +12 −4'), findsOneWidget);
      final title = tester.getRect(find.text('레이아웃 확인'));
      final badge = tester.getRect(find.text('claude'));
      final branch = tester.getRect(
        find.text('feat/long-branch-name-for-wrapping'),
      );
      final pr = tester.getRect(find.text('PR'));
      final card = tester.getRect(
        find
            .ancestor(of: find.text('레이아웃 확인'), matching: find.byType(InkWell))
            .first,
      );
      expect(branch.top, greaterThanOrEqualTo(title.bottom));
      expect(badge.top, greaterThanOrEqualTo(branch.bottom));
      expect(pr.top, greaterThanOrEqualTo(branch.bottom));
      expect(card.right - pr.right, lessThanOrEqualTo(32));
      final prButton = find.ancestor(
        of: find.text('PR'),
        matching: find.byType(TextButton),
      );
      expect(tester.getSize(prButton).height, 32);
      expect(card.bottom - pr.bottom, lessThanOrEqualTo(16));
      final summary = tester.getRect(find.text('3 파일  +12 −4'));
      expect(summary.left - card.left, lessThanOrEqualTo(16));
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('카드는 상태·수정 시각 대신 제목 옆 우선순위와 실행 머신을 표시한다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final board = boardWith(
      progress: [
        {
          'id': 't2',
          'title': '원격 작업',
          'status': 'progress',
          'projectId': 'p1',
          'sshHost': 'devbox',
          'priority': 'high',
          'updatedAt': '2026-02-03T03:04:05Z',
        },
      ],
    );
    final client = FakeDesktopClient(board: board);
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    Finder inCard(String title, Finder matching) => find.descendant(
      of: find
          .ancestor(of: find.text(title), matching: find.byType(InkWell))
          .first,
      matching: matching,
    );
    expect(inCard('할 일 하나', find.text('로컬')), findsOneWidget);
    expect(inCard('할 일 하나', find.text('할 일')), findsNothing);
    await tester.ensureVisible(find.text('원격 작업'));
    await tester.pumpAndSettle();
    expect(inCard('원격 작업', find.text('devbox')), findsOneWidget);
    expect(inCard('원격 작업', find.text('진행 중')), findsNothing);
    expect(inCard('원격 작업', find.textContaining('03')), findsNothing);
    final title = tester.getRect(find.text('원격 작업'));
    final priority = tester.getRect(inCard('원격 작업', find.text('P1')));
    expect(priority.left, greaterThan(title.right));
    expect((priority.center.dy - title.center.dy).abs(), lessThan(12));
    expect(tester.takeException(), isNull);
  });

  testWidgets('리스트 레일 행은 미읽음 배지와 원격 작업의 머신 줄을 표시한다', (tester) async {
    await tester.binding.setSurfaceSize(tabletSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = InboxDesktopClient(
      board: boardWith(
        progress: [
          {
            'id': 't2',
            'title': '원격 작업',
            'status': 'progress',
            'projectId': 'p1',
            'sshHost': 'devbox',
          },
        ],
      ),
    );
    client.notificationsByConnection['127.0.0.1:9736'] = [
      inboxNotice(taskId: 't1'),
    ];
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: tabletSize),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('nav-list')));
    await tester.pumpAndSettle();

    final localRow = find.byKey(const ValueKey('list-task-t1'));
    final remoteRow = find.byKey(const ValueKey('list-task-t2'));
    expect(
      find.descendant(
        of: localRow,
        matching: find.byKey(const ValueKey('list-task-unread-t1')),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: localRow,
        matching: find.byIcon(Icons.desktop_windows_outlined),
      ),
      findsNothing,
    );
    expect(
      find.descendant(of: remoteRow, matching: find.text('devbox')),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: remoteRow,
        matching: find.byKey(const ValueKey('list-task-unread-t2')),
      ),
      findsNothing,
    );
    expect(tester.takeException(), isNull);
  });

  for (final size in [phoneSize, tabletSize]) {
    testWidgets('태스크별 미읽음 알림 수를 표시한다: $size', (tester) async {
      await tester.binding.setSurfaceSize(size);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      final client = InboxDesktopClient(
        board: boardWith(
          progress: [
            {'id': 't2', 'title': '알림 없는 태스크', 'status': 'progress'},
          ],
        ),
      );
      client.notificationsByConnection['127.0.0.1:9736'] = [
        inboxNotice(taskId: 't1'),
        inboxNotice(id: 'n2', taskId: 't1'),
        inboxNotice(id: 'read', taskId: 't1', isRead: true),
        inboxNotice(id: 'read-t2', taskId: 't2', isRead: true),
        inboxNotice(id: 'no-task', taskId: null),
        inboxNotice(id: 'missing-task', taskId: 'missing'),
      ];
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: size),
      );
      await tester.pumpAndSettle();

      final indicator = find.byKey(const ValueKey('task-unread-t1'));
      expect(indicator, findsOneWidget);
      expect(
        find.descendant(of: indicator, matching: find.text('2')),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey('task-unread-t2')), findsNothing);
      expect(
        tester.widget<Semantics>(indicator).properties.label,
        '읽지 않은 알림 2개',
      );
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('알림 갱신과 개별·전체 읽음 처리가 태스크 배지에 반영된다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = InboxDesktopClient(board: boardWith());
    client.notificationsByConnection['127.0.0.1:9736'] = [
      inboxNotice(taskId: 't1'),
    ];
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    final container = ProviderScope.containerOf(
      tester.element(find.byType(BoardScreen)),
    );
    final indicator = find.byKey(const ValueKey('task-unread-t1'));
    expect(
      find.descendant(of: indicator, matching: find.text('1')),
      findsOneWidget,
    );

    client.notificationsByConnection['127.0.0.1:9736']!.add(
      inboxNotice(id: 'n2', taskId: 't1'),
    );
    container.invalidate(notificationInboxProvider);
    await tester.pumpAndSettle();
    expect(
      find.descendant(of: indicator, matching: find.text('2')),
      findsOneWidget,
    );

    await container.read(notificationInboxProvider.notifier).markRead('n1');
    await tester.pumpAndSettle();
    expect(
      find.descendant(of: indicator, matching: find.text('1')),
      findsOneWidget,
    );
    await container.read(notificationInboxProvider.notifier).markAllRead();
    await tester.pumpAndSettle();
    expect(indicator, findsNothing);
  });

  testWidgets('알림 조회 실패가 태스크 목록을 가리지 않는다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = InboxDesktopClient(board: boardWith());
    client.onFetch = (_) async => throw StateError('알림 조회 실패');
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    expect(find.text('할 일 하나'), findsOneWidget);
    expect(find.byKey(const ValueKey('task-unread-t1')), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('카드가 하나인 칸반 열도 아래로 당기면 응답을 받을 때까지 새로고침한다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(board: boardWith());
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    final heldBoard = Completer<Map<String, dynamic>>();
    var requests = 0;
    client.onFetchBoard = () {
      requests++;
      return heldBoard.future;
    };
    await tester.drag(find.text('할 일 하나'), const Offset(0, 400));
    for (var frame = 0; frame < 10; frame++) {
      await tester.pump(const Duration(milliseconds: 300));
    }

    expect(requests, 1);
    expect(find.byType(RefreshProgressIndicator), findsOneWidget);

    heldBoard.complete(boardWith());
    await tester.pumpAndSettle();

    expect(find.byType(RefreshProgressIndicator), findsNothing);
    expect(find.text('할 일 하나'), findsOneWidget);
  });

  testWidgets('새로고침이 실패하면 이전 카드를 그대로 두고 다시 시도를 안내한다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(board: boardWith());
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    client.boardError = const DesktopRequestException(503);
    unawaited(
      tester.state<RefreshIndicatorState>(find.byType(RefreshIndicator)).show(),
    );
    await tester.pumpAndSettle();

    expect(find.text('할 일 하나'), findsOneWidget);
    expect(find.text('보드를 새로 고치지 못했습니다. 이전 내용을 보여 줍니다.'), findsOneWidget);

    client.boardError = null;
    final callsBeforeRetry = client.boardCalls.length;
    await tester.tap(find.widgetWithText(SnackBarAction, '다시 시도'));
    await tester.pumpAndSettle();

    expect(client.boardCalls.length, callsBeforeRetry + 1);
  });

  testWidgets('당겨서 새로고침이 아닌 갱신이 실패해도 이전 카드 위에 갱신 실패를 알리고 다시 시도할 수 있다', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(board: boardWith());
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    // 삭제·생성 뒤처럼 화면 밖에서 보드를 다시 읽다 실패한 경우
    client.boardError = const DesktopRequestException(503);
    ProviderScope.containerOf(tester.element(find.byType(BoardScreen)))
        .invalidate(boardProvider);
    await tester.pumpAndSettle();

    expect(find.text('할 일 하나'), findsOneWidget);
    expect(find.text('최신 보드를 불러오지 못해 이전 내용을 보여 줍니다.'), findsOneWidget);

    client.boardError = null;
    await tester.tap(find.widgetWithText(TextButton, '다시 시도'));
    await tester.pumpAndSettle();

    expect(find.text('최신 보드를 불러오지 못해 이전 내용을 보여 줍니다.'), findsNothing);
  });

  testWidgets('프로젝트 서랍은 검색, 다중 선택, 등록과 관리를 제공한다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    final client = FakeDesktopClient(board: boardWith());
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    final appBar = find.byType(AppBar);
    expect(
      find.descendant(of: appBar, matching: find.byTooltip('프로젝트 필터')),
      findsNothing,
    );
    expect(
      find.descendant(of: appBar, matching: find.byTooltip('새로고침')),
      findsNothing,
    );
    tester.state<ScaffoldState>(find.byType(Scaffold).first).openDrawer();
    await tester.pumpAndSettle();
    expect(find.text('프로젝트 검색'), findsOneWidget);
    expect(find.text('프로젝트 등록'), findsOneWidget);
    expect(find.text('전체 프로젝트'), findsOneWidget);
    expect(find.text('프로젝트 관리'), findsOneWidget);
    expect(find.byTooltip('보드 메뉴'), findsNothing);
    await tester.tap(find.text('프로젝트 등록'));
    await tester.pumpAndSettle();
    expect(find.byType(Dialog), findsOneWidget);
    expect(find.byTooltip('닫기'), findsOneWidget);
  });

  testWidgets('폰 리스트 기본 순서에서는 진행 중 구획이 할 일 위에 표시된다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final client = FakeDesktopClient(
      board: boardWith(
        progress: [
          {
            'id': 't2',
            'title': '진행 작업',
            'status': 'progress',
            'projectId': 'p1',
          },
        ],
      ),
    );
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('nav-list')));
    await tester.pumpAndSettle();
    final todo = tester.getTopLeft(find.byKey(const ValueKey('list-task-t1')));
    final progress = tester.getTopLeft(
      find.byKey(const ValueKey('list-task-t2')),
    );
    expect(progress.dx, todo.dx);
    expect(progress.dy, lessThan(todo.dy));
  });

  testWidgets('태블릿에서는 상태가 옆으로 늘어선 칸이 된다', (tester) async {
    await tester.binding.setSurfaceSize(tabletSize);
    final client = FakeDesktopClient(board: boardWith());

    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: tabletSize),
    );
    await tester.pumpAndSettle();

    expect(
      find.byType(CustomScrollView),
      findsNothing,
      reason: '칸반은 구획 목록을 쓰지 않는다',
    );
    final todo = tester.getTopLeft(
      find.byKey(const ValueKey('board-heading-todo')).last,
    );
    final progress = tester.getTopLeft(
      find.byKey(const ValueKey('board-heading-progress')).last,
    );
    expect(progress.dx, greaterThan(todo.dx));
    expect(progress.dy, todo.dy, reason: '상태 칸 머리글은 같은 행에 있다');
  });

  testWidgets('태스크 제목과 프로젝트 이름이 함께 보인다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    final client = FakeDesktopClient(board: boardWith());

    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    expect(find.text('할 일 하나'), findsOneWidget);
    expect(find.text('kanvibe'), findsOneWidget);
  });

  testWidgets('비어 있는 상태는 빈 자리 대신 안내를 보여 준다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    final client = FakeDesktopClient(board: boardWith());

    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    expect(find.text('이 상태에는 태스크가 없습니다.'), findsWidgets);
  });

  testWidgets('설정에서 데스크톱 연결을 열면 전환 목록이 열린다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    await tester.pumpWidget(
      wrapWithApp(
        const BoardScreen(),
        client: FakeDesktopClient(board: boardWith()),
        size: phoneSize,
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const ValueKey('nav-settings')));
    await tester.pumpAndSettle();
    final connection = find.byKey(
      const ValueKey('settings-category-connections'),
    );
    await tester.ensureVisible(connection);
    await tester.tap(connection);
    await tester.pumpAndSettle();

    expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
    expect(find.text('PC 추가'), findsOneWidget);
  });

  testWidgets('데스크탑에 닿지 못하면 되돌아갈 길을 준다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    final client = _UnreachableDesktopClient();

    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    expect(find.textContaining('데스크탑에 연결하지 못했습니다'), findsOneWidget);
    expect(find.text('다시 시도'), findsOneWidget);
  });

  testWidgets('보드에서 새 태스크를 만들러 갈 수 있다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    final client = FakeDesktopClient(board: boardWith());

    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.byTooltip('새 태스크'));
    await tester.pumpAndSettle();

    expect(find.text('브랜치 이름 *'), findsOneWidget);
  });

  testWidgets('보드를 못 불러온 동안에는 만들기 버튼을 내보이지 않는다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);

    await tester.pumpWidget(
      wrapWithApp(
        const BoardScreen(),
        client: _UnreachableDesktopClient(),
        size: phoneSize,
      ),
    );
    await tester.pumpAndSettle();

    expect(
      find.byType(FloatingActionButton),
      findsNothing,
      reason: '고를 프로젝트 목록도 함께 못 받은 상태다',
    );
  });
  group('길게 눌러 삭제', () {
    Future<FakeDesktopClient> pumpBoard(
      WidgetTester tester, {
      List<Object?> deleteErrors = const [],
      int failedPeerCount = 0,
    }) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final client = FakeDesktopClient(
        board: boardWith(),
        deleteErrors: deleteErrors,
        failedPeerCount: failedPeerCount,
      );
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
      );
      await tester.pumpAndSettle();
      await tester.longPress(find.text('할 일 하나'));
      await tester.pumpAndSettle();
      return client;
    }

    testWidgets('길게 누르면 삭제를 묻고, 취소하면 아무것도 지우지 않는다', (tester) async {
      final client = await pumpBoard(tester);

      expect(find.text('이 작업을 삭제하시겠습니까?'), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, isEmpty);
    });

    testWidgets('확인하면 변경을 지키는 삭제를 보내고 보드를 다시 불러온다', (tester) async {
      final client = await pumpBoard(tester);
      final boardCallsBefore = client.boardCalls.length;

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [(taskId: 't1', isForced: false)]);
      expect(client.boardCalls.length, greaterThan(boardCallsBefore));
      expect(find.byType(SnackBar), findsNothing);
    });

    testWidgets('꺼져 있던 다른 데스크탑에는 남았다고 알린다', (tester) async {
      await pumpBoard(tester, failedPeerCount: 2);

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();

      expect(
        find.text('다른 데스크탑 2곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.'),
        findsOneWidget,
      );
    });

    testWidgets('삭제 응답 전에 새로고침으로 카드가 사라져도 결과를 알린다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final board = boardWith();
      final pending = Completer<Map<String, dynamic>>();
      final client = _DelayedDeletionClient(board: board, pending: pending);
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
      );
      await tester.pumpAndSettle();
      await tester.longPress(find.text('할 일 하나'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      // 삭제 중 표시가 계속 움직이므로 settle 대신 화면 전환 시간만큼 넘긴다
      await tester.pump(const Duration(seconds: 1));

      (board['tasks'] as Map<String, dynamic>)['todo'] =
          <Map<String, dynamic>>[];
      await tester
          .widget<RefreshIndicator>(find.byType(RefreshIndicator))
          .onRefresh();
      await tester.pumpAndSettle();
      expect(find.text('할 일 하나'), findsNothing);

      pending.complete({'ok': true, 'failedPeerCount': 2});
      await tester.pumpAndSettle();

      expect(tester.takeException(), isNull);
      expect(
        find.text('다른 데스크탑 2곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.'),
        findsOneWidget,
      );
    });

    testWidgets('응답을 기다리는 카드는 삭제 중으로 보이고 다시 길게 눌러도 또 지우지 않는다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final pending = Completer<Map<String, dynamic>>();
      final client = _DelayedDeletionClient(
        board: boardWith(),
        pending: pending,
      );
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
      );
      await tester.pumpAndSettle();
      await tester.longPress(find.text('할 일 하나'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pump();

      // 카드는 찾기 스크롤용 GlobalKey로 감싸여 있어, 제목을 품은 카드 탭 영역으로 찾는다
      final card = find
          .ancestor(of: find.text('할 일 하나'), matching: find.byType(InkWell))
          .first;
      expect(
        find.descendant(of: card, matching: find.text('삭제하는 중…')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: card,
          matching: find.byType(LinearProgressIndicator),
        ),
        findsOneWidget,
      );

      await tester.longPress(find.text('할 일 하나'));
      await tester.pump();
      expect(find.text('이 작업을 삭제하시겠습니까?'), findsNothing);
      expect(client.deleteRequestCount, 1);

      pending.complete({'ok': true, 'failedPeerCount': 0});
      await tester.pumpAndSettle();
      expect(find.text('삭제하는 중…'), findsNothing);
    });

    testWidgets('커밋하지 않은 변경이 있으면 강제 삭제를 다시 묻고 확인하면 강제로 보낸다', (tester) async {
      final client = await pumpBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('dirty-worktree', '커밋하지 않은 변경이 있습니다'),
        ],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();
      expect(find.text('커밋하지 않은 변경이 있습니다'), findsOneWidget);
      await tester.tap(find.text('강제 삭제'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [
        (taskId: 't1', isForced: false),
        (taskId: 't1', isForced: true),
      ]);
    });

    testWidgets('강제 삭제를 취소하면 더 지우지 않는다', (tester) async {
      final client = await pumpBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('dirty-worktree', '커밋하지 않은 변경이 있습니다'),
        ],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [(taskId: 't1', isForced: false)]);
    });

    testWidgets('실패하면 사유를 SnackBar로 알리고 카드를 그대로 둔다', (tester) async {
      await pumpBoard(
        tester,
        deleteErrors: const [DesktopCommandFailure('server-error', '서버 오류')],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();

      expect(find.text('서버 오류'), findsOneWidget);
      expect(find.text('할 일 하나'), findsOneWidget);
    });

    testWidgets('깨진 저장소는 확인한 뒤 등록만 제거하고 보드를 갱신한다', (tester) async {
      final client = await pumpBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('invalid-worktree', 'Git 저장소를 찾을 수 없습니다'),
        ],
      );
      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();
      expect(find.text('태스크 등록만 제거할까요?'), findsOneWidget);
      expect(client.removedRegistrationIds, isEmpty);
      final previousFetches = client.boardCalls.length;
      await tester.tap(find.widgetWithText(TextButton, '등록만 제거'));
      await tester.pumpAndSettle();
      expect(client.removedRegistrationIds, ['t1']);
      expect(client.deleteCalls, [(taskId: 't1', isForced: false)]);
      expect(client.boardCalls.length, greaterThan(previousFetches));
    });

    testWidgets('등록 제거를 취소하면 서버에 추가 명령을 보내지 않는다', (tester) async {
      final client = await pumpBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('invalid-worktree', 'Git 저장소를 찾을 수 없습니다'),
        ],
      );
      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();
      expect(find.text('태스크 등록만 제거할까요?'), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();
      expect(client.removedRegistrationIds, isEmpty);
      expect(find.text('할 일 하나'), findsOneWidget);
    });

    testWidgets('데스크탑이 명령을 모르면 업데이트 안내를 띄운다', (tester) async {
      await pumpBoard(
        tester,
        deleteErrors: const [DesktopUpdateRequiredException()],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();

      expect(find.text('데스크탑 앱을 업데이트해 주세요'), findsOneWidget);
    });

    testWidgets('연결이 끊겨 있으면 끊김 안내를 띄운다', (tester) async {
      await pumpBoard(
        tester,
        deleteErrors: const [DesktopDisconnectedException()],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제'));
      await tester.pumpAndSettle();

      expect(find.text('데스크탑과 연결이 끊겼습니다. 연결을 확인해 주세요.'), findsOneWidget);
    });
  });
}

class _DelayedDeletionClient extends FakeDesktopClient {
  _DelayedDeletionClient({required super.board, required this.pending});

  final Completer<Map<String, dynamic>> pending;
  int deleteRequestCount = 0;

  @override
  Future<Map<String, dynamic>> runCommand(
    connection,
    DesktopCommand command, {
    Duration? timeout,
  }) {
    deleteRequestCount++;
    return pending.future;
  }
}

class _UnreachableDesktopClient extends FakeDesktopClient {
  @override
  Future<Map<String, dynamic>> fetchBoard(connection) async =>
      throw const DesktopUnreachable();
}

class DesktopUnreachable implements Exception {
  const DesktopUnreachable();
}
