import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_command.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/data/board_snapshot.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/chat_history/presentation/chat_history_screen.dart';
import 'package:kanvibe_mobile/src/features/pane_chat/domain/pane_chat.dart';
import 'package:kanvibe_mobile/src/features/pane_chat/presentation/pane_chat_view.dart';
import 'package:kanvibe_mobile/src/features/task_create/domain/session_type.dart';
import 'package:kanvibe_mobile/src/features/task_create/presentation/create_task_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/domain/mirror_pane.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/pane_terminal_view.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/terminal_chrome_header.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/terminal_tab_overview_sheet.dart';
import 'package:xterm/xterm.dart' as xterm;

import '../../../support/fake_desktop.dart';
import '../../../support/terminal_strip.dart';
import '../../../support/fake_notification_inbox.dart';

/// 데스크탑 스크린샷과 같은 모양. window 하나가 좌우 두 pane으로 갈려 있고, 두 번째 window가 하나 더 있다
const _twoPaneWindow = MirrorTab(
  id: '@10',
  name: 'kanvibe',
  panes: [
    MirrorPane(
      id: '%19',
      tabId: '@10',
      tabName: 'kanvibe',
      command: 'claude',
      left: 0,
      top: 0,
      width: 50,
      height: 30,
    ),
    MirrorPane(
      id: '%20',
      tabId: '@10',
      tabName: 'kanvibe',
      command: 'zsh',
      left: 51,
      top: 0,
      width: 49,
      height: 30,
    ),
  ],
);

const _secondWindow = MirrorTab(
  id: '@11',
  name: 'second',
  panes: [
    MirrorPane(
      id: '%21',
      tabId: '@11',
      tabName: 'second',
      command: 'bash',
      left: 0,
      top: 0,
      width: 100,
      height: 30,
    ),
  ],
);

const _surfaces = TaskSurfaces(
  tabs: [_twoPaneWindow, _secondWindow],
  canResize: true,
);

const _createdTab = MirrorTab(
  id: '@12',
  name: 'new-shell',
  panes: [
    MirrorPane(
      id: '%22',
      tabId: '@12',
      tabName: 'new-shell',
      command: 'zsh',
      left: 0,
      top: 0,
      width: 80,
      height: 24,
    ),
  ],
);
const _createdSurfaces = TaskSurfaces(
  tabs: [_twoPaneWindow, _secondWindow, _createdTab],
  canResize: true,
);

const _task = BoardTask(
  id: 'task-1',
  title: '모바일 클라이언트',
  status: TaskStatus.progress,
  branchName: 'feat/kanvibe-mobile',
  baseBranch: 'dev',

  /// tmux window 이름과 겹치지 않는 이름을 쓴다. 겹치면 머리글의 프로젝트와 탭 이름을 가려낼 수 없다
  projectName: 'kanvibe-repo',
);

Future<FakeDesktopClient> pumpDetail(
  WidgetTester tester, {
  required Size size,
  TaskSurfaces? surfaces = _surfaces,
  Object? surfacesError,
  BoardTask task = _task,
  String? initialWindowId,
  String? initialPaneId,
  bool shouldOpenTaskWhenPaneMissing = false,
  Object? statusError,
  FakeDesktopClient? desktopClient,
}) async {
  await tester.binding.setSurfaceSize(size);
  final client =
      desktopClient ??
      FakeDesktopClient(
        surfaces: surfaces,
        surfacesError: surfacesError,
        statusError: statusError,
      );

  client.onJsonRequest ??= (method, segments, query, body) async {
    if (method == 'GET' && segments.join('/') == 'settings') {
      return {
        'settings': {'doneAlertDismissed': true},
      };
    }
    return {'success': true};
  };
  await tester.pumpWidget(
    wrapWithApp(
      TaskDetailScreen(
        task: task,
        initialWindowId: initialWindowId,
        initialPaneId: initialPaneId,
        shouldOpenTaskWhenPaneMissing: shouldOpenTaskWhenPaneMissing,
      ),
      client: client,
      size: size,
    ),
  );
  await tester.pumpAndSettle();
  return client;
}

/// pane이 실제로 키를 받는 자리. 입력이 어느 소켓으로 나가는지는 여기서만 확인할 수 있다
xterm.Terminal terminalIn(WidgetTester tester, String paneId) => tester
    .widget<xterm.TerminalView>(
      find.descendant(
        of: find.byWidgetPredicate(
          (widget) => widget is PaneTerminalView && widget.pane.id == paneId,
        ),
        matching: find.byType(xterm.TerminalView),
      ),
    )
    .terminal;

const _creationBoardJson = {
  'projects': [
    {'id': 'project-1', 'name': 'kanvibe-repo', 'defaultBranch': 'dev'},
  ],
  'tasks': {},
  'defaultSessionType': 'zellij',
};

const _creationSource = BoardTask(
  id: 'source-task',
  title: '원본 태스크',
  status: TaskStatus.progress,
  projectId: 'project-1',
  projectName: 'kanvibe-repo',
  branchName: 'feat/source',
  baseBranch: 'dev',
);

Future<FakeDesktopClient> _pumpCreationDetail(
  WidgetTester tester, {
  BoardTask task = _creationSource,
  Map<String, dynamic> board = _creationBoardJson,
  Future<BoardSnapshot> Function()? loadBoard,
  Object? createError,
  Size size = phoneSize,
}) async {
  await tester.binding.setSurfaceSize(size);
  final client = FakeDesktopClient(
    board: board,
    surfaces: _surfaces,
    createError: createError,
    createdTask: const {
      'id': 'created-task',
      'title': 'feat/child',
      'status': 'todo',
      'projectId': 'project-1',
      'branchName': 'feat/child',
    },
  );
  final app = ProviderScope(
    overrides: [
      desktopClientProvider.overrideWithValue(client),
      connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
      if (loadBoard != null) boardProvider.overrideWith((_) => loadBoard()),
    ],
    child: MaterialApp(
      theme: buildAppTheme(),
      home: Builder(
        builder: (context) => TextButton(
          onPressed: () => Navigator.of(context).push(
            MaterialPageRoute<void>(
              builder: (_) => TaskDetailScreen(task: task),
            ),
          ),
          child: const Text('보드 화면'),
        ),
      ),
    ),
  );
  await tester.pumpWidget(app);
  await tester.pumpAndSettle();
  await tester.tap(find.text('보드 화면'));
  await tester.pumpAndSettle();
  return client;
}

Future<void> _showTaskActions(WidgetTester tester) async {
  if (find.byTooltip('태스크 메뉴').evaluate().isNotEmpty &&
      find.byType(PopupMenuItem<VoidCallback>).evaluate().isEmpty) {
    await tester.tap(find.byTooltip('태스크 메뉴'));
    await tester.pumpAndSettle();
  }
}

Future<void> _openCreation(WidgetTester tester) async {
  await _showTaskActions(tester);
  await tester.tap(find.bySemanticsIdentifier('create-task-from-current'));
  await tester.pumpAndSettle();
}

Future<void> _submitCreation(WidgetTester tester) async {
  await tester.ensureVisible(find.widgetWithText(FilledButton, '만들기'));
  await tester.tap(find.widgetWithText(FilledButton, '만들기'));
  await tester.pumpAndSettle();
}

