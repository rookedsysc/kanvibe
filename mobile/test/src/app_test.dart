import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/app.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/board_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/widgets/board_navigation.dart';
import 'package:kanvibe_mobile/src/features/connection/presentation/connection_screen.dart';
import 'package:kanvibe_mobile/src/features/connection/presentation/desktop_connections_screen.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';

import '../support/fake_desktop.dart';

Future<FakeConnectionStore> pumpApp(
  WidgetTester tester, {
  required FakeDesktopClient client,
  FakeConnectionStore? initialStore,
  Size size = phoneSize,
}) async {
  await tester.binding.setSurfaceSize(size);
  final store = initialStore ?? FakeConnectionStore();

  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        desktopClientProvider.overrideWithValue(client),
        connectionStoreProvider.overrideWithValue(store),
      ],
      child: const KanvibeMobileApp(),
    ),
  );
  await tester.pumpAndSettle();
  return store;
}

Future<void> openConnections(WidgetTester tester) async {
  await tester.tap(find.byKey(const ValueKey('nav-settings')));
  await tester.pumpAndSettle();
  final category = find.byKey(const ValueKey('settings-category-connections'));
  await tester.ensureVisible(category);
  await tester.tap(category);
  await tester.pumpAndSettle();
}

void main() {
  const pcA = DesktopConnection(
    host: '127.0.0.1',
    port: 9736,
    token: 'token-a',
    name: '작업실',
  );
  const pcB = DesktopConnection(
    host: '127.0.0.2',
    port: 19736,
    token: 'token-b',
    name: '집 PC',
  );
  final twoPcs = SavedConnections(connections: [pcA, pcB], activeId: pcA.id);
  testWidgets('외부 작업 링크가 지정 pane에 열리고 시스템 뒤로 가면 리스트가 보인다', (tester) async {
    final client = FakeDesktopClient(
      tasksById: {
        'direct': {'id': 'direct', 'title': '직접 연 작업', 'status': 'todo'},
      },
    );
    await pumpApp(
      tester,
      client: client,
      initialStore: FakeConnectionStore(initial: twoPcs),
      size: const Size(320, 568),
    );
    final navigator = tester.state<NavigatorState>(find.byType(Navigator));
    navigator.pushNamed('kanvibe://app/task/direct?windowId=w0&paneId=p1');
    await tester.pumpAndSettle();
    final detail = tester.widget<TaskDetailScreen>(
      find.byType(TaskDetailScreen),
    );
    expect(detail.task.id, 'direct');
    expect(detail.initialPaneId, 'p1');
    expect(detail.initialWindowId, 'w0');
    expect(detail.returnToList, isTrue);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('list-task-query')), findsOneWidget);
    expect(find.byType(TaskDetailScreen), findsNothing);
  });

  testWidgets('앱이 종료된 상태에서 들어온 작업 링크의 리스트 복귀 버튼이 동작한다', (tester) async {
    tester.platformDispatcher.defaultRouteNameTestValue =
        'kanvibe://app/task/cold?windowId=w1&paneId=p2';
    addTearDown(tester.platformDispatcher.clearDefaultRouteNameTestValue);
    final client = FakeDesktopClient(
      tasksById: {
        'cold': {'id': 'cold', 'title': '시작 작업', 'status': 'todo'},
      },
    );
    await pumpApp(
      tester,
      client: client,
      initialStore: FakeConnectionStore(initial: twoPcs),
      size: const Size(320, 568),
    );
    final detail = tester.widget<TaskDetailScreen>(
      find.byType(TaskDetailScreen),
    );
    expect(detail.task.id, 'cold');
    expect(detail.initialPaneId, 'p2');
    await tester.tap(find.byKey(const ValueKey('back-to-task-list')));
    await tester.pumpAndSettle();
    expect(find.byType(TaskDetailScreen), findsNothing);
    expect(find.byKey(const ValueKey('list-task-query')), findsOneWidget);
  });
  final boards = {
    pcA.host: {
      'tasks': {
        'todo': [
          {'id': 'a', 'title': 'A의 태스크', 'status': 'todo'},
        ],
      },
    },
    pcB.host: {
      'tasks': {
        'todo': [
          {'id': 'b', 'title': 'B의 태스크', 'status': 'todo'},
        ],
      },
    },
  };

  testWidgets('보드 서랍의 PC 관리와 추가 화면은 설정 탭을 유지한다', (tester) async {
    await pumpApp(
      tester,
      client: FakeDesktopClient(boardsByHost: boards),
      initialStore: FakeConnectionStore(initial: twoPcs),
      size: tabletSize,
    );
    tester.state<ScaffoldState>(find.byType(Scaffold).first).openDrawer();
    await tester.pumpAndSettle();
    await tester.tap(find.text('데스크톱 연결'));
    await tester.pumpAndSettle();

    bool settingsSelected() => tester
        .widget<BoardNavigation>(find.byType(BoardNavigation))
        .settingsSelected;
    expect(settingsSelected(), isTrue);
    await tester.tap(find.byKey(const ValueKey('nav-settings')));
    await tester.pumpAndSettle();
    expect(find.text('데스크톱 연결 관리'), findsOneWidget);

    await tester.tap(find.text('PC 추가'));
    await tester.pumpAndSettle();
    expect(find.byType(ConnectionScreen), findsOneWidget);
    expect(settingsSelected(), isTrue);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.byType(BoardScreen), findsOneWidget);
  });

  testWidgets('다른 PC의 선택 버튼을 누르면 그 PC의 보드가 열린다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(boardsByHost: boards),
      initialStore: FakeConnectionStore(initial: twoPcs),
    );
    await openConnections(tester);

    final select = find.widgetWithText(TextButton, '선택');
    expect(select, findsOneWidget);
    expect(find.text('현재 사용 중'), findsOneWidget);
    await tester.tap(select);
    await tester.pumpAndSettle();
    expect((await store.readRegistry()).activeId, pcB.id);
    expect(find.text('B의 태스크'), findsOneWidget);
  });

  testWidgets('모바일 연결 설정에서 PC를 바꾸면 새 보드로 돌아간다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(boardsByHost: boards),
      initialStore: FakeConnectionStore(initial: twoPcs),
    );
    await tester.tap(find.byKey(const ValueKey('nav-settings')));
    await tester.pumpAndSettle();
    expect(find.text('기기 설정'), findsNothing);
    final category = find.byKey(
      const ValueKey('settings-category-connections'),
    );
    await tester.ensureVisible(category);
    await tester.tap(category);
    await tester.pumpAndSettle();
    expect(find.text('데스크톱 연결 관리'), findsOneWidget);
    await tester.tap(find.text('집 PC'));
    await tester.pumpAndSettle();
    expect((await store.readRegistry()).activeId, pcB.id);
    expect(find.text('B의 태스크'), findsOneWidget);
  });

  for (final size in [phoneSize, tabletSize]) {
    testWidgets('${size.width}dp에서 PC 전환 후 해당 보드를 표시하고 다른 토큰은 보존한다', (
      tester,
    ) async {
      final client = FakeDesktopClient(boardsByHost: boards);
      final store = await pumpApp(
        tester,
        client: client,
        initialStore: FakeConnectionStore(initial: twoPcs),
        size: size,
      );
      expect(find.text('A의 태스크'), findsOneWidget);

      await openConnections(tester);
      await tester.pumpAndSettle();
      expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
      await tester.tap(find.text('집 PC'));
      await tester.pumpAndSettle();

      expect(find.text('B의 태스크'), findsOneWidget);
      expect((await store.readRegistry()).connections, hasLength(2));
      expect((await store.readRegistry()).activeConnection?.id, pcB.id);
      expect(client.unpairCalls, isEmpty);
    });
  }

  for (final size in [phoneSize, tabletSize]) {
    testWidgets('${size.width}dp에서 PC 별칭을 수정하고 취소하면 저장하지 않는다', (tester) async {
      final store = await pumpApp(
        tester,
        client: FakeDesktopClient(boardsByHost: boards),
        initialStore: FakeConnectionStore(initial: twoPcs),
        size: size,
      );
      await openConnections(tester);
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('집 PC 이름 수정'));
      await tester.pumpAndSettle();
      expect(find.widgetWithText(TextFormField, '집 PC'), findsOneWidget);
      await tester.enterText(find.byType(TextFormField), '  새 별칭  ');
      await tester.tap(find.text('저장'));
      await tester.pumpAndSettle();
      expect(find.text('새 별칭'), findsOneWidget);
      expect((await store.readRegistry()).activeId, pcA.id);
      expect((await store.readRegistry()).find(pcB.id)?.name, '새 별칭');

      await tester.tap(find.byTooltip('새 별칭 이름 수정'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextFormField), '버릴 이름');
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();
      expect(find.text('새 별칭'), findsOneWidget);
      expect((await store.readRegistry()).find(pcB.id)?.name, '새 별칭');
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('별칭 저장 실패는 이전 이름을 유지하고 오류를 알린다', (tester) async {
    await pumpApp(
      tester,
      client: FakeDesktopClient(boardsByHost: boards),
      initialStore: _FailingConnectionStore(initial: twoPcs),
    );
    await openConnections(tester);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('작업실 이름 수정'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextFormField), '저장 실패');
    await tester.tap(find.text('저장'));
    await tester.pumpAndSettle();
    expect(find.text('작업실'), findsOneWidget);
    expect(find.text('PC 이름을 저장하지 못했습니다. 다시 시도해 주세요.'), findsOneWidget);
  });

  testWidgets('PC 추가 폼으로 새 PC를 등록한 뒤 새 보드로 이동한다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(pairToken: 'token-b', boardsByHost: boards),
      initialStore: FakeConnectionStore(
        initial: SavedConnections(connections: [pcA], activeId: pcA.id),
      ),
    );
    await openConnections(tester);
    await tester.pumpAndSettle();
    await tester.tap(find.text('PC 추가'));
    await tester.pumpAndSettle();

    for (final tab in ['kanban', 'list', 'sessions', 'settings']) {
      expect(find.byKey(ValueKey('nav-$tab')).hitTestable(), findsOneWidget);
    }
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
    await tester.tap(find.text('PC 추가'));
    await tester.pumpAndSettle();
    final fields = find.byType(TextFormField);
    await tester.enterText(fields.at(0), '집 PC');
    await tester.enterText(fields.at(1), pcB.host);
    await tester.enterText(fields.at(2), '${pcB.port}');
    await tester.enterText(fields.at(3), '123456');
    await tester.ensureVisible(find.text('연결'));
    await tester.tap(find.text('연결'));
    await tester.pumpAndSettle();

    expect(find.text('B의 태스크'), findsOneWidget);
    expect((await store.readRegistry()).connections, hasLength(2));
    expect((await store.readRegistry()).activeConnection?.name, '집 PC');
  });

  testWidgets('현재 PC를 삭제하면 남은 PC를 직접 선택할 수 있다', (tester) async {
    final client = FakeDesktopClient(boardsByHost: boards);
    final store = await pumpApp(
      tester,
      client: client,
      initialStore: FakeConnectionStore(initial: twoPcs),
    );
    await openConnections(tester);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('작업실 삭제'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('삭제').last);
    await tester.pumpAndSettle();

    expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
    expect(find.text('작업할 PC를 선택해 주세요.'), findsOneWidget);
    expect(client.unpairCalls.single.id, pcA.id);
    expect((await store.readRegistry()).connections, hasLength(1));
    await tester.tap(find.text('집 PC'));
    await tester.pumpAndSettle();
    expect(find.text('B의 태스크'), findsOneWidget);
  });

  testWidgets('PC가 꺼져 있어도 목록에서는 삭제하고 원격 해제 안내를 보여 준다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(
        unpairError: const DesktopRequestException(503),
      ),
    );
    await openConnections(tester);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('127.0.0.1 삭제'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('삭제').last);
    await tester.pumpAndSettle();

    expect((await store.readRegistry()).connections, isEmpty);
    expect(find.byType(ConnectionScreen), findsOneWidget);
    expect(
      find.textContaining('PC의 KanVibe 설정에서도 이 기기를 삭제해 주세요'),
      findsOneWidget,
    );
  });

  testWidgets('현재 PC의 401은 다른 PC의 저장 정보를 남기고 선택 화면으로 보낸다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(boardError: const DesktopRequestException(401)),
      initialStore: FakeConnectionStore(initial: twoPcs),
    );

    expect(find.byType(DesktopConnectionsScreen), findsOneWidget);
    expect((await store.readRegistry()).connections.map((pc) => pc.id), [
      pcB.id,
    ]);
    expect((await store.readRegistry()).activeConnection, isNull);
  });

  testWidgets('데스크탑이 토큰을 거절하면 페어링 화면으로 되돌린다', (tester) async {
    final client = FakeDesktopClient(
      boardError: const DesktopRequestException(401),
    );
    final store = await pumpApp(tester, client: client);

    /// 데스크탑에서 기기 연결을 끊으면 남은 토큰으로는 아무것도 못 한다.
    /// 네트워크를 확인하라는 안내만 남으면 다시 붙을 길이 없다.
    expect(find.byType(ConnectionScreen), findsOneWidget);
    expect(find.byType(BoardScreen), findsNothing);
    expect(
      (await store.readRegistry()).connections,
      isEmpty,
      reason: '기기에 남은 토큰까지 지워야 다음 실행에서도 페어링 화면으로 열린다',
    );
  });

  testWidgets('토큰 문제가 아닌 실패는 보드에서 다시 시도하게 둔다', (tester) async {
    final store = await pumpApp(
      tester,
      client: FakeDesktopClient(boardError: const DesktopRequestException(503)),
    );

    expect(find.byType(BoardScreen), findsOneWidget);
    expect(find.text('다시 시도'), findsOneWidget);
    expect(
      (await store.readRegistry()).connections,
      isNotEmpty,
      reason: '데스크탑이 잠깐 못 받은 것뿐이면 페어링을 날릴 이유가 없다',
    );
  });

  testWidgets('이미 거절된 토큰은 데스크탑을 부르지 않고 기기에서만 지운다', (tester) async {
    final client = FakeDesktopClient(
      boardError: const DesktopRequestException(401),
    );
    final store = await pumpApp(tester, client: client);

    /// 사용자가 누른 끊기와 달리, 여기서는 데스크탑이 이미 이 토큰을 물린 뒤다.
    /// 그 토큰으로 기기 삭제를 요청해 봐야 401만 한 번 더 받고 두 뜻이 뒤섞인다.
    expect(client.unpairCalls, isEmpty);
    expect((await store.readRegistry()).connections, isEmpty);
  });
}

class _FailingConnectionStore extends FakeConnectionStore {
  _FailingConnectionStore({super.initial});

  @override
  Future<void> writeRegistry(SavedConnections registry) async {
    throw StateError('storage unavailable');
  }
}
