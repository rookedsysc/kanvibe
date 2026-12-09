import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/application/ai_sessions_controller.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/domain/session_graph.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/domain/agent_call_graph.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/presentation/session_graph.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_history.dart';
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
  String? session;
  List<Map<String, Object?>> messages = const [];
  final activities = <String, String>{};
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
    'agentActivity': activities[target.paneId] ?? 'idle',
    'screen': 'actual terminal tail',
    'transcript': {
      'status': session == null ? 'unavailable' : 'available',
      'sessionId': session,
      'messages': messages,
    },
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
  testWidgets('status filter tracks panes outside the canvas and results', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(390, 480);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final client = GraphDesktop()
      ..activities['%22'] = 'working'
      ..onPaneChatSubscription = (_) => {'panes': []};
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
            SessionPaneBinding(graphTask, '%22', '@7', 'codex'),
            SessionPaneBinding(graphTask, '%23', '@7', 'codex'),
            SessionPaneBinding(graphTask, '%24', '@7', 'codex'),
            SessionPaneBinding(graphTask, '%25', '@7', 'codex'),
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
      const firstPane = ValueKey(('pane', 'task', '%21', 'codex'));
      const secondPane = ValueKey(('pane', 'task', '%22', 'codex'));
      for (var frame = 0; frame < 6; frame++) {
        await tester.pump(const Duration(milliseconds: 20));
      }
      expect(find.byKey(firstPane), findsOneWidget);
      expect(find.byKey(secondPane), findsNothing);
      expect(find.text('대기 중 4'), findsOneWidget);
      await tester.tap(find.text('실행 중 1'));
      await tester.pump();
      expect(find.byKey(secondPane), findsOneWidget);
      expect(find.byKey(firstPane), findsNothing);
      client.activities['%21'] = 'working';
      await tester.pump(const Duration(seconds: 6));
      for (var frame = 0; frame < 6; frame++) {
        await tester.pump(const Duration(milliseconds: 20));
      }
      expect(find.text('실행 중 2'), findsOneWidget);
      expect(find.byKey(firstPane), findsOneWidget);
      expect(client.paneChatSubscriptionCalls, isNotEmpty);
      expect(
        client.paneChatSubscriptionCalls.map(
          (command) => (command.fields['panes']! as List).length,
        ),
        everyElement(lessThanOrEqualTo(4)),
      );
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
      final client = GraphDesktop()
        ..messages = const [
          {'role': 'user', 'text': 'latest request'},
        ];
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
        expect(find.text('latest request'), findsOneWidget);
        expect(find.text('actual terminal tail'), findsNothing);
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
        expect(find.text('latest request'), findsNothing);
        expect(find.text('Repository'), findsOneWidget);
      } finally {
        await tester.pumpWidget(const SizedBox());
        container.dispose();
        client.close();
        await tester.pump();
      }
    },
  );
  testWidgets(
    'fit contains all 1000 cards and keeps the scale on keyboard navigation',
    (tester) async {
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
            (_) => SessionGraphSnapshot([
              for (var i = 0; i < 998; i++)
                SessionPaneBinding(
                  graphTask,
                  '%${i.toString().padLeft(3, '0')}',
                  '@7',
                  'codex',
                ),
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
        await tester.pumpAndSettle();
        final viewport = find.byType(InteractiveViewer);
        final camera = tester
            .widget<InteractiveViewer>(viewport)
            .transformationController!;
        await tester.tap(find.byTooltip('그래프 맞춤'));
        await tester.pumpAndSettle();
        final fittedScale = camera.value.storage[0];
        expect(fittedScale, lessThan(.25));
        final canvas = tester.getRect(viewport);
        expect(
          find.descendant(
            of: viewport,
            matching: find.byWidgetPredicate(
              (widget) => widget is Positioned && widget.key is ValueKey,
            ),
          ),
          findsNWidgets(1000),
        );
        for (final id in ['%000', '%997']) {
          final pane = find.byKey(ValueKey(('pane', 'task', id, 'codex')));
          final bounds = tester.getRect(pane);
          expect(canvas.contains(bounds.topLeft), isTrue);
          expect(canvas.contains(bounds.bottomRight), isTrue);
        }
        expect(find.text('actual terminal tail'), findsNothing);
        await tester.sendKeyEvent(LogicalKeyboardKey.end);
        await tester.pumpAndSettle();
        expect(camera.value.storage[0], fittedScale);
        final lastPane = find.byKey(
          const ValueKey(('pane', 'task', '%997', 'codex')),
        );
        expect(
          (tester.getCenter(lastPane) - canvas.center).distance,
          lessThanOrEqualTo(1),
        );
        await tester.sendKeyEvent(LogicalKeyboardKey.equal);
        await tester.pumpAndSettle();
        expect(camera.value.storage[0], closeTo(fittedScale * 1.25, .000001));
        await tester.tap(find.byTooltip('그래프 맞춤'));
        await tester.pumpAndSettle();
        final left = await tester.startGesture(
          canvas.center - const Offset(24, 0),
        );
        final right = await tester.startGesture(
          canvas.center + const Offset(24, 0),
        );
        await left.moveBy(const Offset(-12, 0));
        await right.moveBy(const Offset(12, 0));
        await tester.pump();
        expect(camera.value.storage[0], greaterThan(fittedScale));
        expect(camera.value.storage[0], lessThan(fittedScale * 2));
        await left.up();
        await right.up();
      } finally {
        await tester.pumpWidget(const SizedBox());
        container.dispose();
        client.close();
        await tester.pump();
      }
    },
  );

  testWidgets(
    'hardware keyboard centers mounted cards in the usable viewport at each zoom and after resizing',
    (tester) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(390, 844);
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(tester.view.resetPhysicalSize);
      final client = GraphDesktop()..session = 'session';
      final navigation = <(Key, bool, bool)>[];
      const binding = SessionPaneBinding(graphTask, '%21', '@7', 'codex');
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
            (ref) => const SessionGraphSnapshot([binding]),
          ),
          agentCallGraphProvider.overrideWith(
            (ref, target) => const AgentCallGraph(
              provider: 'codex',
              sessionId: 'session',
              readAt: null,
              roots: [
                AgentCallNode(
                  id: 'sub',
                  task: 'Worker',
                  children: [
                    AgentCallNode(
                      id: 'nested',
                      task: '렌더링 병목 분석',
                      preview: [
                        ChatMessage(
                          role: 'tool',
                          toolName: 'Read',
                          text: 'board_model.rs',
                        ),
                      ],
                      children: [],
                    ),
                  ],
                ),
              ],
            ),
          ),
        ],
      );
      try {
        await tester.pumpWidget(
          UncontrolledProviderScope(
            container: container,
            child: MaterialApp(
              home: Scaffold(
                body: SafeArea(
                  child: AgentSessionGraph(
                    tasks: const [graphTask],
                    onOpenPane: (_, _, _) {},
                    onKeyboardNavigation: (card, changed, deferred) =>
                        navigation.add((card, changed, deferred)),
                  ),
                ),
              ),
            ),
          ),
        );
        Future<void> settleFrames() async {
          for (var i = 0; i < 5; i++) {
            await tester.pump(const Duration(milliseconds: 20));
          }
        }

        await settleFrames();
        final viewport = find.byKey(const ValueKey('session-graph-viewport'));
        final scope = tester
            .widgetList<Focus>(
              find.ancestor(of: viewport, matching: find.byType(Focus)),
            )
            .firstWhere((w) => w.focusNode?.debugLabel == 'Session graph');
        scope.focusNode!.requestFocus();
        await tester.pump();
        Future<void> key(LogicalKeyboardKey k) async {
          await tester.sendKeyEvent(k);
          await settleFrames();
        }

        void assertCentered((String, String, String, String) id) {
          final card = find.byKey(ValueKey(id));
          expect(card, findsOneWidget);
          final delta = tester.getCenter(card) - tester.getCenter(viewport);
          expect(
            delta.dx.abs(),
            lessThanOrEqualTo(1),
            reason: 'horizontal error for $id',
          );
          expect(
            delta.dy.abs(),
            lessThanOrEqualTo(1),
            reason: 'vertical error for $id',
          );
        }

        const root = ('project', 'project', '', '');
        const task = ('task', 'task', '', '');
        const pane = ('pane', 'task', '%21', 'codex');
        const nested = (
          'child',
          'task',
          '%21',
          'first-pane-launch/session/nested',
        );
        expect(find.text('드래그로 이동'), findsOneWidget);
        final camera = tester
            .widget<InteractiveViewer>(viewport)
            .transformationController!;
        await tester.tap(find.byTooltip('그래프 맞춤'));
        await settleFrames();
        final fittedScale = camera.value.storage[0];
        expect(fittedScale, lessThan(1));
        await key(LogicalKeyboardKey.home);
        assertCentered(root);
        expect(camera.value.storage[0], closeTo(fittedScale, .00001));
        await key(LogicalKeyboardKey.keyA);
        await key(LogicalKeyboardKey.home);
        await key(LogicalKeyboardKey.arrowRight);
        assertCentered(task);
        expect(navigation, [
          (const ValueKey(root), true, false),
          (const ValueKey(root), false, false),
          (const ValueKey(task), true, false),
        ]);
        expect(camera.value.storage[0], closeTo(fittedScale, .00001));
        camera.value = Matrix4.identity();
        await key(LogicalKeyboardKey.home);
        assertCentered(root);
        await key(LogicalKeyboardKey.arrowRight);
        assertCentered(task);
        await key(LogicalKeyboardKey.arrowRight);
        assertCentered(pane);
        for (var n = 0; n < 9; n++) {
          await key(LogicalKeyboardKey.minus);
        }
        assertCentered(pane);
        for (var n = 0; n < 13; n++) {
          await key(LogicalKeyboardKey.equal);
        }
        assertCentered(pane);
        await key(LogicalKeyboardKey.end);
        assertCentered(nested);
        final child = find.byKey(const ValueKey(nested));
        expect(tester.getSize(child), const Size(218, 108));
        expect(
          find.descendant(of: child, matching: find.text('Read')),
          findsOneWidget,
        );
        expect(
          find.descendant(of: child, matching: find.text('board_model.rs')),
          findsOneWidget,
        );
        tester.view.physicalSize = const Size(320, 568);
        await settleFrames();
        assertCentered(nested);
        tester.view.physicalSize = const Size(844, 390);
        tester.view.padding = const FakeViewPadding(
          left: 42,
          right: 21,
          bottom: 16,
        );
        tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
            const FakeAccessibilityFeatures(disableAnimations: true);
        addTearDown(tester.view.resetPadding);
        addTearDown(
          tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
        );
        await settleFrames();
        assertCentered(nested);
        await tester.tap(find.text('실행 중 0'));
        await settleFrames();
        expect(find.text('실행 중인 AI 세션이 없습니다.'), findsOneWidget);
        await tester.tap(find.widgetWithText(TextButton, '전체'));
        await settleFrames();
        assertCentered(nested);
        await key(LogicalKeyboardKey.home);
        assertCentered(root);
        await key(LogicalKeyboardKey.space);
        assertCentered(root);
        expect(find.byKey(const ValueKey(pane)), findsNothing);
        await key(LogicalKeyboardKey.arrowRight);
        assertCentered(task);
        expect(navigation.last, (const ValueKey(task), true, true));
      } finally {
        await tester.pumpWidget(const SizedBox());
        container.dispose();
        client.close();
        await tester.pump();
      }
    },
  );

  testWidgets('dragging the pane card handle resizes only that card', (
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
      final cardFinder = find.byKey(
        const ValueKey(('pane', 'task', '%21', 'codex')),
      );
      expect(tester.getRect(cardFinder).height, 420);

      await tester.drag(
        find.bySemanticsLabel('카드 높이 조절'),
        const Offset(0, -120),
      );
      await tester.pump();
      expect(tester.getRect(cardFinder).height, closeTo(300, .01));

      // 카드 몸통을 끌면 높이는 그대로이고 화면만 움직인다
      final top = tester.getRect(cardFinder).top;
      await tester.drag(cardFinder, const Offset(0, 80));
      await tester.pumpAndSettle();
      expect(tester.getRect(cardFinder).height, closeTo(300, .01));
      expect(tester.getRect(cardFinder).top, greaterThan(top));
    } finally {
      await tester.pumpWidget(const SizedBox());
      container.dispose();
      client.close();
      await tester.pump();
    }
  });

  testWidgets('dragging the pane card right edge widens the agent column', (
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
      final cardFinder = find.byKey(
        const ValueKey(('pane', 'task', '%21', 'codex')),
      );
      final defaultWidth = tester.getRect(cardFinder).width;
      expect(defaultWidth, 244);

      await tester.drag(
        find.bySemanticsLabel('에이전트 열 폭 조절'),
        const Offset(100, 0),
      );
      await tester.pump();
      expect(tester.getRect(cardFinder).width, closeTo(344, .01));

      // 가장 좁은 기본 폭보다 좁아지지 않는다
      await tester.drag(
        find.bySemanticsLabel('에이전트 열 폭 조절'),
        const Offset(-400, 0),
      );
      await tester.pump();
      expect(tester.getRect(cardFinder).width, closeTo(244, .01));
    } finally {
      await tester.pumpWidget(const SizedBox());
      container.dispose();
      client.close();
      await tester.pump();
    }
  });
}