void main() {
  for (final size in [const Size(390, 844), const Size(320, 568)]) {
    testWidgets('정확한 pane 링크가 선택되고 터미널이 화면 아래 경계 안에 들어간다 $size', (
      tester,
    ) async {
      await pumpDetail(
        tester,
        size: size,
        initialWindowId: '@11',
        initialPaneId: '%21',
      );
      final surface = find.byType(PaneTerminalView);
      expect(surface, findsOneWidget);
      final rect = tester.getRect(surface);
      expect(
        rect.top,
        greaterThanOrEqualTo(
          tester
              .getRect(find.byKey(const ValueKey('task-dock-terminal')))
              .bottom,
        ),
      );
      expect(rect.bottom, lessThanOrEqualTo(size.height));
      expect(rect.height, greaterThan(0));
      final terminal = tester.widget<PaneTerminalView>(surface);
      expect(terminal.pane.id, '%21');
    });
  }

  testWidgets('알림의 pane ID만으로 그 pane을 고른다', (tester) async {
    await pumpDetail(
      tester,
      size: const Size(390, 844),
      initialPaneId: '%21',
      shouldOpenTaskWhenPaneMissing: true,
    );

    final terminal = tester.widget<PaneTerminalView>(
      find.byType(PaneTerminalView),
    );
    expect(terminal.pane.id, '%21');
    expect(find.text('알림을 보낸 pane을 찾지 못해 작업 터미널을 열었습니다.'), findsNothing);
  });

  testWidgets('알림의 pane이 사라졌으면 안내를 띄우고 태스크 터미널을 연다', (tester) async {
    await pumpDetail(
      tester,
      size: const Size(390, 844),
      initialPaneId: '%99',
      shouldOpenTaskWhenPaneMissing: true,
    );

    expect(find.text('해당 터미널 탭을 찾지 못했습니다.'), findsNothing);
    expect(find.text('알림을 보낸 pane을 찾지 못해 작업 터미널을 열었습니다.'), findsOneWidget);
    expect(find.byType(PaneTerminalView), findsOneWidget);
  });

  testWidgets('다른 window에 있는 pane 링크에는 입력을 연결하지 않는다', (tester) async {
    final client = await pumpDetail(
      tester,
      size: const Size(390, 844),
      initialWindowId: '@10',
      initialPaneId: '%21',
    );
    expect(find.byType(PaneTerminalView), findsNothing);
    expect(find.text('해당 터미널 탭을 찾지 못했습니다.'), findsOneWidget);
    final primaryModifier = switch (Theme.of(
      tester.element(find.byType(TaskDetailScreen)),
    ).platform) {
      TargetPlatform.iOS || TargetPlatform.macOS => LogicalKeyboardKey.metaLeft,
      _ => LogicalKeyboardKey.controlLeft,
    };
    Future<void> toggleChat() async {
      await tester.sendKeyDownEvent(primaryModifier);
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyJ);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await tester.sendKeyUpEvent(primaryModifier);
      await tester.pumpAndSettle();
    }

    await toggleChat();
    expect(
      client.paneChatModeCalls.where(
        (call) => call.name == 'set-pane-chat-mode',
      ),
      isEmpty,
    );
    await tester.tap(find.text('터미널 열기'));
    await tester.pumpAndSettle();
    expect(find.byType(PaneTerminalView), findsOneWidget);
    await toggleChat();
    expect(client.paneChatModesByTask[_task.id], {'%19': true});
  });

  testWidgets('잘못된 pane 링크에서 에이전트 세션의 창을 한 번에 연다', (tester) async {
    final client = _AgentPaneClient(surfaces: _surfaces, targetToken: 'launch')
      ..onJsonRequest = (method, segments, query, body) async {
        if (method == 'GET' && segments.join('/') == 'ai/session-graph') {
          return {
            'graph': {
              'projects': [
                {'id': 'project', 'name': 'Project'},
              ],
              'tasks': [
                {
                  'id': 'task-1',
                  'title': 'Task',
                  'status': 'progress',
                  'projectId': 'project',
                },
              ],
              'bindings': [
                {
                  'taskId': 'task-1',
                  'pane': {
                    'paneId': '%21',
                    'windowId': '@11',
                    'provider': 'claude',
                  },
                },
              ],
            },
          };
        }
        return {
          'success': true,
          'settings': {'doneAlertDismissed': true},
        };
      };
    await pumpDetail(
      tester,
      size: const Size(390, 844),
      initialWindowId: '@10',
      initialPaneId: '%21',
      desktopClient: client,
    );
    expect(find.text('해당 터미널 탭을 찾지 못했습니다.'), findsOneWidget);
    expect(client.openedPanes, isEmpty);

    final sessionsTab = find.byKey(const ValueKey('task-dock-sessions'));
    await tester.ensureVisible(sessionsTab);
    await tester.tap(sessionsTab);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('터미널 열기'));
    await tester.pumpAndSettle();

    expect(find.text('해당 터미널 탭을 찾지 못했습니다.'), findsNothing);
    expect(client.openedPanes.keys, ['%21']);
  });

  group('알림 읽음', () {
    testWidgets('상세 화면에 들어오면 데스크톱에 이 태스크의 알림 읽음을 요청한다', (tester) async {
      final client = InboxDesktopClient(surfaces: _surfaces);
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      expect(client.readTaskCalls.map((call) => call.taskId), [_task.id]);
    });

    testWidgets('다른 화면이 덮인 동안에는 요청하지 않고 다시 보일 때 요청한다', (tester) async {
      final client = InboxDesktopClient(surfaces: _surfaces);
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      final navigator = tester.state<NavigatorState>(find.byType(Navigator));

      unawaited(
        navigator.push(
          MaterialPageRoute<void>(builder: (_) => const Text('덮는 화면')),
        ),
      );
      await tester.pumpAndSettle();
      expect(client.readTaskCalls, hasLength(1));

      navigator.pop();
      await tester.pumpAndSettle();
      expect(client.readTaskCalls.map((call) => call.taskId), [
        _task.id,
        _task.id,
      ]);
    });

    testWidgets('앱이 전경을 벗어난 동안에는 요청하지 않고 돌아오면 요청한다', (tester) async {
      final client = InboxDesktopClient(surfaces: _surfaces);
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
      await tester.pump();
      expect(client.readTaskCalls, hasLength(1));

      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pumpAndSettle();
      expect(client.readTaskCalls, hasLength(2));
    });
  });

  for (final width in [390.0, 768.0, 1024.0]) {
    testWidgets('$width 폭에서 선택한 pane만 열고 탭으로 전환한다', (tester) async {
      final client = await pumpDetail(tester, size: Size(width, 844));
      expect(find.byType(PaneTerminalView), findsOneWidget);
      expect(client.openedPanes.keys, ['%19']);
      client.openedPanes['%19']!.add('ready');
      await tester.pump();
      terminalIn(tester, '%19').textInput('left input');
      expect(client.writtenInput['%19'], contains('left input'));
      expect(client.writtenInput['%20'], isNull);

      await tapInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-tab-%20'),
      );
      await tester.pumpAndSettle();
      expect(find.byType(PaneTerminalView), findsOneWidget);
      expect(
        tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id,
        '%20',
      );
      expect(client.closedPanes, contains('%19'));
      client.openedPanes['%20']!.add('ready');
      await tester.pump();
      terminalIn(tester, '%20').textInput('right input');
      expect(client.writtenInput['%20'], contains('right input'));
      expect(client.writtenInput['%19'], isNot(contains('right input')));
      await tester.pumpWidget(const SizedBox());
      await tester.pump();
      expect(client.closedPanes, contains('%20'));
      expect(tester.takeException(), isNull);
    });
  }

  testWidgets('작은 화면에서 pane별 명령을 편집하고 선택한 pane에만 보낸다', (tester) async {
    final client = await pumpDetail(
      tester,
      size: const Size(320, 568),
      initialWindowId: '@10',
      initialPaneId: '%20',
    );
    expect(client.openedPanes.keys, ['%20']);
    final draftControl = find.bySemanticsIdentifier('terminal-command-draft');
    final field = find.descendant(
      of: draftControl,
      matching: find.byType(TextField),
    );
    final send = find.byTooltip('명령 전송');
    await tester.tap(send);
    expect(client.writtenInput['%20'], isNull);
    await tester.tap(field);
    await tester.pump();
    expect(tester.testTextInput.isVisible, isTrue);
    tester.testTextInput.updateEditingValue(
      const TextEditingValue(
        text: 'echo 한',
        selection: TextSelection.collapsed(offset: 6),
        composing: TextRange(start: 5, end: 6),
      ),
    );
    await tester.pump();
    await tester.tap(send);
    expect(client.writtenInput['%20'], isNull);
    await tester.enterText(field, 'echo 한글');
    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-tab-%19'),
    );
    await tester.pumpAndSettle();
    expect(tester.widget<TextField>(field).controller!.text, isEmpty);
    await tester.enterText(field, 'pwd');
    await tester.testTextInput.receiveAction(TextInputAction.send);
    await tester.pump();
    expect(client.writtenInput['%19'], ['pwd', '\r']);
    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-tab-%20'),
    );
    await tester.pumpAndSettle();
    expect(tester.widget<TextField>(field).controller!.text, 'echo 한글');
    await tester.tap(send);
    await tester.pump();
    expect(client.writtenInput['%20'], ['echo 한글', '\r']);
    expect(client.writtenInput['%19'], ['pwd', '\r']);
    expect(tester.widget<TextField>(field).controller!.text, isEmpty);
    final input = tester.getRect(find.byKey(const ValueKey('terminal-input')));
    final nav = tester.getRect(find.byKey(const ValueKey('nav-kanban')));
    expect(input.bottom, lessThanOrEqualTo(nav.top));
    await tester.tap(find.byTooltip('단축키 바 펼치기'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('단축키 바 접기'), findsOneWidget);
  });

  group('태스크 상단 반응형 액션', () {
    const taskWithPr = BoardTask(
      id: 'task-1',
      title: '모바일 클라이언트',
      status: TaskStatus.progress,
      projectName: 'very-long-project-name-긴-프로젝트-이름',
      branchName: 'feat/source',
      prUrl: 'https://github.com/example/repo/pull/1',
    );
    for (final width in [320.0, 390.0, 767.0, 768.0, 1024.0]) {
      testWidgets('$width 폭에서 태스크 액션은 메뉴 하나로 표시한다', (tester) async {
        await pumpDetail(tester, size: Size(width, 844), task: taskWithPr);
        final appBar = find.byType(AppBar);
        expect(
          find.descendant(of: appBar, matching: find.byTooltip('태스크 메뉴')),
          findsOneWidget,
        );
        expect(
          find.descendant(of: appBar, matching: find.byTooltip('전체 태스크 검색')),
          findsOneWidget,
        );
        expect(tester.takeException(), isNull);
        expect(
          find.bySemanticsIdentifier('create-task-from-current'),
          findsNothing,
        );
        await tester.tap(find.byTooltip('태스크 메뉴'));
        await tester.pumpAndSettle();
        for (final label in ['새 태스크', '정보', '상태 옮기기', '세션 종류 바꾸기', 'PR 열기']) {
          expect(
            find.descendant(
              of: find.byType(PopupMenuItem<VoidCallback>),
              matching: find.text(label),
            ),
            findsOneWidget,
          );
        }
      });
    }
    testWidgets('좁은 화면의 채팅 메뉴는 현재 태스크의 History로 이동한다', (tester) async {
      await pumpDetail(tester, size: phoneSize);
      await tester.tap(find.byKey(const ValueKey('task-dock-history')));
      await tester.pumpAndSettle();
      expect(find.byType(ChatHistoryScreen), findsOneWidget);
      expect(
        tester.widget<ChatHistoryScreen>(find.byType(ChatHistoryScreen)).taskId,
        _task.id,
      );
    });
    testWidgets('세션을 읽지 못했을 때 메뉴의 세션 종류 변경은 비활성화된다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        surfacesError: const DesktopRequestException(503),
      );
      await _showTaskActions(tester);
      final action = find.ancestor(
        of: find.bySemanticsIdentifier('change-session-type'),
        matching: find.byType(PopupMenuItem<VoidCallback>),
      );
      expect(
        tester.widget<PopupMenuItem<VoidCallback>>(action).enabled,
        isFalse,
      );
    });
    testWidgets('좁은 화면에서 글자를 두 배로 키워도 메뉴 항목이 넘치지 않는다', (tester) async {
      await tester.binding.setSurfaceSize(const Size(320, 844));
      await tester.pumpWidget(
        wrapWithApp(
          MediaQuery(
            data: const MediaQueryData(
              size: Size(320, 844),
              textScaler: TextScaler.linear(2),
            ),
            child: const TaskDetailScreen(task: taskWithPr),
          ),
          client: FakeDesktopClient(surfaces: _surfaces),
          size: const Size(320, 844),
        ),
      );
      await tester.pumpAndSettle();
      await _showTaskActions(tester);
      expect(find.text('세션 종류 바꾸기'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
    testWidgets('폴더블을 펼치거나 접어도 메뉴를 유지한다', (tester) async {
      await _pumpCreationDetail(tester, size: const Size(390, 844));
      expect(find.byTooltip('태스크 메뉴'), findsOneWidget);
      await tester.binding.setSurfaceSize(const Size(1024, 844));
      await tester.pumpAndSettle();
      expect(find.byTooltip('태스크 메뉴'), findsOneWidget);
      expect(find.byTooltip('정보'), findsNothing);
      await tester.binding.setSurfaceSize(const Size(390, 844));
      await tester.pumpAndSettle();
      expect(find.byTooltip('태스크 메뉴'), findsOneWidget);
      expect(find.byTooltip('정보'), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });

  group('pane 채팅 모드 저장', () {
    Iterable<DesktopCommand> savedModeCommands(FakeDesktopClient client) =>
        client.paneChatModeCalls.where(
          (command) => command.name == 'set-pane-chat-mode',
        );

    testWidgets('데스크탑에 채팅으로 저장된 pane은 화면에 들어가면 채팅 UI로 보인다', (tester) async {
      final client = _AgentPaneClient(surfaces: _surfaces)
        ..paneChatModesByTask['task-1'] = {'%19': true};

      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      expect(find.byType(PaneChatView), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('채팅 전환 버튼을 누르면 선택한 pane의 채팅 모드를 한 번 저장한다', (tester) async {
      final client = _AgentPaneClient(surfaces: _surfaces);
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      expect(find.byType(PaneChatView), findsNothing);

      await tester.tap(find.bySemanticsIdentifier('pane-chat-toggle'));
      await tester.pumpAndSettle();

      expect(find.byType(PaneChatView), findsOneWidget);
      final saved = savedModeCommands(client).toList();
      expect(saved, hasLength(1));
      expect(saved.single.fields, {
        'taskId': 'task-1',
        'paneId': '%19',
        'isEnabled': true,
      });
    });

    testWidgets('pane 채팅 모드 명령을 모르는 구버전 데스크탑은 오류 없이 터미널로 열고 전환은 화면 안에서만 동작한다', (
      tester,
    ) async {
      final client = _AgentPaneClient(surfaces: _surfaces)
        ..supportsPaneChatModes = false;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      expect(find.byType(PaneChatView), findsNothing);
      expect(find.text(desktopUpdateRequiredMessage), findsNothing);

      await tester.tap(find.bySemanticsIdentifier('pane-chat-toggle'));
      await tester.pumpAndSettle();

      expect(find.byType(PaneChatView), findsOneWidget);
      expect(find.text(desktopUpdateRequiredMessage), findsNothing);
      expect(client.paneChatModesByTask, isEmpty);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('탭 추가는 새 pane을 선택하고 새 셸로 입력을 보낸다', (tester) async {
    final client = FakeDesktopClient(
      surfaces: _surfaces,
      onCreateTerminalTab: () async =>
          (surfaces: _createdSurfaces, paneId: '%22'),
    );
    await pumpDetail(tester, size: phoneSize, desktopClient: client);
    final add = find.bySemanticsIdentifier('create-terminal-tab');
    expect(tester.getSize(add), const Size(48, 48));
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(client.createdTabCalls, [
      (taskId: 'task-1', connectionId: '127.0.0.1:9736'),
    ]);
    expect(
      tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id,
      '%22',
    );
    terminalIn(tester, '%22').textInput('pwd');
    expect(client.writtenInput['%22'], ['pwd']);
    expect(client.writtenInput['%19'], isNull);
    expect(client.closedPanes, contains('%19'));
    expect(find.bySemanticsIdentifier('create-terminal-tab'), findsOneWidget);
  });

  testWidgets('추가 중 반복 탭은 한 요청이며 실패 후 기존 pane에서 다시 추가할 수 있다', (tester) async {
    final pending = Completer<({TaskSurfaces surfaces, String paneId})>();
    var attempts = 0;
    final client = FakeDesktopClient(
      surfaces: _surfaces,
      onCreateTerminalTab: () {
        attempts += 1;
        return attempts == 1
            ? pending.future
            : Future.value((surfaces: _createdSurfaces, paneId: '%22'));
      },
    );
    await pumpDetail(tester, size: phoneSize, desktopClient: client);
    final terminal = terminalIn(tester, '%19');
    final add = find.bySemanticsIdentifier('create-terminal-tab');
    await tester.tap(add);
    await tester.pump();
    await tester.tap(add);
    await tester.pump();
    expect(client.createdTabCalls, hasLength(1));
    expect(terminalIn(tester, '%19'), same(terminal));
    pending.completeError(const DesktopRequestException(500));
    await tester.pumpAndSettle();
    expect(find.textContaining('터미널 탭을 추가하지 못했습니다'), findsOneWidget);
    expect(terminalIn(tester, '%19'), same(terminal));
    await tester.tap(add);
    await tester.pumpAndSettle();
    expect(client.createdTabCalls, hasLength(2));
    expect(
      tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id,
      '%22',
    );
  });

  testWidgets('탭 추가 중 화면을 떠나면 완료 응답이 화면을 다시 열지 않는다', (tester) async {
    final pending = Completer<({TaskSurfaces surfaces, String paneId})>();
    final client = FakeDesktopClient(
      surfaces: _surfaces,
      onCreateTerminalTab: () => pending.future,
    );
    await pumpDetail(tester, size: phoneSize, desktopClient: client);
    await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
    await tester.pump();
    await tester.pumpWidget(const SizedBox.shrink());
    pending.complete((surfaces: _createdSurfaces, paneId: '%22'));
    await tester.pumpAndSettle();
    expect(find.byType(TaskDetailScreen), findsNothing);
    expect(tester.takeException(), isNull);
  });

  for (final session in ['tmux', 'terminal', 'zellij', null]) {
    testWidgets(
      '${session ?? 'sessionType 누락'} 상세는 서버의 device query 응답 소유권을 전달한다',
      (tester) async {
        final surfaces = TaskSurfaces.fromJson({
          'sessionType': ?session,
          'tabs': [
            {
              'id': '@10',
              'panes': [
                {'id': '%19', 'width': 80, 'height': 24},
              ],
            },
          ],
        });
        final client = await pumpDetail(
          tester,
          size: phoneSize,
          surfaces: surfaces,
        );
        client.openedPanes['%19']!.add('\x1b[6n');
        await tester.pumpAndSettle();
        final responses = client.writtenInput['%19'] ?? [];
        expect(responses, session == 'terminal' ? ['\x1b[0;0R'] : isEmpty);
        terminalIn(tester, '%19').textInput('user');
        expect(client.writtenInput['%19']!.last, 'user');
      },
    );
  }

  testWidgets('현재 태스크에서 새 태스크를 열면 source 프로젝트와 브랜치가 선택된다', (tester) async {
    final client = FakeDesktopClient(
      board: const {
        'projects': [
          {'id': 'project-1', 'name': 'kanvibe-repo', 'defaultBranch': 'dev'},
        ],
        'tasks': {},
        'defaultSessionType': 'zellij',
      },
    );
    final source = BoardTask.fromJson(
      {
        'id': 'source-task',
        'title': '원본 태스크',
        'status': 'progress',
        'projectId': 'project-1',
        'branchName': 'feat/source',
        'baseBranch': 'dev',
        'description': '원본 설명',
        'priority': 'high',
        'sessionType': 'tmux',
      },
      const {'project-1': 'kanvibe-repo'},
    )!;
    await tester.binding.setSurfaceSize(phoneSize);
    await tester.pumpWidget(
      wrapWithApp(
        TaskDetailScreen(task: source),
        client: client,
        size: phoneSize,
      ),
    );
    await tester.pumpAndSettle();

    await _showTaskActions(tester);
    final createAction = find.bySemanticsIdentifier('create-task-from-current');
    expect(createAction, findsOneWidget);
    await tester.tap(createAction);
    await tester.pumpAndSettle();

    expect(find.byType(CreateTaskScreen), findsOneWidget);
    expect(find.text('kanvibe-repo'), findsOneWidget);
    expect(find.text('feat/source'), findsOneWidget);
    for (final field in tester.widgetList<TextFormField>(
      find.byType(TextFormField),
    )) {
      expect(field.controller!.text, isEmpty);
    }
    expect(find.text('고르지 않음'), findsOneWidget);

    await tester.enterText(
      find.byKey(const ValueKey('create-task-branch')),
      'feat/child',
    );
    await _submitCreation(tester);

    expect(client.createCalls.single, {
      'projectId': 'project-1',
      'branchName': 'feat/child',
      'baseBranch': 'feat/source',
      'description': '',
      'priority': null,
      'status': 'todo',
    });
  });

  group('현재 태스크에서 생성', () {
    for (final (branchName, baseBranch, expectedBase) in [
      (null, 'release/source', 'release/source'),
      (null, null, 'dev'),
    ]) {
      testWidgets(
        'source 브랜치 $branchName, base $baseBranch이면 $expectedBase에서 시작한다',
        (tester) async {
          await _pumpCreationDetail(
            tester,
            task: BoardTask(
              id: 'source-task',
              title: '원본 태스크',
              status: TaskStatus.progress,
              projectId: 'project-1',
              projectName: 'kanvibe-repo',
              branchName: branchName,
              baseBranch: baseBranch,
            ),
          );

          await _openCreation(tester);

          expect(find.byType(CreateTaskScreen), findsOneWidget);
          expect(find.text(expectedBase), findsOneWidget);
        },
      );
    }

    for (final projectId in [null, 'deleted-project']) {
      testWidgets('source 프로젝트 $projectId이면 현재 상세에서 원본 프로젝트 확인을 안내한다', (
        tester,
      ) async {
        final client = await _pumpCreationDetail(
          tester,
          task: BoardTask(
            id: 'source-task',
            title: '원본 태스크',
            status: TaskStatus.progress,
            projectId: projectId,
            branchName: 'feat/source',
          ),
        );

        await _openCreation(tester);

        expect(find.byType(CreateTaskScreen), findsNothing);
        expect(find.byTooltip('feat/source'), findsOneWidget);
        expect(find.textContaining('원본 프로젝트를 찾을 수 없습니다'), findsOneWidget);
        expect(client.createCalls, isEmpty);
      });
    }

    testWidgets('worktree 자체로 등록한 프로젝트에서는 다른 프로젝트를 추측하지 않는다', (tester) async {
      final client = await _pumpCreationDetail(
        tester,
        board: const {
          'projects': [
            {'id': 'project-1', 'name': 'kanvibe-repo', 'isWorktree': true},
          ],
          'tasks': {},
        },
      );

      await _openCreation(tester);

      expect(find.byType(CreateTaskScreen), findsNothing);
      expect(find.textContaining('원본 프로젝트를 찾을 수 없습니다'), findsOneWidget);
      expect(client.createCalls, isEmpty);
    });

    testWidgets('최신 보드를 못 받으면 상세를 유지하고 다시 누르면 재시도한다', (tester) async {
      var loads = 0;
      await _pumpCreationDetail(
        tester,
        loadBoard: () async {
          if (loads++ == 0) {
            throw const DesktopRequestException(500);
          }
          return BoardSnapshot.fromJson(_creationBoardJson);
        },
      );

      await _openCreation(tester);

      expect(find.byTooltip('feat/source'), findsOneWidget);
      expect(find.byType(CreateTaskScreen), findsNothing);
      expect(find.textContaining('프로젝트를 불러오지 못했습니다'), findsOneWidget);

      await _openCreation(tester);

      expect(loads, 2);
      expect(find.byType(CreateTaskScreen), findsOneWidget);
    });

    testWidgets('캐시된 보드 뒤에 프로젝트가 지워지면 새로 조회한 결과로 막는다', (tester) async {
      var loads = 0;
      await _pumpCreationDetail(
        tester,
        loadBoard: () async {
          loads += 1;
          return BoardSnapshot.fromJson(
            loads == 1 ? _creationBoardJson : const {'tasks': {}},
          );
        },
      );
      final container = ProviderScope.containerOf(
        tester.element(find.byType(TaskDetailScreen)),
      );
      await container.read(boardProvider.future);

      await _openCreation(tester);

      expect(loads, 2);
      expect(find.byType(CreateTaskScreen), findsNothing);
      expect(find.textContaining('원본 프로젝트를 찾을 수 없습니다'), findsOneWidget);
    });

    testWidgets('최신 보드를 기다리는 동안 반복해서 눌러도 한 번만 연다', (tester) async {
      final pendingBoard = Completer<BoardSnapshot>();
      var loads = 0;
      await _pumpCreationDetail(
        tester,
        loadBoard: () {
          loads += 1;
          return pendingBoard.future;
        },
      );
      await _showTaskActions(tester);
      await tester.tap(find.bySemanticsIdentifier('create-task-from-current'));
      await tester.pumpAndSettle();
      await _showTaskActions(tester);
      expect(find.text('불러오는 중…'), findsOneWidget);
      final pendingAction = find.ancestor(
        of: find.bySemanticsIdentifier('create-task-from-current'),
        matching: find.byType(PopupMenuItem<VoidCallback>),
      );
      expect(
        tester.widget<PopupMenuItem<VoidCallback>>(pendingAction).enabled,
        isFalse,
      );
      await tester.tap(find.bySemanticsIdentifier('create-task-from-current'));
      await tester.pump();
      expect(loads, 1);
      await tester.tapAt(const Offset(8, 400));
      await tester.pumpAndSettle();

      pendingBoard.complete(BoardSnapshot.fromJson(_creationBoardJson));
      await tester.pumpAndSettle();

      expect(
        find.byType(CreateTaskScreen, skipOffstage: false),
        findsOneWidget,
      );
    });

    testWidgets('보드 조회 중 상세를 떠나면 조회가 끝나도 생성 화면을 열지 않는다', (tester) async {
      final pendingBoard = Completer<BoardSnapshot>();
      await _pumpCreationDetail(tester, loadBoard: () => pendingBoard.future);
      await _showTaskActions(tester);
      await tester.tap(find.bySemanticsIdentifier('create-task-from-current'));
      await tester.pump();

      await tester.pageBack();
      await tester.pumpAndSettle();
      pendingBoard.complete(BoardSnapshot.fromJson(_creationBoardJson));
      await tester.pumpAndSettle();

      expect(find.text('보드 화면'), findsOneWidget);
      expect(find.byType(CreateTaskScreen), findsNothing);
      expect(tester.takeException(), isNull);
    });

    testWidgets('취소하면 원래 상세와 터미널 구독을 유지한다', (tester) async {
      final client = await _pumpCreationDetail(tester);
      await _openCreation(tester);

      await tester.pageBack();
      await tester.pumpAndSettle();

      expect(find.byTooltip('feat/source'), findsOneWidget);
      expect(client.closedPanes, isEmpty);
      expect(client.createCalls, isEmpty);
    });

    testWidgets('생성 오류는 새 입력을 보존하고 취소하면 원래 상세로 돌아간다', (tester) async {
      await _pumpCreationDetail(
        tester,
        createError: const DesktopRequestException(
          400,
          message: '브랜치 이름이 중복됩니다.',
        ),
      );
      await _openCreation(tester);
      await tester.enterText(
        find.byKey(const ValueKey('create-task-branch')),
        'feat/child',
      );

      await _submitCreation(tester);

      expect(find.text('브랜치 이름이 중복됩니다.'), findsOneWidget);
      expect(
        tester
            .widget<TextFormField>(
              find.byKey(const ValueKey('create-task-branch')),
            )
            .controller!
            .text,
        'feat/child',
      );
      await tester.pageBack();
      await tester.pumpAndSettle();
      expect(find.byTooltip('feat/source'), findsOneWidget);
    });

    testWidgets('성공하면 새 상세로 교체하고 옛 구독을 닫아 한 번 뒤로 가면 보드다', (tester) async {
      final client = await _pumpCreationDetail(tester);
      await _openCreation(tester);
      await tester.enterText(
        find.byKey(const ValueKey('create-task-branch')),
        'feat/child',
      );

      await _submitCreation(tester);

      expect(find.text('feat/child'), findsOneWidget);
      expect(
        find.byType(TaskDetailScreen, skipOffstage: false),
        findsOneWidget,
      );
      expect(client.closedPanes, contains('%19'));
      await tester.pageBack();
      await tester.pumpAndSettle();
      expect(find.text('보드 화면'), findsOneWidget);
      expect(find.byType(TaskDetailScreen, skipOffstage: false), findsNothing);
    });

    for (final size in [
      const Size(320, 844),
      phoneSize,
      const Size(844, 390),
    ]) {
      testWidgets(
        '${size.width}×${size.height}에서 긴 프로젝트명과 PR이 있어도 생성 버튼이 48dp다',
        (tester) async {
          await _pumpCreationDetail(
            tester,
            size: size,
            task: const BoardTask(
              id: 'source-task',
              title: '원본 태스크',
              status: TaskStatus.progress,
              projectId: 'project-1',
              projectName: 'very-long-project-name-긴-프로젝트-이름-끝까지',
              branchName: 'feat/source',
              prUrl: 'https://github.com/example/kanvibe/pull/1',
            ),
          );

          await _showTaskActions(tester);
          final action = find.bySemanticsIdentifier('create-task-from-current');
          final menuEntry = find.ancestor(
            of: action,
            matching: find.byType(PopupMenuItem<VoidCallback>),
          );
          final bounds = tester.getRect(
            menuEntry.evaluate().isEmpty ? action : menuEntry,
          );
          expect(bounds.height, greaterThanOrEqualTo(48));
          expect(bounds.left, greaterThanOrEqualTo(0));
          expect(bounds.right, lessThanOrEqualTo(size.width));
          expect(find.byType(TerminalChromeHeader), findsOneWidget);
          await _showTaskActions(tester);
          expect(find.byTooltip('PR 열기'), findsOneWidget);
          expect(tester.takeException(), isNull);

          await _openCreation(tester);

          expect(find.byType(CreateTaskScreen), findsOneWidget);
        },
      );
    }
  });

  testWidgets('창을 바꾸면 해당 창의 pane만 표시하고 기존 선택을 분리한다', (tester) async {
    await pumpDetail(tester, size: phoneSize);

    expect(find.bySemanticsIdentifier('terminal-window-@11'), findsOneWidget);
    // pane 칩은 실행 명령이 아니라 Pane N으로 보이므로 pane id로 찾는다
    Finder paneChip(String paneId) =>
        find.bySemanticsIdentifier('terminal-tab-$paneId');
    expect(paneChip('%19'), findsOneWidget);
    expect(paneChip('%20'), findsOneWidget);
    expect(paneChip('%21'), findsNothing);
    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-window-@11'),
    );
    await tester.pumpAndSettle();
    expect(paneChip('%21'), findsOneWidget);
    expect(paneChip('%19'), findsNothing);
  });

  testWidgets('창을 왕복하면 마지막 pane의 선택과 스트림과 초안을 복원한다', (tester) async {
    final client = await pumpDetail(tester, size: phoneSize);
    final field = find.descendant(
      of: find.bySemanticsIdentifier('terminal-command-draft'),
      matching: find.byType(TextField),
    );

    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-tab-%20'),
    );
    await tester.pumpAndSettle();
    await tester.enterText(field, 'echo second pane');
    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-window-@11'),
    );
    await tester.pumpAndSettle();
    expect(
      tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id,
      '%21',
    );
    expect(client.closedPanes, contains('%20'));
    expect(tester.widget<TextField>(field).controller!.text, isEmpty);

    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-window-@10'),
    );
    await tester.pumpAndSettle();
    final selected = find.bySemanticsIdentifier('terminal-tab-%20');
    expect(tester.widget<Semantics>(selected).properties.selected, isTrue);
    expect(
      tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id,
      '%20',
    );
    expect(client.openedPanes.keys, contains('%20'));
    expect(
      tester.widget<TextField>(field).controller!.text,
      'echo second pane',
    );
    await tester.tap(find.byTooltip('명령 전송'));
    await tester.pump();
    expect(client.writtenInput['%20'], ['echo second pane', '\r']);
  });

  testWidgets('기억한 pane이 사라지면 선택한 창의 남은 pane을 연다', (tester) async {
    final client = await pumpDetail(tester, size: phoneSize);
    final firstWindow = find.bySemanticsIdentifier('terminal-window-@10');
    final secondWindow = find.bySemanticsIdentifier('terminal-window-@11');
    final terminal = find.byType(PaneTerminalView);

    await tapInTerminalStrip(
      tester,
      find.bySemanticsIdentifier('terminal-tab-%20'),
    );
    await tester.pumpAndSettle();
    await tapInTerminalStrip(tester, secondWindow);
    await tester.pumpAndSettle();

    client.onFetchSurfaces = () async => TaskSurfaces(
      sessionType: _surfaces.sessionType,
      tabs: [
        MirrorTab(
          id: _twoPaneWindow.id,
          name: _twoPaneWindow.name,
          panes: [_twoPaneWindow.panes.first],
        ),
        _secondWindow,
      ],
    );
    final container = ProviderScope.containerOf(tester.element(terminal));
    container.invalidate(surfacesProvider(_task.id));
    await tester.pumpAndSettle();
    expect(tester.widget<PaneTerminalView>(terminal).pane.id, '%21');

    await tapInTerminalStrip(tester, firstWindow);
    await tester.pumpAndSettle();
    expect(tester.widget<PaneTerminalView>(terminal).pane.id, '%19');
  });

  testWidgets('폰에서는 고른 pane 하나만 화면에 보인다', (tester) async {
    await pumpDetail(tester, size: phoneSize);

    expect(find.byType(PaneTerminalView), findsOneWidget);
  });

  testWidgets('폰에서 다른 탭을 고르면 그 pane으로 바뀐다', (tester) async {
    final client = await pumpDetail(tester, size: phoneSize);
    expect(client.openedPanes.keys, ['%19']);

    /// pane이 많으면 탭 바가 옆으로 넘치므로 사용자처럼 밀어서 꺼낸 뒤 누른다
    await tester.ensureVisible(
      find.bySemanticsIdentifier('terminal-window-@11'),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.bySemanticsIdentifier('terminal-window-@11'));
    await tester.pumpAndSettle();

    expect(client.openedPanes.keys, contains('%21'));
    expect(client.closedPanes, contains('%19'), reason: '떠난 pane의 구독은 닫혀야 한다');
  });

  testWidgets(
    'selected tab geometry retries after a concurrent mutation fails',
    (tester) async {
      final minimal = TaskSurfaces.fromJson({
        'sessionType': 'herdr',
        'geometryTabId': '@10',
        'tabs': [
          {
            'id': '@10',
            'name': 'first',
            'panes': [
              {
                'id': '%19',
                'tabId': '@10',
                'tabName': 'first',
                'width': 80,
                'height': 24,
              },
            ],
          },
          {
            'id': '@11',
            'name': 'selected',
            'panes': [
              {
                'id': '%21',
                'tabId': '@11',
                'tabName': 'selected',
                'width': 0,
                'height': 0,
              },
            ],
          },
        ],
      });
      final geometry = TaskSurfaces.fromJson({
        'sessionType': 'herdr',
        'geometryTabId': '@11',
        'tabs': [
          {
            'id': '@11',
            'name': 'selected',
            'panes': [
              {
                'id': '%21',
                'tabId': '@11',
                'tabName': 'selected',
                'width': 80,
                'height': 24,
              },
            ],
          },
        ],
      });
      final pending = Completer<({TaskSurfaces surfaces, String paneId})>();
      var calls = 0;
      final client = FakeDesktopClient(
        onCreateTerminalTab: () => pending.future,
      )..onFetchSurfaces = () async => ++calls == 1 ? minimal : geometry;
      await pumpDetail(tester, size: tabletSize, desktopClient: client);
      final container = ProviderScope.containerOf(
        tester.element(find.byType(PaneTerminalView)),
      );
      final creating = container
          .read(surfacesProvider(_task.id).notifier)
          .createTab();
      final failed = expectLater(
        creating,
        throwsA(
          isA<StateError>().having(
            (error) => error.message,
            'message',
            'creation failed',
          ),
        ),
      );
      await tester.pump();
      await tester.tap(find.text('selected').first);
      await tester.pump();
      expect(find.byType(PaneTerminalView), findsNothing);
      pending.completeError(StateError('creation failed'));
      await failed;
      await tester.pump();
      await tester.pump();
      await tester.pump();
      expect(client.surfaceRequests.last, (minimal: true, tabId: '@11'));
      final view = tester.widget<PaneTerminalView>(
        find.byType(PaneTerminalView),
      );
      expect(view.pane.id, '%21');
      expect(view.pane.width, 80);
      expect(view.pane.height, 24);
    },
  );

  testWidgets(
    'first terminal output starts optional enrichment once and failure keeps the terminal',
    (tester) async {
      final pending = Completer<TaskSurfaces>();
      var calls = 0;
      final client = FakeDesktopClient()
        ..onFetchSurfaces = () async =>
            ++calls == 1 ? _surfaces : pending.future;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      expect(calls, 1);
      client.openedPanes['%19']!.add('first terminal frame');
      await tester.pump();
      await tester.pump();
      expect(calls, 2);
      client.openedPanes['%19']!.add('second frame');
      await tester.pump();
      expect(calls, 2);
      pending.completeError(Exception('optional metadata unavailable'));
      await tester.pumpAndSettle();
      expect(find.byType(PaneTerminalView), findsOneWidget);
      expect(
        terminalIn(tester, '%19').buffer.lines[0].getText(),
        contains('first terminal frame'),
      );
    },
  );

  testWidgets('refreshed minimal surfaces enrich on the next live frame', (
    tester,
  ) async {
    var calls = 0;
    final client = FakeDesktopClient()
      ..onFetchSurfaces = () async {
        calls += 1;
        return _surfaces;
      };
    await pumpDetail(tester, size: phoneSize, desktopClient: client);
    client.openedPanes['%19']!.add('first frame');
    await tester.pumpAndSettle();
    expect(calls, 2);
    final container = ProviderScope.containerOf(
      tester.element(find.byType(PaneTerminalView)),
    );
    container.invalidate(surfacesProvider(_task.id));
    await tester.pumpAndSettle();
    expect(calls, 3);
    client.openedPanes['%19']!.add('after board refresh');
    await tester.pumpAndSettle();
    expect(calls, 4);
    expect(find.byType(PaneTerminalView), findsOneWidget);
  });

  for (final initialWindow in [null, '@11']) {
    testWidgets(
      'Fold ${initialWindow == null ? 'selected' : 'initial'} nonfirst window waits for every selected-tab pane rectangle',
      (tester) async {
        final minimal = TaskSurfaces.fromJson({
          'sessionType': 'herdr',
          'geometryTabId': '@10',
          'canResize': true,
          'tabs': [
            {
              'id': '@10',
              'name': 'first',
              'panes': [
                {
                  'id': '%19',
                  'tabId': '@10',
                  'tabName': 'first',
                  'left': 0,
                  'top': 0,
                  'width': 100,
                  'height': 30,
                },
              ],
            },
            {
              'id': '@11',
              'name': 'selected',
              'panes': [
                {
                  'id': '%21',
                  'tabId': '@11',
                  'tabName': 'selected',
                  'left': 0,
                  'top': 0,
                  'width': 0,
                  'height': 0,
                },
                {
                  'id': '%22',
                  'tabId': '@11',
                  'tabName': 'selected',
                  'left': 0,
                  'top': 0,
                  'width': 0,
                  'height': 0,
                },
              ],
            },
          ],
        });
        final requiredGeometry = Completer<TaskSurfaces>();
        var calls = 0;
        final client = FakeDesktopClient()
          ..onFetchSurfaces = () async =>
              ++calls == 1 ? minimal : requiredGeometry.future;
        await tester.binding.setSurfaceSize(tabletSize);
        await tester.pumpWidget(
          wrapWithApp(
            TaskDetailScreen(task: _task, initialWindowId: initialWindow),
            client: client,
            size: tabletSize,
          ),
        );
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 100));
        if (initialWindow == null) {
          expect(find.byType(PaneTerminalView), findsOneWidget);
          await tester.tap(find.text('selected').first);
          await tester.pump();
          await tester.pump();
        }
        expect(client.surfaceRequests.last, (minimal: true, tabId: '@11'));
        expect(find.byType(PaneTerminalView), findsNothing);
        expect(client.openedPanes.keys, isNot(contains('%21')));
        expect(client.openedPanes.keys, isNot(contains('%22')));
        requiredGeometry.complete(
          TaskSurfaces.fromJson({
            'sessionType': 'herdr',
            'geometryTabId': '@11',
            'canResize': true,
            'tabs': [
              {
                'id': '@11',
                'name': 'selected',
                'panes': [
                  {
                    'id': '%21',
                    'tabId': '@11',
                    'tabName': 'selected',
                    'left': 0,
                    'top': 0,
                    'width': 60,
                    'height': 30,
                  },
                  {
                    'id': '%22',
                    'tabId': '@11',
                    'tabName': 'selected',
                    'left': 60,
                    'top': 0,
                    'width': 40,
                    'height': 30,
                  },
                ],
              },
            ],
          }),
        );
        await tester.pumpAndSettle();
        final views = tester
            .widgetList<PaneTerminalView>(find.byType(PaneTerminalView))
            .toList();
        expect(views.map((view) => view.pane.id), ['%21']);
        expect(views.map((view) => view.pane.width), [60]);
        expect(views.map((view) => view.pane.left), [0]);
      },
    );
  }

  testWidgets('화면을 떠나면 pane 구독이 닫힌다', (tester) async {
    final client = await pumpDetail(tester, size: phoneSize);
    expect(client.closedPanes, isEmpty);

    await tester.pumpWidget(
      wrapWithApp(const SizedBox.shrink(), client: client, size: phoneSize),
    );
    await tester.pumpAndSettle();

    expect(client.closedPanes, contains('%19'));
  });

  testWidgets('세션이 꺼져 있으면 빈 터미널 대신 사유와 재시도를 보여 준다', (tester) async {
    await pumpDetail(
      tester,
      size: phoneSize,
      surfaces: null,
      surfacesError: const SurfaceUnavailableException(
        SurfaceUnavailableReason.sessionNotRunning,
      ),
    );

    expect(find.textContaining('세션이 실행 중이 아닙니다'), findsOneWidget);
    expect(find.text('다시 시도'), findsOneWidget);
    expect(find.byType(PaneTerminalView), findsNothing);
  });

  testWidgets('재시도는 WS로 세션을 시작하고 반환된 터미널을 표시한다', (tester) async {
    final started = Completer<Map<String, dynamic>>();
    final client = FakeDesktopClient(
      surfacesError: const SurfaceUnavailableException(
        SurfaceUnavailableReason.sessionNotRunning,
      ),
    )..onRunCommand = (command) => started.future;
    await pumpDetail(tester, size: phoneSize, desktopClient: client);

    await tester.tap(find.text('다시 시도'));
    await tester.pump();
    expect(client.commandCalls.single.name, 'start-session');
    expect(client.commandCalls.single.fields, {'taskId': 'task-1'});
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('다시 시도'), findsNothing);

    started.complete({
      'surfaces': {
        'sessionType': 'herdr',
        'canResize': true,
        'tabs': [
          {
            'id': 'w1:t1',
            'name': 'work',
            'panes': [
              {
                'id': 'w1:p1',
                'tabId': 'w1:t1',
                'tabName': 'work',
                'command': 'codex',
                'left': 0,
                'top': 0,
                'width': 80,
                'height': 24,
              },
            ],
          },
        ],
      },
    });
    await tester.pumpAndSettle();
    expect(find.byType(PaneTerminalView), findsOneWidget);
    expect(client.openedPanes, contains('w1:p1'));
  });

  for (final failure in <Object>[
    const DesktopCommandFailure('herdr-missing', '세션을 시작하지 못했습니다'),
    const DesktopUpdateRequiredException(),
    const DesktopDisconnectedException(),
  ]) {
    testWidgets('세션 재시도 실패 $failure를 안내하고 다시 시도할 수 있다', (tester) async {
      final client = FakeDesktopClient(
        surfacesError: const SurfaceUnavailableException(
          SurfaceUnavailableReason.sessionNotRunning,
        ),
      )..onRunCommand = (command) async => throw failure;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      await tester.tap(find.text('다시 시도'));
      await tester.pumpAndSettle();

      final expected = switch (failure) {
        DesktopUpdateRequiredException() => desktopUpdateRequiredMessage,
        DesktopDisconnectedException() => desktopDisconnectedMessage,
        _ => 'Herdr가 설치되어 있지 않습니다.',
      };
      expect(find.textContaining(expected), findsOneWidget);
      expect(find.text('다시 시도'), findsOneWidget);
    });
  }

  testWidgets('원격 호스트에 닿지 못하면 세션이 아니라 연결을 확인하라고 알려 준다', (tester) async {
    await pumpDetail(
      tester,
      size: phoneSize,
      surfaces: null,
      surfacesError: const SurfaceUnavailableException(
        SurfaceUnavailableReason.remoteUnreachable,
      ),
    );

    expect(find.textContaining('원격 호스트에 연결하지 못했습니다'), findsOneWidget);
    expect(find.textContaining('세션이 실행 중이 아닙니다'), findsNothing);
    expect(find.text('다시 시도'), findsOneWidget);
  });

  testWidgets('zellij 버전이 낮으면 필요한 버전을 알려 준다', (tester) async {
    await pumpDetail(
      tester,
      size: phoneSize,
      surfaces: null,
      surfacesError: const SurfaceUnavailableException(
        SurfaceUnavailableReason.zellijTooOld,
      ),
    );

    expect(find.textContaining('zellij 0.44 이상'), findsOneWidget);
  });

  testWidgets('pane이 하나도 없으면 세션이 꺼진 것으로 안내한다', (tester) async {
    await pumpDetail(
      tester,
      size: phoneSize,
      surfaces: const TaskSurfaces(tabs: []),
    );

    expect(find.textContaining('세션이 실행 중이 아닙니다'), findsOneWidget);
  });

  group('데스크탑 태스크 화면에서 옮겨 온 것', () {
    testWidgets('작업 경로에 프로젝트와 제목을 표시하고 브랜치를 확인할 수 있다', (tester) async {
      await pumpDetail(tester, size: tabletSize);

      final header = find.byType(TerminalChromeHeader);
      expect(find.byTooltip('feat/kanvibe-mobile'), findsOneWidget);
      for (final label in ['kanvibe-repo', _task.title]) {
        expect(
          find.descendant(of: header, matching: find.text(label)),
          findsOneWidget,
        );
      }
      expect(find.byTooltip('태스크 메뉴'), findsOneWidget);
      await _showTaskActions(tester);
      expect(
        find.bySemanticsIdentifier('create-task-from-current'),
        findsOneWidget,
      );
      expect(find.byTooltip('정보'), findsOneWidget);
      expect(find.text('출력 수신 중'), findsNothing);
      expect(find.byTooltip('붙여넣기'), findsNothing);
    });

    testWidgets('정보를 누르면 데스크탑 정보 패널과 같은 칸이 열린다', (tester) async {
      await pumpDetail(tester, size: phoneSize);

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('정보'));
      await tester.pumpAndSettle();

      expect(find.text('브랜치'), findsOneWidget);
      expect(find.text('feat/kanvibe-mobile'), findsOneWidget);
      expect(find.text('베이스 브랜치'), findsOneWidget);
      expect(find.text('dev'), findsOneWidget);
    });

    testWidgets('PR 링크가 없는 태스크에는 PR 버튼이 없다', (tester) async {
      await pumpDetail(tester, size: phoneSize);

      expect(find.byTooltip('PR 열기'), findsNothing);
    });

    testWidgets('PR 링크가 있으면 PR 버튼이 생긴다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        task: const BoardTask(
          id: 'task-1',
          title: '모바일 클라이언트',
          status: TaskStatus.progress,
          prUrl: 'https://github.com/rookedsysc/kanvibe/pull/389',
        ),
      );

      await _showTaskActions(tester);
      expect(find.byTooltip('PR 열기'), findsOneWidget);
    });

    testWidgets('PR 링크가 있어도 dock에 PR 탭은 없다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        task: const BoardTask(
          id: 'task-1',
          title: '모바일 클라이언트',
          status: TaskStatus.progress,
          prUrl: 'https://github.com/rookedsysc/kanvibe/pull/389',
        ),
      );

      expect(find.byKey(const ValueKey('task-dock-terminal')), findsOneWidget);
      expect(find.byKey(const ValueKey('task-dock-pullRequest')), findsNothing);
      expect(find.text('풀 리퀘스트'), findsNothing);
    });
  });

  group('상태 옮기기', () {
    testWidgets('지금 상태는 후보에서 빠지고 Pending을 포함한 나머지는 선택할 수 있다', (tester) async {
      await pumpDetail(tester, size: phoneSize);

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();

      expect(find.text('Progress(으)로 옮기기'), findsNothing, reason: '지금 상태다');
      expect(find.text('Pending(으)로 옮기기'), findsOneWidget);
      for (final label in ['Todo', 'Review', 'Done']) {
        expect(find.text('$label(으)로 옮기기'), findsOneWidget);
      }
    });

    testWidgets('고른 상태를 데스크탑에 보내고 화면의 태스크도 그 상태가 된다', (tester) async {
      final client = await pumpDetail(tester, size: phoneSize);

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Review(으)로 옮기기'));
      await tester.pumpAndSettle();

      expect(client.statusCalls.single.taskId, 'task-1');
      expect(client.statusCalls.single.status, TaskStatus.review);

      /// 시트를 다시 열면 이제 Review가 후보에서 빠져 있어야 화면이 새 상태를 든 것이다
      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      expect(find.text('Review(으)로 옮기기'), findsNothing);
      expect(find.text('Progress(으)로 옮기기'), findsOneWidget);
    });

    testWidgets('데스크탑이 거절하면 시트를 닫지 않고 사유를 남긴다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        statusError: const DesktopRequestException(404),
      );

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Done(으)로 옮기기'));
      await tester.pumpAndSettle();

      expect(find.text('데스크탑에서 이미 지워진 태스크입니다.'), findsOneWidget);
      expect(
        find.text('Done(으)로 옮기기'),
        findsOneWidget,
        reason: '시트가 열린 채여야 다시 고를 수 있다',
      );
    });
    testWidgets('옮기는 동안 고른 버튼에 무엇을 하는지 보인다', (tester) async {
      final pending = Completer<void>();
      await pumpDetail(
        tester,
        size: phoneSize,
        desktopClient: _HeldMutationClient(
          surfaces: _surfaces,
          pendingStatus: pending,
        ),
      );

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Review(으)로 옮기기'));
      await tester.pump();

      expect(find.text('Review(으)로 옮기는 중…'), findsOneWidget);
      expect(
        find.text('Todo(으)로 옮기기'),
        findsOneWidget,
        reason: '다른 버튼 문구는 그대로다',
      );

      pending.complete();
      await tester.pumpAndSettle();
    });

    testWidgets('이동 중 시트를 닫아도 성공하면 상세 상태가 바뀐다', (tester) async {
      final pending = Completer<void>();
      await pumpDetail(
        tester,
        size: phoneSize,
        desktopClient: _HeldMutationClient(
          surfaces: _surfaces,
          pendingStatus: pending,
        ),
      );

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Review(으)로 옮기기'));
      await tester.pump();

      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text('Todo(으)로 옮기기'), findsNothing, reason: '시트는 닫혔다');

      pending.complete();
      await tester.pumpAndSettle();

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      expect(find.text('Review(으)로 옮기기'), findsNothing);
      expect(find.text('Progress(으)로 옮기기'), findsOneWidget);
    });
  });

  group('세션 종류 변경', () {
    const tmuxSurfaces = TaskSurfaces(
      tabs: [_twoPaneWindow],
      canResize: true,
      sessionType: SessionType.tmux,
    );

    Future<void> chooseZellij(WidgetTester tester) async {
      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('세션 종류 바꾸기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('zellij(으)로 바꾸기'));
      await tester.pumpAndSettle();
    }

    testWidgets('데스크탑이 세션 종류를 바꿔 스트림을 끊으면 오류 없이 새 세션 pane에 다시 붙는다', (
      tester,
    ) async {
      final client = await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: tmuxSurfaces,
      );
      client.surfaces = const TaskSurfaces(
        tabs: [_secondWindow],
        sessionType: SessionType.zellij,
      );
      client.paneCloseCodes['%19'] = taskSessionChangedCloseCode;

      await client.openedPanes['%19']!.close();
      await tester.pumpAndSettle();

      expect(client.openedPanes.keys, contains('%21'));
      expect(find.textContaining('연결이 끊겼습니다'), findsNothing);
      expect(find.textContaining('터미널 스트림에 오류'), findsNothing);
    });

    testWidgets('새 세션의 pane id가 이전과 같아도 스트림을 새로 연다', (tester) async {
      final client = await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: tmuxSurfaces,
      );
      final previousStream = client.openedPanes['%19']!;
      client.surfaces = const TaskSurfaces(
        tabs: [_twoPaneWindow],
        sessionType: SessionType.zellij,
      );
      client.paneCloseCodes['%19'] = taskSessionChangedCloseCode;

      await previousStream.close();
      await tester.pumpAndSettle();

      expect(client.openedPanes['%19'], isNot(same(previousStream)));
      expect(find.textContaining('연결이 끊겼습니다'), findsNothing);
    });

    testWidgets('바꾸는 동안 고른 버튼에 세션을 준비하는 중을 보인다', (tester) async {
      final pending = Completer<void>();
      final client = _HeldMutationClient(
        surfaces: tmuxSurfaces,
        pendingSessionTypeChange: pending,
      )..isTaskSessionAlive = false;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('세션 종류 바꾸기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('zellij(으)로 바꾸기'));
      await tester.pump();
      await tester.pump();

      expect(find.text('세션을 준비하는 중…'), findsOneWidget);

      pending.complete();
      await tester.pumpAndSettle();
    });

    testWidgets('세션 변경 중 시트를 닫아도 반영된다', (tester) async {
      final pending = Completer<void>();
      final client = _HeldMutationClient(
        surfaces: tmuxSurfaces,
        pendingSessionTypeChange: pending,
      )..isTaskSessionAlive = false;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      // 변경을 기다리는 동안 진행 표시가 계속 돌아 settle을 기다리지 않는다
      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('세션 종류 바꾸기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('zellij(으)로 바꾸기'));
      await tester.pump();
      await tester.pump();
      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text('zellij(으)로 바꾸기'), findsNothing, reason: '시트는 닫혔다');

      client.surfaces = const TaskSurfaces(
        tabs: [_twoPaneWindow],
        canResize: true,
        sessionType: SessionType.zellij,
      );
      pending.complete();
      await tester.pumpAndSettle();

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('세션 종류 바꾸기'));
      await tester.pumpAndSettle();
      expect(find.text('지금은 zellij입니다.'), findsOneWidget);
    });

    testWidgets('기존 세션이 켜져 있으면 닫을지 묻고 닫기를 고르면 닫으라고 보낸 뒤 시트를 닫는다', (
      tester,
    ) async {
      final client = await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: tmuxSurfaces,
      );

      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('세션 종류 바꾸기'));
      await tester.pumpAndSettle();
      expect(find.text('지금은 tmux입니다.'), findsOneWidget);
      expect(find.text('tmux(으)로 바꾸기'), findsNothing);
      await tester.tap(find.text('zellij(으)로 바꾸기'));
      await tester.pumpAndSettle();

      expect(find.text('기존 세션 닫기'), findsOneWidget);
      await tester.tap(find.text('닫기'));
      await tester.pumpAndSettle();

      expect(client.sessionTypeChangeCalls.single, (
        taskId: 'task-1',
        sessionType: SessionType.zellij,
        shouldCloseExistingSession: true,
      ));
      expect(find.text('지금은 tmux입니다.'), findsNothing);
    });

    testWidgets('남겨 두기를 고르면 기존 세션을 닫지 않고 바꾼다', (tester) async {
      final client = await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: tmuxSurfaces,
      );

      await chooseZellij(tester);
      await tester.tap(find.text('남겨 두기'));
      await tester.pumpAndSettle();

      expect(
        client.sessionTypeChangeCalls.single.shouldCloseExistingSession,
        isFalse,
      );
    });

    testWidgets('기존 세션이 꺼져 있으면 묻지 않고 바꾼다', (tester) async {
      final client = FakeDesktopClient(surfaces: tmuxSurfaces)
        ..isTaskSessionAlive = false;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      await chooseZellij(tester);

      expect(find.text('기존 세션 닫기'), findsNothing);
      expect(client.sessionTypeChangeCalls.single, (
        taskId: 'task-1',
        sessionType: SessionType.zellij,
        shouldCloseExistingSession: false,
      ));
    });

    testWidgets('닫기 확인 창을 그냥 닫으면 바꾸지 않고 다시 고를 수 있다', (tester) async {
      final client = await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: tmuxSurfaces,
      );

      await chooseZellij(tester);
      await tester.tapAt(const Offset(5, 5));
      await tester.pumpAndSettle();

      expect(client.sessionTypeChangeCalls, isEmpty);
      final retryButton = tester.widget<OutlinedButton>(
        find.widgetWithText(OutlinedButton, 'zellij(으)로 바꾸기'),
      );
      expect(retryButton.onPressed, isNotNull);
    });

    testWidgets('데스크탑에 새 세션 도구가 없으면 그 사유를 시트에 남긴다', (tester) async {
      final client = FakeDesktopClient(surfaces: tmuxSurfaces)
        ..isTaskSessionAlive = false
        ..sessionTypeChangeError = const DesktopRequestException(
          409,
          message: 'zellij이(가) 설치되어 있지 않습니다. 데스크탑에서 설치한 뒤 다시 시도해 주세요.',
        );
      await pumpDetail(tester, size: phoneSize, desktopClient: client);

      await chooseZellij(tester);

      expect(find.textContaining('데스크탑에서 설치한 뒤'), findsOneWidget);
      expect(find.text('지금은 tmux입니다.'), findsOneWidget);
    });
  });

  group('삭제', () {
    /// 삭제가 끝나면 상세 화면이 닫혀 보드로 돌아가야 하므로, 보드 자리에서 상세 화면을 띄운다
    Future<FakeDesktopClient> pumpDetailFromBoard(
      WidgetTester tester, {
      List<Object?> deleteErrors = const [],
      int failedPeerCount = 0,
      FakeDesktopClient? heldClient,
    }) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final client =
          heldClient ??
          FakeDesktopClient(
            surfaces: _surfaces,
            deleteErrors: deleteErrors,
            failedPeerCount: failedPeerCount,
          );
      await tester.pumpWidget(
        wrapWithApp(
          Builder(
            builder: (context) => Scaffold(
              body: Center(
                child: TextButton(
                  onPressed: () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => const TaskDetailScreen(task: _task),
                    ),
                  ),
                  child: const Text('보드'),
                ),
              ),
            ),
          ),
          client: client,
          size: phoneSize,
        ),
      );
      await tester.tap(find.text('보드'));
      await tester.pumpAndSettle();
      await _showTaskActions(tester);
      await tester.tap(find.byTooltip('상태 옮기기'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('삭제'));
      await tester.pumpAndSettle();
      return client;
    }

    testWidgets('상태 시트의 삭제는 한 번 더 묻고, 취소하면 아무것도 지우지 않는다', (tester) async {
      final client = await pumpDetailFromBoard(tester);

      expect(find.text('이 작업을 삭제하시겠습니까?'), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, isEmpty);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });

    testWidgets('확인하면 변경을 지키는 기본 삭제를 보내고 보드로 돌아간다', (tester) async {
      final client = await pumpDetailFromBoard(tester);

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [(taskId: 'task-1', isForced: false)]);
      expect(find.byType(TaskDetailScreen), findsNothing);
      expect(find.text('보드'), findsOneWidget);
      expect(find.byType(SnackBar), findsNothing);
    });

    testWidgets('꺼져 있던 다른 데스크탑에는 남았다고 보드에서 알린다', (tester) async {
      await pumpDetailFromBoard(tester, failedPeerCount: 1);

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(find.byType(TaskDetailScreen), findsNothing);
      expect(
        find.text('다른 데스크탑 1곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.'),
        findsOneWidget,
      );
    });

    testWidgets('커밋하지 않은 변경 때문에 거절되면 데스크탑처럼 강제 삭제를 고를 수 있다', (tester) async {
      final client = await pumpDetailFromBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('dirty-worktree', '커밋하지 않은 변경이 있습니다'),
        ],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();
      expect(find.text('커밋하지 않은 변경이 있습니다'), findsOneWidget);
      await tester.tap(find.text('강제 삭제'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [
        (taskId: 'task-1', isForced: false),
        (taskId: 'task-1', isForced: true),
      ]);
      expect(find.byType(TaskDetailScreen), findsNothing);
    });

    testWidgets('강제 삭제를 취소하면 시트에 남아 아무것도 더 지우지 않는다', (tester) async {
      final client = await pumpDetailFromBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('dirty-worktree', '커밋하지 않은 변경이 있습니다'),
        ],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();

      expect(client.deleteCalls, [(taskId: 'task-1', isForced: false)]);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });

    testWidgets('깨진 저장소는 동의 후 등록만 제거하고 상세를 닫는다', (tester) async {
      final client = await pumpDetailFromBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('invalid-worktree', 'Git 저장소를 찾을 수 없습니다'),
        ],
      );
      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();
      expect(find.text('태스크 등록만 제거할까요?'), findsOneWidget);
      expect(client.removedRegistrationIds, isEmpty);
      await tester.tap(find.widgetWithText(TextButton, '등록만 제거'));
      await tester.pumpAndSettle();
      expect(client.removedRegistrationIds, ['task-1']);
      expect(client.deleteCalls, [(taskId: 'task-1', isForced: false)]);
      expect(find.byType(TaskDetailScreen), findsNothing);
    });

    testWidgets('상세에서 등록 제거를 취소하면 태스크를 유지한다', (tester) async {
      final client = await pumpDetailFromBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('invalid-worktree', 'Git 저장소를 찾을 수 없습니다'),
        ],
      );
      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();
      expect(find.text('태스크 등록만 제거할까요?'), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();
      expect(client.removedRegistrationIds, isEmpty);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });

    testWidgets('그 밖의 실패는 시트를 닫지 않고 데스크탑이 알려 준 사유를 남긴다', (tester) async {
      await pumpDetailFromBoard(
        tester,
        deleteErrors: const [DesktopCommandFailure('server-error', '서버 오류')],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(find.text('서버 오류'), findsOneWidget);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });

    testWidgets('삭제를 기다리는 동안 시트를 닫아도 끝나면 경고를 띄우고 보드로 돌아간다', (tester) async {
      final pending = Completer<Map<String, dynamic>>();
      await pumpDetailFromBoard(
        tester,
        heldClient: _HeldDeletionClient(surfaces: _surfaces, pending: pending),
      );
      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pump();
      expect(find.text('삭제하는 중…'), findsOneWidget);

      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.text('삭제하는 중…'), findsNothing);
      expect(find.byType(TaskDetailScreen), findsOneWidget);

      pending.complete({'ok': true, 'failedPeerCount': 1});
      await tester.pumpAndSettle();

      expect(find.byType(TaskDetailScreen), findsNothing);
      expect(
        find.text('다른 데스크탑 1곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.'),
        findsOneWidget,
      );
    });

    testWidgets('이미 지워진 태스크는 삭제된 것으로 보고 보드로 돌아간다', (tester) async {
      await pumpDetailFromBoard(
        tester,
        deleteErrors: const [
          DesktopCommandFailure('task-not-found', '없는 태스크입니다'),
        ],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(find.byType(TaskDetailScreen), findsNothing);
    });

    testWidgets('데스크탑이 명령을 모르면 업데이트 안내를 시트에 남긴다', (tester) async {
      await pumpDetailFromBoard(
        tester,
        deleteErrors: const [DesktopUpdateRequiredException()],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(find.text('데스크탑 앱을 업데이트해 주세요'), findsOneWidget);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });

    testWidgets('연결이 끊겨 있으면 끊김 안내를 시트에 남긴다', (tester) async {
      await pumpDetailFromBoard(
        tester,
        deleteErrors: const [DesktopDisconnectedException()],
      );

      await tester.tap(find.widgetWithText(TextButton, '삭제').last);
      await tester.pumpAndSettle();

      expect(find.text('데스크탑과 연결이 끊겼습니다. 연결을 확인해 주세요.'), findsOneWidget);
      expect(find.byType(TaskDetailScreen), findsOneWidget);
    });
  });
  group('탭 개요 시트', () {
    /// 사용자가 붙인 pane 이름이 있는 창과 없는 창을 함께 둔다
    const titledSurfaces = TaskSurfaces(
      tabs: [
        MirrorTab(
          id: '@10',
          name: 'kanvibe',
          panes: [
            MirrorPane(
              id: '%19',
              tabId: '@10',
              tabName: 'kanvibe',
              command: 'claude',
              title: '리뷰 에이전트',
              left: 0,
              top: 0,
              width: 50,
              height: 30,
            ),
            MirrorPane(
              id: '%20',
              tabId: '@10',
              tabName: 'kanvibe',
              command: 'zsh',
              left: 51,
              top: 0,
              width: 49,
              height: 30,
            ),
          ],
        ),
        _secondWindow,
      ],
      canResize: true,
    );
    Finder inOverviewPane(String paneId, String text) => find.descendant(
      of: find.bySemanticsIdentifier('terminal-overview-pane-$paneId'),
      matching: find.text(text),
    );
    String selectedPaneId(WidgetTester tester) =>
        tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id;

    testWidgets('폰에서는 탭과 지금 탭의 pane을 한 줄에 두고 다른 탭은 pane 수로 접는다', (
      tester,
    ) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        initialWindowId: '@11',
        initialPaneId: '%21',
      );

      expect(find.byKey(const ValueKey('terminal-pane-strip')), findsNothing);
      final currentGroup = find.byKey(
        const ValueKey('terminal-current-window-group'),
      );
      expect(
        find.descendant(
          of: currentGroup,
          matching: find.bySemanticsIdentifier('terminal-window-@11'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: currentGroup,
          matching: find.bySemanticsIdentifier('terminal-tab-%21'),
        ),
        findsOneWidget,
      );
      expect(find.bySemanticsIdentifier('terminal-tab-%19'), findsNothing);
      expect(
        find.descendant(
          of: find.bySemanticsIdentifier('terminal-window-@10'),
          matching: find.text('2'),
        ),
        findsOneWidget,
      );
    });

    testWidgets('폰 지금 탭 묶음은 탭 이름과 pane 닫기를 상자 안에 두고 탭 닫기 버튼은 따로 두지 않는다', (
      tester,
    ) async {
      await pumpDetail(tester, size: phoneSize);

      final currentGroup = find.byKey(
        const ValueKey('terminal-current-window-group'),
      );
      for (final identifier in [
        'terminal-window-@10',
        'close-terminal-tab-%19',
        'close-terminal-tab-%20',
      ]) {
        expect(
          find.descendant(
            of: currentGroup,
            matching: find.bySemanticsIdentifier(identifier),
          ),
          findsOneWidget,
          reason: '$identifier는 지금 탭 묶음 안에 있어야 한다',
        );
      }
      // 탭 전체 닫기는 탭 이름 길게 누르기와 탭 개요 시트가 맡는다
      expect(
        find.bySemanticsIdentifier('close-current-terminal-window-@10'),
        findsNothing,
      );
    });

    testWidgets('pane이 하나인 탭은 칩 닫기가 탭 닫기이고 이름표를 두지 않는다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        initialWindowId: '@11',
        initialPaneId: '%21',
      );

      expect(
        find.bySemanticsIdentifier('close-terminal-tab-%21'),
        findsOneWidget,
      );
      expect(
        find.bySemanticsIdentifier('terminal-current-pane-label'),
        findsNothing,
      );
    });

    testWidgets('나뉜 탭을 보면 터미널 위에 탭 › pane 이름표를 둔다', (tester) async {
      await pumpDetail(tester, size: phoneSize);

      final label = find.bySemanticsIdentifier('terminal-current-pane-label');
      expect(
        find.descendant(of: label, matching: find.text('kanvibe ›')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: label, matching: find.text('Pane 1')),
        findsOneWidget,
      );

      await tapInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-tab-%20'),
      );
      await tester.pumpAndSettle();
      expect(
        find.descendant(of: label, matching: find.text('Pane 2')),
        findsOneWidget,
      );
    });

    testWidgets('개요 버튼은 탭 수를 보이고 모든 탭과 pane을 시트에 펼친다', (tester) async {
      await pumpDetail(tester, size: phoneSize);
      final overview = find.bySemanticsIdentifier('terminal-tab-overview');
      expect(
        find.descendant(of: overview, matching: find.text('2')),
        findsOneWidget,
      );

      await openTerminalOverview(tester);

      expect(find.text('터미널 탭'), findsOneWidget);
      expect(find.text('탭 2개 · pane 3개'), findsOneWidget);
      for (final windowId in ['@10', '@11']) {
        expect(
          find.bySemanticsIdentifier('terminal-overview-window-$windowId'),
          findsOneWidget,
        );
      }
      for (final paneId in ['%19', '%20', '%21']) {
        expect(
          find.bySemanticsIdentifier('terminal-overview-pane-$paneId'),
          findsOneWidget,
        );
      }
      final selectedCell = find.bySemanticsIdentifier(
        'terminal-overview-pane-%19',
      );
      expect(
        tester.widget<Semantics>(selectedCell).properties.selected,
        isTrue,
      );

      await tester.tap(find.bySemanticsIdentifier('terminal-overview-done'));
      await tester.pumpAndSettle();
      expect(
        find.bySemanticsIdentifier('terminal-overview-window-@10'),
        findsNothing,
      );
      expect(selectedPaneId(tester), '%19');
    });

    testWidgets('pane 칸은 실행 명령 대신 붙인 이름을, 이름이 없으면 Pane N을 보인다', (tester) async {
      await pumpDetail(tester, size: phoneSize, surfaces: titledSurfaces);
      await openTerminalOverview(tester);

      expect(find.text('kanvibe'), findsWidgets);
      expect(inOverviewPane('%19', '리뷰 에이전트'), findsOneWidget);
      expect(inOverviewPane('%19', 'claude'), findsNothing);
      expect(inOverviewPane('%20', 'Pane 2'), findsOneWidget);
      expect(inOverviewPane('%20', 'zsh'), findsNothing);
      expect(
        find.descendant(
          of: find.bySemanticsIdentifier('terminal-overview-pane-%20'),
          matching: find.byType(Text),
        ),
        findsOneWidget,
        reason: '이름 없는 pane은 Pane N 한 줄만 있어야 한다',
      );
    });

    testWidgets('폰 탭 줄의 pane도 실행 명령 대신 붙인 이름이나 Pane N을 보인다', (tester) async {
      await pumpDetail(tester, size: phoneSize, surfaces: titledSurfaces);

      Finder inStripPane(String paneId, String text) => find.descendant(
        of: find.bySemanticsIdentifier('terminal-tab-$paneId'),
        matching: find.text(text),
      );
      expect(inStripPane('%19', '리뷰 에이전트'), findsOneWidget);
      expect(inStripPane('%19', 'claude'), findsNothing);
      expect(inStripPane('%20', 'Pane 2'), findsOneWidget);
      expect(inStripPane('%20', 'zsh'), findsNothing);
      expect(inStripPane('%20', '2 ·'), findsNothing);
    });

    testWidgets('다른 탭의 pane 칸을 누르면 시트를 닫고 그 pane을 연다', (tester) async {
      final client = await pumpDetail(tester, size: phoneSize);
      await openTerminalOverview(tester);

      await tester.tap(
        find.bySemanticsIdentifier('terminal-overview-pane-%21'),
      );
      await tester.pumpAndSettle();

      expect(
        find.bySemanticsIdentifier('terminal-overview-window-@11'),
        findsNothing,
      );
      expect(selectedPaneId(tester), '%21');
      expect(client.openedPanes.keys, contains('%21'));
      expect(client.closedPanes, contains('%19'));
    });

    testWidgets('탭이 하나뿐이면 시트 카드에 닫기 버튼을 두지 않는다', (tester) async {
      await pumpDetail(
        tester,
        size: phoneSize,
        surfaces: const TaskSurfaces(tabs: [_twoPaneWindow], canResize: true),
      );
      await openTerminalOverview(tester);

      expect(
        find.bySemanticsIdentifier('terminal-overview-window-@10'),
        findsOneWidget,
      );
      expect(
        find.bySemanticsIdentifier('close-terminal-window-@10'),
        findsNothing,
      );
    });

    testWidgets('시트의 새 탭은 시트를 닫고 탭을 추가한다', (tester) async {
      final client = FakeDesktopClient(
        surfaces: _surfaces,
        onCreateTerminalTab: () async =>
            (surfaces: _createdSurfaces, paneId: '%22'),
      );
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      await openTerminalOverview(tester);

      await tester.tap(find.bySemanticsIdentifier('terminal-overview-create'));
      await tester.pumpAndSettle();

      expect(find.text('터미널 탭'), findsNothing);
      expect(client.createdTabCalls, hasLength(1));
      expect(selectedPaneId(tester), '%22');
    });

    testWidgets('태블릿 폭에서는 탭 줄과 pane 줄을 나눠 두고 개요 버튼을 두지 않는다', (tester) async {
      await pumpDetail(tester, size: const Size(1024, 768));

      expect(find.byKey(const ValueKey('terminal-pane-strip')), findsOneWidget);
      expect(find.bySemanticsIdentifier('terminal-tab-overview'), findsNothing);
      expect(
        find.bySemanticsIdentifier('close-terminal-window-@10'),
        findsOneWidget,
      );
    });

    test('pane 좌표를 카드 크기로 줄이고 좌표가 없으면 위아래로 쌓는다', () {
      const area = Size(200, 100);
      expect(paneMinimapRects(_twoPaneWindow.panes, area), [
        const Rect.fromLTWH(0, 0, 100, 100),
        const Rect.fromLTWH(102, 0, 98, 100),
      ]);
      const unmeasured = [
        MirrorPane(
          id: '%1',
          tabId: '1',
          tabName: '',
          command: 'a',
          left: 0,
          top: 0,
          width: 0,
          height: 0,
        ),
        MirrorPane(
          id: '%2',
          tabId: '1',
          tabName: '',
          command: 'b',
          left: 0,
          top: 0,
          width: 0,
          height: 0,
        ),
      ];
      expect(paneMinimapRects(unmeasured, area), [
        const Rect.fromLTWH(0, 0, 200, 50),
        const Rect.fromLTWH(0, 50, 200, 50),
      ]);
    });
  });

  group('탭 닫기', () {
    Finder closeButton(String paneId) =>
        find.bySemanticsIdentifier('close-terminal-tab-$paneId');

    /// 탭 하나가 pane 하나인 목록의 서버 응답 모양
    Map<String, dynamic> closedResult(List<String> remainingPaneIds) => {
      'ok': true,
      'surfaces': {
        'sessionType': 'tmux',
        'canResize': true,
        'tabs': [
          for (final paneId in remainingPaneIds)
            {
              'id': 'tab$paneId',
              'panes': [
                {'id': paneId, 'width': 80, 'height': 24, 'command': 'zsh'},
              ],
            },
        ],
      },
    };

    Future<FakeDesktopClient> pumpClosable(
      WidgetTester tester, {
      required Future<Map<String, dynamic>> Function(DesktopCommand command)
      onRunCommand,
      TaskSurfaces surfaces = _surfaces,
    }) async {
      final client = FakeDesktopClient(surfaces: surfaces)
        ..onRunCommand = onRunCommand;
      await pumpDetail(tester, size: phoneSize, desktopClient: client);
      return client;
    }

    String selectedPaneId(WidgetTester tester) =>
        tester.widget<PaneTerminalView>(find.byType(PaneTerminalView)).pane.id;

    testWidgets('창을 닫기 전에 확인하고 마지막 창을 보존한다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'preview-window-close'
            ? {
                'ok': true,
                'processNames': ['vim'],
              }
            : closedResult(['%21']),
      );
      final closeWindow = find.bySemanticsIdentifier(
        'close-terminal-window-@10',
      );
      // 폰에서는 창 닫기가 탭 개요 시트의 카드에 있다
      await openTerminalOverview(tester);
      await tester.tap(closeWindow);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));
      expect(find.text('이 창을 닫으면 vim 프로세스가 종료됩니다.'), findsOneWidget);
      await tester.tap(find.widgetWithText(OutlinedButton, '취소'));
      await tester.pumpAndSettle();
      expect(selectedPaneId(tester), '%19');
      expect(client.commandCalls.map((command) => command.name), [
        'preview-window-close',
      ]);

      await openTerminalOverview(tester);
      await tester.tap(closeWindow);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));
      await tester.tap(find.widgetWithText(TextButton, '닫기'));
      await tester.pumpAndSettle();
      expect(client.commandCalls.map((command) => command.name), [
        'preview-window-close',
        'preview-window-close',
        'close-window',
      ]);
      expect(client.commandCalls.last.fields, {
        'taskId': 'task-1',
        'windowId': '@10',
      });
      expect(selectedPaneId(tester), '%21');
      await openTerminalOverview(tester);
      expect(
        find.bySemanticsIdentifier('terminal-overview-window-tab%21'),
        findsOneWidget,
      );
      expect(
        find.bySemanticsIdentifier('close-terminal-window-tab%21'),
        findsNothing,
      );
    });

    Future<void> longPressInTerminalStrip(
      WidgetTester tester,
      Finder target,
    ) async {
      await tester.ensureVisible(target);
      await tester.pump();
      await tester.longPress(target);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));
    }

    testWidgets('폰에서 탭 이름을 길게 누르면 확인한 뒤 그 탭을 닫는다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'preview-window-close'
            ? {
                'ok': true,
                'processNames': ['vim'],
              }
            : closedResult(['%21']),
      );

      await longPressInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-window-@10'),
      );
      expect(find.text('이 창을 닫으면 vim 프로세스가 종료됩니다.'), findsOneWidget);
      await tester.tap(find.widgetWithText(TextButton, '닫기'));
      await tester.pumpAndSettle();

      expect(client.commandCalls.map((command) => command.name), [
        'preview-window-close',
        'close-window',
      ]);
      expect(client.commandCalls.last.fields, {
        'taskId': 'task-1',
        'windowId': '@10',
      });
      expect(selectedPaneId(tester), '%21');
    });

    testWidgets('다른 탭 이름을 길게 눌러도 확인을 묻고 취소하면 아무 탭도 닫지 않는다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'preview-window-close'
            ? {'ok': true, 'processNames': <String>[]}
            : closedResult(['%19', '%20']),
      );

      await longPressInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-window-@11'),
      );
      // 유휴 탭이어도 pane이 함께 닫히므로 늘 묻는다
      expect(find.text('이 터미널 창의 모든 pane을 닫습니다.'), findsOneWidget);
      await tester.tap(find.widgetWithText(OutlinedButton, '취소'));
      await tester.pumpAndSettle();

      expect(client.commandCalls.map((command) => command.name), [
        'preview-window-close',
      ]);
      expect(selectedPaneId(tester), '%19');
      expect(find.bySemanticsIdentifier('terminal-window-@11'), findsOneWidget);
    });

    testWidgets('탭 이름은 스크린 리더에 길게 눌러 탭을 닫을 수 있다고 알린다', (tester) async {
      final semantics = tester.ensureSemantics();
      await pumpClosable(
        tester,
        onRunCommand: (command) async => closedResult(['%21']),
      );

      expect(
        tester.getSemantics(find.bySemanticsIdentifier('terminal-window-@10')),
        isSemantics(hasLongPressAction: true, onLongPressHint: '탭 닫기'),
      );
      semantics.dispose();
    });

    testWidgets('탭이 하나뿐이면 탭 이름을 길게 눌러도 닫지 않는다', (tester) async {
      final client = await pumpClosable(
        tester,
        surfaces: const TaskSurfaces(tabs: [_twoPaneWindow], canResize: true),
        onRunCommand: (command) async => closedResult(['%19', '%20']),
      );

      await longPressInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-window-@10'),
      );

      expect(find.byType(AlertDialog), findsNothing);
      expect(client.commandCalls, isEmpty);
    });

    testWidgets('유휴 셸은 확인 없이 닫고 선택은 다음 탭으로 넘어간다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'get-tab-close-info'
            ? {'ok': true, 'processNames': <String>[]}
            : closedResult(['%20', '%21']),
      );

      await tester.tap(closeButton('%19'));
      await tester.pumpAndSettle();

      expect(find.byType(AlertDialog), findsNothing);
      expect(client.commandCalls.map((command) => command.name), [
        'get-tab-close-info',
        'close-tab',
      ]);
      expect(client.commandCalls.last.fields, {
        'taskId': 'task-1',
        'paneId': '%19',
      });
      expect(selectedPaneId(tester), '%20');
      expect(closeButton('%19'), findsNothing);
    });

    testWidgets('선택한 탭을 닫으면 앞 탭이 선택된다', (tester) async {
      await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'get-tab-close-info'
            ? {'ok': true, 'processNames': <String>[]}
            : closedResult(['%19', '%21']),
      );
      await tapInTerminalStrip(
        tester,
        find.bySemanticsIdentifier('terminal-tab-%20'),
      );
      await tester.pumpAndSettle();
      expect(selectedPaneId(tester), '%20');

      await tapInTerminalStrip(tester, closeButton('%20'));
      await tester.pumpAndSettle();

      expect(selectedPaneId(tester), '%19');
    });

    testWidgets('프로세스가 돌고 있으면 이름을 보여 주고, 취소하면 닫지 않는다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => {
          'ok': true,
          'processNames': ['vim'],
        },
      );

      await tapInTerminalStrip(tester, closeButton('%20'));
      await tester.pumpAndSettle();
      expect(find.text('vim 실행 중인 탭을 닫으면 종료됩니다'), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();

      expect(client.commandCalls.map((command) => command.name), [
        'get-tab-close-info',
      ]);
      expect(closeButton('%20'), findsOneWidget);
    });

    testWidgets('프로세스가 돌고 있어도 확인하면 닫는다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'get-tab-close-info'
            ? {
                'ok': true,
                'processNames': ['vim'],
              }
            : closedResult(['%19', '%21']),
      );

      await tapInTerminalStrip(tester, closeButton('%20'));
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(TextButton, '닫기'));
      await tester.pumpAndSettle();

      expect(client.commandCalls.map((command) => command.name), [
        'get-tab-close-info',
        'close-tab',
      ]);
      expect(closeButton('%20'), findsNothing);
    });

    testWidgets('프로세스 조회가 실패하면 확인을 거친다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async =>
            throw const DesktopCommandFailure('server-error', '서버 오류'),
      );

      await tapInTerminalStrip(tester, closeButton('%20'));
      await tester.pumpAndSettle();

      expect(find.byType(AlertDialog), findsOneWidget);
      await tester.tap(find.text('취소'));
      await tester.pumpAndSettle();
      expect(client.commandCalls.map((command) => command.name), [
        'get-tab-close-info',
      ]);
    });

    testWidgets('탭이 하나뿐이면 닫기 버튼이 눌리지 않는다', (tester) async {
      final client = await pumpClosable(
        tester,
        surfaces: const TaskSurfaces(
          tabs: [
            MirrorTab(
              id: '@10',
              name: 'kanvibe',
              panes: [
                MirrorPane(
                  id: '%19',
                  tabId: '@10',
                  tabName: 'kanvibe',
                  command: 'zsh',
                  left: 0,
                  top: 0,
                  width: 80,
                  height: 24,
                ),
              ],
            ),
          ],
        ),
        onRunCommand: (command) async => throw StateError('보내면 안 된다'),
      );

      await tester.tap(closeButton('%19'), warnIfMissed: false);
      await tester.pumpAndSettle();

      expect(client.commandCalls, isEmpty);
      final button = tester.widget<IconButton>(
        find.descendant(
          of: closeButton('%19'),
          matching: find.byType(IconButton),
        ),
      );
      expect(button.onPressed, isNull);
    });

    testWidgets('닫기 버튼은 최소 터치 크기를 지킨다', (tester) async {
      await pumpClosable(
        tester,
        onRunCommand: (command) async => throw StateError('보내면 안 된다'),
      );

      final size = tester.getSize(closeButton('%19'));

      expect(size.width, greaterThanOrEqualTo(48));
      expect(size.height, greaterThanOrEqualTo(48));
    });

    testWidgets('마지막 탭이라고 거절되면 그 사유를 알리고 탭을 그대로 둔다', (tester) async {
      await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'get-tab-close-info'
            ? {'ok': true, 'processNames': <String>[]}
            : throw const DesktopCommandFailure('last-tab', '마지막 탭은 닫을 수 없습니다'),
      );

      await tester.tap(closeButton('%19'));
      await tester.pumpAndSettle();

      expect(find.text('마지막 탭은 닫을 수 없습니다'), findsOneWidget);
      expect(closeButton('%19'), findsOneWidget);
    });

    testWidgets('이미 닫힌 탭은 성공으로 보고 목록을 다시 받아 안내 없이 끝낸다', (tester) async {
      await pumpClosable(
        tester,
        onRunCommand: (command) async => command.name == 'get-tab-close-info'
            ? {'ok': true, 'processNames': <String>[]}
            : throw const DesktopCommandFailure(
                'pane-not-found',
                '이미 닫혔거나 이 태스크에 없는 탭입니다',
              ),
      );

      await tester.tap(closeButton('%19'));
      await tester.pumpAndSettle();

      expect(find.byType(SnackBar), findsNothing);
    });

    testWidgets('데스크탑이 명령을 모르면 보내지 않고 업데이트 안내를 띄운다', (tester) async {
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) async =>
            throw const DesktopUpdateRequiredException(),
      );

      await tester.tap(closeButton('%19'));
      await tester.pumpAndSettle();

      expect(find.text('데스크탑 앱을 업데이트해 주세요'), findsOneWidget);
      expect(find.byType(AlertDialog), findsNothing);
      expect(client.commandCalls.map((command) => command.name), [
        'get-tab-close-info',
      ]);
    });

    testWidgets('연결이 끊겨 있으면 끊김 안내를 띄운다', (tester) async {
      await pumpClosable(
        tester,
        onRunCommand: (command) async =>
            throw const DesktopDisconnectedException(),
      );

      await tester.tap(closeButton('%19'));
      await tester.pumpAndSettle();

      expect(find.text('데스크탑과 연결이 끊겼습니다. 연결을 확인해 주세요.'), findsOneWidget);
    });

    testWidgets('닫기 응답을 기다리는 동안 고른 다른 탭을 유지한다', (tester) async {
      final pending = Completer<Map<String, dynamic>>();
      await pumpClosable(
        tester,
        onRunCommand: (command) => command.name == 'get-tab-close-info'
            ? Future.value({'ok': true, 'processNames': <String>[]})
            : pending.future,
      );

      await tester.tap(closeButton('%19'));
      await tester.pump();
      await tester.pump();
      await tester.ensureVisible(
        find.bySemanticsIdentifier('terminal-window-@11'),
      );
      await tester.pump();
      await tester.tap(find.bySemanticsIdentifier('terminal-window-@11'));
      await tester.pump();
      expect(selectedPaneId(tester), '%21');

      pending.complete(closedResult(['%20', '%21']));
      await tester.pumpAndSettle();

      expect(selectedPaneId(tester), '%21');
      expect(closeButton('%19'), findsNothing);
    });

    testWidgets('닫는 동안 추가 버튼은 추가 중으로 보이지 않고 대상 탭에 닫는 중을 보인다', (tester) async {
      final pending = Completer<Map<String, dynamic>>();
      await pumpClosable(
        tester,
        onRunCommand: (command) => command.name == 'get-tab-close-info'
            ? Future.value({'ok': true, 'processNames': <String>[]})
            : pending.future,
      );

      await tester.tap(closeButton('%19'));
      await tester.pump();
      await tester.pump();

      expect(find.byTooltip('터미널 추가 중…'), findsNothing);
      expect(find.text('닫는 중…'), findsOneWidget);

      pending.complete(closedResult(['%20', '%21']));
      await tester.pumpAndSettle();
    });

    testWidgets('프로세스를 확인하는 동안 다시 눌러도 확인은 한 번만 하고 닫기 확인 중을 보인다', (
      tester,
    ) async {
      final pendingInfo = Completer<Map<String, dynamic>>();
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) => command.name == 'get-tab-close-info'
            ? pendingInfo.future
            : Future.value(closedResult(['%20', '%21'])),
      );

      await tester.tap(closeButton('%19'));
      await tester.pump();
      expect(find.text('닫기 확인 중…'), findsOneWidget);

      await tester.tap(closeButton('%19'), warnIfMissed: false);
      await tester.tap(closeButton('%20'), warnIfMissed: false);
      await tester.pump();

      expect(
        client.commandCalls.where(
          (command) => command.name == 'get-tab-close-info',
        ),
        hasLength(1),
      );

      pendingInfo.complete({'ok': true, 'processNames': <String>[]});
      await tester.pumpAndSettle();
    });

    testWidgets('닫는 중 반복해 눌러도 닫기 명령은 한 번만 나간다', (tester) async {
      final pending = Completer<Map<String, dynamic>>();
      final client = await pumpClosable(
        tester,
        onRunCommand: (command) => command.name == 'get-tab-close-info'
            ? Future.value({'ok': true, 'processNames': <String>[]})
            : pending.future,
      );

      await tester.tap(closeButton('%19'));
      await tester.pump();
      await tester.pump();
      await tester.tap(closeButton('%20'));
      await tester.pump();
      pending.complete(closedResult(['%20', '%21']));
      await tester.pumpAndSettle();

      expect(
        client.commandCalls.where((command) => command.name == 'close-tab'),
        hasLength(1),
      );
    });
  });
}

