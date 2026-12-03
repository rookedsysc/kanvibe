import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/application/ai_sessions_controller.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/domain/session_graph.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/presentation/session_graph.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';
import 'package:kanvibe_mobile/src/features/pane_chat/domain/pane_chat.dart';

import '../../../support/fake_desktop.dart';

const _pc = DesktopConnection(host: 'a', port: 19746, token: 'token-a');
const graphTask = BoardTask(
  id: 'task',
  title: 'Feature work',
  status: TaskStatus.progress,
  projectId: 'project',
  projectName: 'Repository',
);

class GraphDesktop extends FakeDesktopClient {
  String launch = 'first-pane-launch';
  @override
  Future<PaneChatSnapshot> fetchPaneChat(
    DesktopConnection connection,
    PaneChatTarget target, {
    bool includeScreen = true,
  }) async => PaneChatSnapshot.fromJson({
    'taskId': target.taskId,
    'paneId': target.paneId,
    'provider': 'codex',
    'targetToken': launch,
    'agentActivity': 'idle',
    'screen': 'actual terminal tail',
    'transcript': {'status': 'unavailable', 'messages': []},
  });
}

void main() {
  testWidgets('phone opens on the first pane and preserves a user pan', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final client = GraphDesktop();
    final container = ProviderContainer(
      overrides: [
        desktopClientProvider.overrideWithValue(client),
        connectionStoreProvider.overrideWithValue(
          FakeConnectionStore(
            initial: const SavedConnections(
              connections: [_pc],
              activeId: 'a:19746',
            ),
          ),
        ),
        sessionGraphProvider.overrideWith(
          (_) => const SessionGraphSnapshot([
            SessionPaneBinding(graphTask, '%21', '@7', 'codex'),
          ]),
        ),
      ],
    );
    try {
      await tester.pumpWidget(
        UncontrolledProviderScope(
          container: container,
          child: MaterialApp(
            home: Scaffold(
              body: AgentSessionGraph(
                tasks: const [graphTask],
                onOpenPane: (_, _, _) {},
              ),
            ),
          ),
        ),
      );
      for (var frame = 0; frame < 6; frame++) {
        await tester.pump(const Duration(milliseconds: 20));
      }
      final viewport = tester.getRect(find.byType(InteractiveViewer));
      final card = tester.getRect(
        find.byKey(const ValueKey(('pane', 'task', '%21', 'codex'))),
      );
      expect(card.left - viewport.left, closeTo(12, .01));
      expect(card.top - viewport.top, closeTo(40.5, .01));
      expect(card.width, 244);
      expect(card.height, 420);
      final camera = tester
          .widget<InteractiveViewer>(find.byType(InteractiveViewer))
          .transformationController!;
      camera.value = Matrix4.translationValues(-150, -100, 0);
      await tester.pump();
      container.invalidate(sessionGraphProvider);
      await tester.pump();
      await tester.pump();
      expect(camera.value.getTranslation().x, -150);
      expect(camera.value.getTranslation().y, -100);
    } finally {
      await tester.pumpWidget(const SizedBox());
      container.dispose();
      client.close();
      await tester.pump();
    }
  });
  testWidgets(
    'registered task scope, waiting preview, collapse and exact fresh launch',
    (tester) async {
      tester.view.physicalSize = const Size(1200, 700);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final client = GraphDesktop();
      const other = BoardTask(
        id: 'other',
        title: 'Feature work',
        status: TaskStatus.todo,
        projectId: 'other-project',
        projectName: 'Another repository',
      );
      final container = ProviderContainer(
        overrides: [
          connectionStoreProvider.overrideWithValue(
            FakeConnectionStore(
              initial: const SavedConnections(
                connections: [_pc],
                activeId: 'a:19746',
              ),
            ),
          ),
          desktopClientProvider.overrideWithValue(client),
          sessionGraphProvider.overrideWith(
            (ref) => const SessionGraphSnapshot([
              SessionPaneBinding(graphTask, '%21', '@7', 'codex'),
              SessionPaneBinding(other, '%21', '@7', 'codex'),
            ]),
          ),
        ],
      );
      final opens = <(String, String, String)>[];
      try {
        await tester.pumpWidget(
          UncontrolledProviderScope(
            container: container,
            child: MaterialApp(
              home: Scaffold(
                body: AgentSessionGraph(
                  tasks: const [graphTask],
                  onOpenPane: (task, window, pane) =>
                      opens.add((task.id, window, pane)),
                ),
              ),
            ),
          ),
        );
        for (var n = 0; n < 6; n++) {
          await tester.pump(const Duration(milliseconds: 20));
        }
        expect(find.text('Repository'), findsOneWidget);
        expect(find.text('Another repository'), findsNothing);
        expect(find.text('actual terminal tail'), findsOneWidget);
        expect(find.text('대기 중 1'), findsOneWidget);
        await tester.tap(find.byTooltip('터미널 열기'));
        await tester.pump();
        expect(opens, [('task', '@7', '%21')]);
        client.launch = 'second-pane-launch';
        await tester.tap(find.byTooltip('터미널 열기'));
        await tester.pump();
        expect(opens, hasLength(1));
        await tester.tap(find.text('Feature work'));
        await tester.pump();
        expect(find.text('actual terminal tail'), findsNothing);
        expect(find.text('Repository'), findsOneWidget);
      } finally {
        await tester.pumpWidget(const SizedBox());
        container.dispose();
        client.close();
        await tester.pump();
      }
    },
  );
}
