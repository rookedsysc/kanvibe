import 'package:kanvibe_mobile/src/features/notifications/domain/inbox_notification.dart';
import 'package:kanvibe_mobile/src/features/notifications/presentation/sync_review_screen.dart';
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/board_screen.dart';
import 'package:kanvibe_mobile/src/features/notifications/presentation/notification_center_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';

import '../../../support/fake_desktop.dart';
import '../../../support/fake_notification_inbox.dart';

const _connectionId = '127.0.0.1:9736';

Future<void> _openInbox(WidgetTester tester, InboxDesktopClient client) async {
  await tester.binding.setSurfaceSize(phoneSize);
  addTearDown(() => tester.binding.setSurfaceSize(null));
  await tester.pumpWidget(
    wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
  );
  await tester.pumpAndSettle();
  await tester.tap(find.byTooltip('알림'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets(
    'sync review notification opens the authenticated review without a task lookup',
    (tester) async {
      final notice = InboxNotification.fromJson({
        'id': 'sync-1',
        'title': '동기화 검토 안내',
        'body': '결과를 확인하세요',
        'taskId': null,
        'isRead': false,
        'createdAt': '2026-11-13T00:00:00Z',
        'actionType': 'background-sync-review',
      })!;
      expect(notice.asRead().hasSyncReview, isTrue);
      final client = InboxDesktopClient();
      client.notificationsByConnection[_connectionId] = [notice];
      client.onJsonRequest = (method, segments, query, body) async {
        if (segments.join('/') == 'sync/status') {
          return {
            'status': {
              'phase': 'idle',
              'isRunning': false,
              'completedStages': 0,
              'reviewNeeded': false,
              'boardUpdated': false,
              'error': null,
            },
          };
        }
        expect(segments, ['notifications', 'sync-1', 'review']);
        return {
          'review': {
            'mergedPullRequests': [],
            'registeredWorktrees': [],
            'pulledTasks': [],
            'failures': [],
          },
        };
      };
      await _openInbox(tester, client);
      await tester.tap(find.text('동기화 검토 안내'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(find.byType(CircularProgressIndicator), findsNothing);
      expect(find.byType(SyncReviewScreen), findsOneWidget);
      expect(client.fetchedTasks, isEmpty);
      expect(client.readCalls.single.id, 'sync-1');
    },
  );

  testWidgets('보드의 알림 버튼에서 데스크톱 알림함을 연다', (tester) async {
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      wrapWithApp(
        const BoardScreen(),
        client: FakeDesktopClient(),
        size: phoneSize,
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byTooltip('알림'), findsOneWidget);
    await tester.tap(find.byTooltip('알림'));
    await tester.pumpAndSettle();
    expect(find.text('알림이 없습니다.'), findsOneWidget);
    expect(find.text('알림 센터'), findsOneWidget);
    expect(find.text('알림 설정'), findsOneWidget);
  });

  testWidgets('알림 센터는 뒤 화면을 밀어 넣는 시트로 열리고 아래로 끌면 닫힌다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [inboxNotice()];
    await tester.binding.setSurfaceSize(phoneSize);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();
    final boardBefore = tester.getRect(find.byType(BoardScreen));

    await tester.tap(find.byTooltip('알림'));
    await tester.pumpAndSettle();

    final route = ModalRoute.of(
      tester.element(find.byType(NotificationCenterScreen)),
    );
    expect(route, isA<CupertinoSheetRoute<void>>());
    final boardBehind = tester.getRect(find.byType(BoardScreen));
    expect(boardBehind.width, lessThan(boardBefore.width));

    final fetches = client.inboxFetches.length;
    await tester.tap(find.byTooltip('새로고침'));
    await tester.pumpAndSettle();
    expect(client.inboxFetches.length, fetches + 1);

    await tester.drag(find.text('알림 n1'), const Offset(0, 600));
    await tester.pumpAndSettle();
    expect(find.byType(NotificationCenterScreen), findsNothing);
    expect(tester.getRect(find.byType(BoardScreen)), boardBefore);
  });

  testWidgets('모두 읽음을 누르면 데스크톱의 알림과 헤더의 배지를 갱신한다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [
      inboxNotice(),
      inboxNotice(id: 'read', isRead: true),
    ];
    await _openInbox(tester, client);
    expect(find.text('알림 n1'), findsOneWidget);
    expect(find.text('알림 read'), findsOneWidget);
    await tester.tap(find.text('모두 읽음'));
    await tester.pumpAndSettle();
    expect(client.readAllCalls, [_connectionId]);
    await tester.tap(find.byType(CloseButton));
    await tester.pumpAndSettle();
    final badge = tester.widget<Badge>(
      find.descendant(of: find.byTooltip('알림'), matching: find.byType(Badge)),
    );
    expect(badge.isLabelVisible, isFalse);
  });

  testWidgets('알림 선택은 최신 태스크를 조회하고 읽음 처리한 뒤 연다', (tester) async {
    final client = InboxDesktopClient(
      tasksById: const {
        'task-1': {'id': 'task-1', 'title': '갱신된 태스크 제목', 'status': 'review'},
      },
    );
    client.notificationsByConnection[_connectionId] = [inboxNotice()];
    await _openInbox(tester, client);
    await tester.tap(find.text('알림 n1'));
    await tester.pumpAndSettle();
    expect(find.byType(TaskDetailScreen), findsOneWidget);
    expect(find.text('갱신된 태스크 제목'), findsWidgets);
    expect(client.fetchedTasks, ['task-1']);
    expect(
      client.notificationsByConnection[_connectionId]!.single.isRead,
      isTrue,
    );
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(find.text('알림 n1'), findsOneWidget);
  });

  testWidgets('pane을 아는 알림은 읽음 처리 뒤에도 그 pane으로 태스크를 연다', (tester) async {
    final client = InboxDesktopClient(
      tasksById: const {
        'task-1': {'id': 'task-1', 'title': '갱신된 태스크 제목', 'status': 'review'},
      },
    );
    client.notificationsByConnection[_connectionId] = [
      inboxNotice(paneId: 'w1:p2'),
    ];
    await _openInbox(tester, client);
    await tester.tap(find.text('알림 n1'));
    await tester.pumpAndSettle();

    final detail = tester.widget<TaskDetailScreen>(
      find.byType(TaskDetailScreen),
    );
    expect(detail.initialPaneId, 'w1:p2');
    expect(detail.shouldOpenTaskWhenPaneMissing, isTrue);
  });

  test('알림 JSON의 paneId는 비어 있지 않을 때만 읽는다', () {
    InboxNotification? parse(Object? paneId) => InboxNotification.fromJson({
      'id': 'n1',
      'title': 't',
      'body': 'b',
      'taskId': 'task-1',
      'isRead': false,
      'createdAt': '2026-11-13T00:00:00Z',
      'paneId': paneId,
    });

    expect(parse('%3')!.paneId, '%3');
    expect(parse('%3')!.asRead().paneId, '%3');
    expect(parse('')!.paneId, isNull);
    expect(parse(null)!.paneId, isNull);
    expect(parse(3)!.paneId, isNull);
  });

  test('알림 JSON의 taskContext는 상태 줄이 있을 때만 읽고 빈 값은 비운다', () {
    InboxNotification parse(Object? taskContext) => InboxNotification.fromJson({
      'id': 'n1',
      'title': 't',
      'body': 'b',
      'taskId': 'task-1',
      'isRead': false,
      'createdAt': '2026-11-13T00:00:00Z',
      'taskContext': taskContext,
    })!;

    final full = parse({
      'sshHost': 'devbox',
      'statusMessage': '알림 정리: review로 변경',
      'description': '머신과 설명',
      'lastAssistantMessage': '마쳤습니다',
    });
    expect(full.taskContext!.sshHost, 'devbox');
    expect(full.taskContext!.statusMessage, '알림 정리: review로 변경');
    expect(full.taskContext!.description, '머신과 설명');
    expect(full.taskContext!.lastAssistantMessage, '마쳤습니다');
    expect(full.asRead().taskContext, same(full.taskContext));
    final local = parse({
      'statusMessage': '상태',
      'sshHost': '',
      'description': '',
    });
    expect(local.taskContext!.sshHost, isNull);
    expect(local.taskContext!.description, isNull);
    expect(parse({'sshHost': 'devbox'}).taskContext, isNull);
    expect(parse(null).taskContext, isNull);
  });

  testWidgets('작업 알림은 머신·상태·설명을 나눠 보이고 답변과 옛 본문은 4줄에서 자른다', (tester) async {
    const surface = Size(400, 2400);
    await tester.binding.setSurfaceSize(surface);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    String lines(String prefix, int count) =>
        List.generate(count, (index) => '$prefix ${index + 1}번째 줄').join('\n');
    InboxNotification notice(
      String id, {
      Map<String, Object?>? taskContext,
      String body = '본문',
    }) => InboxNotification.fromJson({
      'id': id,
      'title': '제목 $id',
      'body': body,
      'taskId': 'task-1',
      'isRead': true,
      'createdAt': '2026-11-13T00:00:00Z',
      'taskContext': taskContext,
    })!;
    Map<String, Object?> context(String? sshHost, int answerLines) => {
      'sshHost': sshHost,
      'statusMessage': '알림 정리: review로 변경',
      'description': '머신과 설명을 나눠 보인다',
      'lastAssistantMessage': lines('답변', answerLines),
    };
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [
      notice('remote-long', taskContext: context('devbox', 30)),
      notice('local-short', taskContext: context(null, 4)),
      notice('old-long', body: lines('옛 본문', 30)),
      notice('old-short', body: lines('옛 본문', 4)),
    ];
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          desktopClientProvider.overrideWithValue(client),
          connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
        ],
        child: MaterialApp(
          theme: buildAppTheme(),
          home: const NotificationCenterScreen(),
        ),
      ),
    );
    await tester.pumpAndSettle();
    double rowHeight(String id) => tester
        .getSize(
          find.ancestor(
            of: find.text('제목 $id'),
            matching: find.byType(ListTile),
          ),
        )
        .height;

    expect(tester.takeException(), isNull);
    expect(find.text('devbox'), findsOneWidget);
    expect(find.text('로컬'), findsOneWidget);
    expect(find.text('알림 정리: review로 변경'), findsNWidgets(2));
    expect(find.text('머신과 설명을 나눠 보인다'), findsNWidgets(2));
    expect(rowHeight('remote-long'), rowHeight('local-short'));
    expect(rowHeight('old-long'), rowHeight('old-short'));
    expect(rowHeight('remote-long'), greaterThan(rowHeight('old-short')));
  });

  testWidgets('삭제된 태스크는 안내하고 알림함에 남는다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [inboxNotice()];
    await _openInbox(tester, client);
    await tester.tap(find.text('알림 n1'));
    await tester.pumpAndSettle();
    expect(find.byType(TaskDetailScreen), findsNothing);
    expect(find.text('태스크가 삭제되었거나 더 이상 존재하지 않습니다.'), findsOneWidget);
    expect(find.text('알림 n1'), findsOneWidget);
  });

  testWidgets('태스크 없는 알림도 내용을 확인하고 모두 읽음 처리한다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [
      inboxNotice(taskId: null),
      inboxNotice(id: 'n2'),
    ];
    await _openInbox(tester, client);
    expect(find.text('알림 n1'), findsOneWidget);
    await tester.tap(find.text('알림 n1'));
    await tester.pumpAndSettle();
    expect(find.byType(TaskDetailScreen), findsNothing);
    expect(client.fetchedTasks, isEmpty);
    await tester.tap(find.text('모두 읽음'));
    await tester.pumpAndSettle();
    expect(client.readAllCalls, [_connectionId]);
    expect(
      client.notificationsByConnection[_connectionId]!.every(
        (entry) => entry.isRead,
      ),
      isTrue,
    );
  });

  testWidgets('조회 실패 뒤 다시 시도하면 알림을 표시한다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [inboxNotice()];
    client.onFetch = (_) async => throw const DesktopRequestException(500);
    await _openInbox(tester, client);
    expect(find.textContaining('알림을 불러오지 못했습니다'), findsOneWidget);
    client.onFetch = null;
    await tester.ensureVisible(find.text('다시 시도'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('다시 시도'));
    await tester.pumpAndSettle();
    expect(find.text('알림 n1'), findsOneWidget);
  });

  testWidgets('읽음 실패 시 미읽음을 유지하고 안내한다', (tester) async {
    final client = InboxDesktopClient();
    client.notificationsByConnection[_connectionId] = [
      inboxNotice(taskId: null),
    ];
    client.onRead = () async => throw const DesktopRequestException(500);
    await _openInbox(tester, client);
    await tester.ensureVisible(find.text('알림 n1'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('알림 n1'));
    await tester.pumpAndSettle();
    expect(find.text('읽음 처리하지 못했습니다. 다시 시도해 주세요.'), findsOneWidget);
    expect(find.text('알림 n1'), findsOneWidget);
    expect(
      client.notificationsByConnection[_connectionId]!.single.isRead,
      isFalse,
    );
  });

  for (final size in [const Size(375, 812), const Size(812, 375), tabletSize]) {
    testWidgets('알림함은 $size에서 큰 글자와 긴 내용으로도 넘치지 않는다', (tester) async {
      await tester.binding.setSurfaceSize(size);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      final client = InboxDesktopClient();
      client.notificationsByConnection[_connectionId] = [
        inboxNotice(id: '긴 알림 제목 ' * 15),
      ];
      await tester.pumpWidget(
        ProviderScope(
          overrides: [
            desktopClientProvider.overrideWithValue(client),
            connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
          ],
          child: MaterialApp(
            theme: buildAppTheme(),
            builder: (context, child) => MediaQuery(
              data: MediaQuery.of(context).copyWith(
                textScaler: TextScaler.linear(2),
                disableAnimations: true,
              ),
              child: child!,
            ),
            home: const NotificationCenterScreen(),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      for (final tooltip in ['모두 읽음', '새로고침']) {
        final size = tester.getSize(find.byTooltip(tooltip));
        expect(size.width, greaterThanOrEqualTo(48));
        expect(size.height, greaterThanOrEqualTo(48));
      }
    });
  }
}
