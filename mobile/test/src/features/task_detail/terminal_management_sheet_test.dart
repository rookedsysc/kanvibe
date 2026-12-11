import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';
import 'package:kanvibe_mobile/src/features/task_create/domain/session_type.dart';
import 'package:kanvibe_mobile/src/features/task_detail/domain/mirror_pane.dart';
import 'package:kanvibe_mobile/src/features/task_detail/data/terminal_management_repository.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/terminal_management_sheet.dart';

import '../../../support/fake_desktop.dart';

void main() {
  tearDown(
    () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(ClipboardImageReader.channel, null),
  );
  testWidgets(
    'tab rename and accessible order controls send the selected tab mutation',
    (tester) async {
      final calls =
          <({String method, List<String> path, Map<String, dynamic>? body})>[];
      final client =
          FakeDesktopClient(
              surfaces: const TaskSurfaces(
                tabs: [
                  MirrorTab(id: '@1', name: 'first', panes: []),
                  MirrorTab(id: '@2', name: 'second', panes: []),
                ],
              ),
            )
            ..onJsonRequest = (method, segments, query, body) async {
              calls.add((method: method, path: segments, body: body));
              return {'success': true};
            };
      await tester.pumpWidget(
        ProviderScope(
          overrides: [
            desktopClientProvider.overrideWithValue(client),
            connectionStoreProvider.overrideWithValue(
              FakeConnectionStore(
                initial: const SavedConnections(
                  connections: [
                    DesktopConnection(host: 'pc', port: 4885, token: 'paired'),
                  ],
                  activeId: 'pc:4885',
                ),
              ),
            ),
          ],
          child: MaterialApp(
            theme: buildAppTheme(),
            home: const Scaffold(
              body: TerminalManagementSheet(
                taskId: 'task',
                selectedPaneId: '%1',
                isRemote: true,
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('first'));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const ValueKey('terminal-tab-name')),
        'renamed',
      );
      await tester.tap(find.widgetWithText(FilledButton, '변경'));
      await tester.pumpAndSettle();
      expect(calls.last.method, 'PATCH');
      expect(calls.last.path, ['tasks', 'task', 'tabs', '@1']);
      expect(calls.last.body, {'name': 'renamed'});
      await tester.tap(find.byTooltip('탭 뒤로 이동').first);
      await tester.pumpAndSettle();
      expect(calls.last.method, 'POST');
      expect(calls.last.path, ['tasks', 'task', 'tabs', '@1', 'move']);
      expect(calls.last.body, {'index': 1});
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(
            ClipboardImageReader.channel,
            (_) async => null,
          );
      final before = calls.length;
      await tester.tap(find.byKey(const ValueKey('paste-clipboard-image')));
      await tester.pumpAndSettle();
      expect(find.text('클립보드에 이미지가 없습니다.'), findsOneWidget);
      expect(calls.length, before);
    },
  );

  group('pane 이름', () {
    const namedPane = MirrorPane(
      id: '%1',
      tabId: '@1',
      tabName: 'work',
      command: 'zsh',
      left: 0,
      top: 0,
      width: 80,
      height: 24,
      title: 'api',
    );

    Future<List<({String method, List<String> path, Object? body})>> pumpSheet(
      WidgetTester tester,
      SessionType sessionType,
    ) async {
      final calls = <({String method, List<String> path, Object? body})>[];
      final client =
          FakeDesktopClient(
              surfaces: TaskSurfaces(
                sessionType: sessionType,
                tabs: const [
                  MirrorTab(id: '@1', name: 'work', panes: [namedPane]),
                ],
              ),
            )
            ..onJsonRequest = (method, segments, query, body) async {
              calls.add((method: method, path: segments, body: body));
              return {'success': true};
            };
      await tester.pumpWidget(
        ProviderScope(
          overrides: [
            desktopClientProvider.overrideWithValue(client),
            connectionStoreProvider.overrideWithValue(
              FakeConnectionStore(
                initial: const SavedConnections(
                  connections: [
                    DesktopConnection(host: 'pc', port: 4885, token: 'paired'),
                  ],
                  activeId: 'pc:4885',
                ),
              ),
            ),
          ],
          child: MaterialApp(
            theme: buildAppTheme(),
            home: const Scaffold(
              body: TerminalManagementSheet(
                taskId: 'task',
                selectedPaneId: '%1',
                isRemote: false,
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      return calls;
    }

    testWidgets('선택한 멀티플렉서 pane의 이름을 지금 이름에서 고쳐 보낸다', (tester) async {
      final calls = await pumpSheet(tester, SessionType.tmux);

      await tester.tap(find.byKey(const ValueKey('rename-selected-pane')));
      await tester.pumpAndSettle();
      final field = find.byKey(const ValueKey('terminal-pane-name'));
      expect(
        tester
            .widget<EditableText>(
              find.descendant(of: field, matching: find.byType(EditableText)),
            )
            .controller
            .text,
        'api',
      );
      // 앱 테마의 FilledButton은 가로를 꽉 채운다. 대화상자에서 그대로 쓰면 변경 버튼이 취소 아래로 밀려난다
      final cancel = tester.getRect(find.widgetWithText(OutlinedButton, '취소'));
      final confirm = tester.getRect(find.widgetWithText(FilledButton, '변경'));
      expect(confirm.center.dy, cancel.center.dy);
      expect(confirm.left, greaterThan(cancel.right));
      await tester.enterText(field, ' api server ');
      await tester.tap(find.widgetWithText(FilledButton, '변경'));
      await tester.pumpAndSettle();

      expect(calls.last.method, 'PATCH');
      expect(calls.last.path, ['tasks', 'task', 'panes', '%1']);
      expect(calls.last.body, {'name': 'api server'});
      expect(find.text('pane 이름을 변경했습니다.'), findsOneWidget);
    });

    testWidgets('plain 터미널에는 pane 이름 변경을 보이지 않는다', (tester) async {
      await pumpSheet(tester, SessionType.terminal);

      expect(find.byKey(const ValueKey('rename-selected-pane')), findsNothing);
    });

    test('붙인 이름을 보이고, 없으면 실행 명령 대신 Pane N을 보인다', () {
      expect(namedPane.displayName(1), 'api');
      const unnamed = MirrorPane(
        id: '%2',
        tabId: '@1',
        tabName: 'work',
        command: 'vim',
        left: 0,
        top: 0,
        width: 80,
        height: 24,
        title: '  ',
      );
      expect(unnamed.name, isNull);
      expect(unnamed.displayName(2), 'Pane 2');
      expect(
        MirrorPane.fromJson({'id': '%3', 'command': 'vim', 'title': 'editor'})!
            .title,
        'editor',
      );
    });
  });
}