class _HeldDeletionClient extends FakeDesktopClient {
  _HeldDeletionClient({required super.surfaces, required this.pending});

  final Completer<Map<String, dynamic>> pending;

  @override
  Future<Map<String, dynamic>> runCommand(
    DesktopConnection connection,
    DesktopCommand command, {
    Duration? timeout,
  }) => command.name == 'delete-task'
      ? pending.future
      : super.runCommand(connection, command, timeout: timeout);
}

/// 상태 이동과 세션 변경 응답을 붙잡아 두는 client. 응답 전에 시트를 닫는 경로를 재현한다
class _HeldMutationClient extends FakeDesktopClient {
  _HeldMutationClient({
    required super.surfaces,
    this.pendingStatus,
    this.pendingSessionTypeChange,
  });

  final Completer<void>? pendingStatus;
  final Completer<void>? pendingSessionTypeChange;

  @override
  Future<void> updateTaskStatus(
    DesktopConnection connection,
    String taskId,
    TaskStatus status,
  ) async {
    await super.updateTaskStatus(connection, taskId, status);
    await pendingStatus?.future;
  }

  @override
  Future<void> changeTaskSessionType(
    DesktopConnection connection,
    String taskId, {
    required SessionType sessionType,
    required bool shouldCloseExistingSession,
  }) async {
    await super.changeTaskSessionType(
      connection,
      taskId,
      sessionType: sessionType,
      shouldCloseExistingSession: shouldCloseExistingSession,
    );
    await pendingSessionTypeChange?.future;
  }
}

/// 모든 pane에서 에이전트 CLI가 돌고 있다고 답한다. 그래야 터미널 위에 채팅 전환 버튼이 보인다
class _AgentPaneClient extends FakeDesktopClient {
  _AgentPaneClient({required super.surfaces, this.targetToken});
  final String? targetToken;

  @override
  Future<PaneChatSnapshot> fetchPaneChat(
    DesktopConnection connection,
    PaneChatTarget target, {
    bool includeScreen = true,
  }) async => PaneChatSnapshot(
    taskId: target.taskId,
    paneId: target.paneId,
    provider: 'claude',
    targetToken: targetToken,
    canSend: false,
    inputState: PaneChatInputState.unknown,
    screen: '',
    reason: null,
    transcript: const PaneChatTranscript(available: false, messages: []),
    modelPickerSupported: false,
  );
}
