import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/app_colors.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_socket_events.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/chat_tabs/application/chat_tabs_controller.dart';
import 'package:kanvibe_mobile/src/features/chat_tabs/domain/chat_agent_settings.dart';
import 'package:kanvibe_mobile/src/features/chat_tabs/domain/chat_tab.dart';
import 'package:kanvibe_mobile/src/features/chat_tabs/presentation/chat_tab_view.dart';
import 'package:kanvibe_mobile/src/features/task_detail/domain/mirror_pane.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/pane_terminal_view.dart';

import '../../../support/fake_desktop.dart';

const _connectionId = '127.0.0.1:9736';

/// 데스크탑의 채팅 탭 레지스트리를 흉내 낸다. 받은 요청을 남기고, 탭과 대화를 메모리에 둔다
class _ChatDesktop {
  final requests = <String>[];
  final bodies = <Map<String, dynamic>?>[];
  final tabs = <Map<String, dynamic>>[];
  var defaultProvider = 'claude';
  var isWorking = false;

  /// 대화 조회가 걸리는 시간. 실제 기기처럼 응답이 한 프레임보다 늦게 오게 할 때 쓴다
  var chatReadDelay = Duration.zero;
  Map<String, dynamic>? approval;
  final messages = <Map<String, dynamic>>[];
  var agentSettings = <String, dynamic>{
    'model': null,
    'effort': null,
    'mode': null,
    'isFast': false,
    'isUltracode': false,
  };
  var _nextId = 1;

  /// 데스크탑 `agent_settings_json`과 같은 모양. Claude 모델 둘과 Codex 모델 하나만 둔다
  Map<String, dynamic> _agentSettingsJson(Map<String, dynamic> tab) => {
    'success': true,
    'provider': tab['provider'],
    'settings': agentSettings,
    'canChangeProvider': tab['conversationId'] == null,
    'catalogs': [
      {
        'provider': 'claude',
        'models': [
          {
            'id': 'opus',
            'label': 'Opus',
            'description': 'Most capable for complex work',
            'effortLevels': [
              {'id': 'low', 'label': 'Low'},
              {'id': 'high', 'label': 'High'},
              {'id': 'max', 'label': 'Max'},
            ],
            'defaultEffort': null,
            'supportsFast': true,
            'supportsUltracode': true,
          },
          {
            'id': 'haiku',
            'label': 'Haiku',
            'description': 'Fastest for quick answers',
            'effortLevels': [
              {'id': 'low', 'label': 'Low'},
            ],
            'defaultEffort': null,
            'supportsFast': false,
            'supportsUltracode': true,
          },
        ],
        'modes': [
          {
            'id': 'default',
            'label': 'Always ask',
            'description': 'Ask before tools',
            'isDangerous': false,
          },
          {
            'id': 'bypassPermissions',
            'label': 'Bypass',
            'description': 'Skip all permission prompts',
            'isDangerous': true,
          },
        ],
      },
      {
        'provider': 'codex',
        'models': [
          {
            'id': 'gpt-6.2-sol',
            'label': 'GPT-6.2-Sol',
            'description': 'Fast, go-to model',
            'effortLevels': [
              {'id': 'medium', 'label': 'Medium'},
            ],
            'defaultEffort': 'medium',
            'supportsFast': false,
            'supportsUltracode': false,
          },
        ],
        'modes': [
          {
            'id': 'auto',
            'label': 'Default permissions',
            'description': 'Ask before risky actions',
            'isDangerous': false,
          },
        ],
      },
    ],
  };

  Map<String, dynamic> _tabJson(Map<String, dynamic> tab) => {
    ...tab,
    'isWorking': isWorking,
  };

  Future<Map<String, dynamic>> handle(
    String method,
    List<String> segments,
    Map<String, String>? query,
    Map<String, dynamic>? body,
  ) async {
    final path = segments.join('/');
    if (method == 'GET' && path == 'settings') {
      return {
        'settings': {'doneAlertDismissed': true},
      };
    }
    if (segments.length < 3 || segments[2] != 'chat-tabs') {
      return {'success': true};
    }
    requests.add('$method $path');
    bodies.add(body);
    final taskId = segments[1];
    if (segments.length == 3) {
      if (method == 'POST') {
        final tab = {
          'id': 'chat-${_nextId++}',
          'taskId': taskId,
          'provider': defaultProvider,
          'title': '',
          'conversationId': null,
        };
        tabs.add(tab);
        return {'success': true, 'tab': _tabJson(tab)};
      }
      return {
        'success': true,
        'tabs': [for (final tab in tabs) _tabJson(tab)],
        'defaultProvider': defaultProvider,
      };
    }
    final tab = tabs.firstWhere((entry) => entry['id'] == segments[3]);
    if (segments.length == 5 && segments[4] == 'agent-settings') {
      if (method == 'PUT') agentSettings = {...body!};
      return _agentSettingsJson(tab);
    }
    if (segments.length == 5) {
      switch (segments[4]) {
        case 'prompt':
          messages.insert(0, {'role': 'user', 'fullText': body!['text']});
          tab['title'] = body['text'];
          isWorking = true;
        case 'approval':
          approval = null;
        case 'interrupt':
          isWorking = false;
      }
      return {'success': true};
    }
    if (method == 'GET' && chatReadDelay > Duration.zero) {
      await Future<void>.delayed(chatReadDelay);
    }
    switch (method) {
      case 'PATCH':
        tab['provider'] = body!['provider'];
        return {'success': true, 'tab': _tabJson(tab)};
      case 'DELETE':
        tabs.remove(tab);
        return {'success': true};
    }
    return {
      'success': true,
      'chat': {
        'tab': _tabJson(tab),
        'isWorking': isWorking,
        'conversationId': tab['conversationId'],
        'error': null,
        'messages': messages,
        'approval': approval,
      },
    };
  }
}

FakeDesktopClient _clientFor(_ChatDesktop desktop, {TaskSurfaces? surfaces}) =>
    FakeDesktopClient(surfaces: surfaces)..onJsonRequest = desktop.handle;

ProviderContainer _containerFor(FakeDesktopClient client) {
  final container = ProviderContainer(
    overrides: [
      desktopClientProvider.overrideWithValue(client),
      connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
    ],
  );
  addTearDown(container.dispose);
  return container;
}

/// 화면을 내리면 provider도 함께 버려 조회 타이머가 남지 않도록 화면이 범위를 갖는다
Future<void> _pumpView(
  WidgetTester tester,
  FakeDesktopClient client,
  ChatTab tab,
) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        desktopClientProvider.overrideWithValue(client),
        connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
      ],
      child: MaterialApp(
        theme: buildAppTheme(),
        home: Scaffold(body: ChatTabView(tab: tab)),
      ),
    ),
  );
  await tester.pump();
  await tester.pump();
}

const _surfaces = TaskSurfaces(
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
  canResize: true,
);

const _surfacesWithSecondWindow = TaskSurfaces(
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
    MirrorTab(
      id: '@11',
      name: 'zsh',
      panes: [
        MirrorPane(
          id: '%20',
          tabId: '@11',
          tabName: 'zsh',
          command: 'zsh',
          left: 0,
          top: 0,
          width: 80,
          height: 24,
        ),
      ],
    ),
  ],
  canResize: true,
);

const _task = BoardTask(
  id: 'task-1',
  title: '모바일 클라이언트',
  status: TaskStatus.progress,
  branchName: 'feat/kanvibe-mobile',
  baseBranch: 'dev',
  projectName: 'kanvibe-repo',
);

void main() {
  group('채팅 탭 줄', () {
    test('데스크탑과 같은 탭을 읽고, 만들기·CLI 바꾸기·닫기를 같은 레지스트리에 보낸다', () async {
      final desktop = _ChatDesktop()..defaultProvider = 'codex';
      final container = _containerFor(_clientFor(desktop));
      final provider = chatTabsProvider('task-1');
      final subscription = container.listen(provider, (_, _) {});
      addTearDown(subscription.close);

      final empty = await container.read(provider.future);
      expect(empty.isSupported, isTrue);
      expect(empty.tabs, isEmpty);

      final created = await container.read(provider.notifier).create();
      expect(
        created.provider,
        ChatTabProvider.codex,
        reason: '마지막으로 쓴 CLI로 연다',
      );
      expect(created.isDraft, isTrue);
      expect(container.read(provider).value!.tabs.single.id, created.id);

      await container
          .read(provider.notifier)
          .setProvider(created.id, ChatTabProvider.claude);
      expect(
        container.read(provider).value!.tabs.single.provider,
        ChatTabProvider.claude,
      );
      expect(desktop.bodies[2], {'provider': 'claude'});

      await container.read(provider.notifier).close(created.id);
      expect(container.read(provider).value!.tabs, isEmpty);
      expect(desktop.requests, [
        'GET tasks/task-1/chat-tabs',
        'POST tasks/task-1/chat-tabs',
        'PATCH tasks/task-1/chat-tabs/${created.id}',
        'DELETE tasks/task-1/chat-tabs/${created.id}',
      ]);
    });

    test('채팅 탭을 모르는 데스크탑이면 탭 줄을 숨기고 다시 묻지 않는다', () async {
      final client = FakeDesktopClient();
      final container = _containerFor(client);
      final provider = chatTabsProvider('task-1');
      final subscription = container.listen(provider, (_, _) {});
      addTearDown(subscription.close);

      final list = await container.read(provider.future);
      expect(list.isSupported, isFalse);
      expect(client.chatTabSubscriptionCalls, isEmpty);
    });

    test('데스크탑이 변화를 밀어 주면 그 작업의 탭 줄을 바로 다시 읽는다', () async {
      final desktop = _ChatDesktop();
      final client = _clientFor(desktop)..supportsChatTabSubscription = true;
      final container = _containerFor(client);
      final provider = chatTabsProvider('task-1');
      final subscription = container.listen(provider, (_, _) {});
      addTearDown(subscription.close);
      await container.read(provider.future);
      await Future<void>.delayed(Duration.zero);
      expect(client.chatTabSubscriptionCalls.single.fields['taskIds'], [
        'task-1',
      ]);

      // 데스크탑 창에서 새 채팅을 만들었다
      desktop.tabs.add({
        'id': 'desktop-tab',
        'taskId': 'task-1',
        'provider': 'claude',
        'title': '',
        'conversationId': null,
      });
      container.read(desktopSocketEventsProvider).add(_connectionId, {
        'type': 'chat-tabs-changed',
        'taskId': 'task-1',
      });
      await Future<void>.delayed(const Duration(milliseconds: 50));
      expect(container.read(provider).value!.tabs.single.id, 'desktop-tab');
    });
  });

  group('채팅 탭 대화', () {
    const draft = ChatTab(
      id: 'chat-1',
      taskId: 'task-1',
      provider: ChatTabProvider.claude,
      title: '',
    );

    Future<_ChatDesktop> openDraft(WidgetTester tester) async {
      final desktop = _ChatDesktop()
        ..tabs.add({
          'id': 'chat-1',
          'taskId': 'task-1',
          'provider': 'claude',
          'title': '',
          'conversationId': null,
        });
      await _pumpView(tester, _clientFor(desktop), draft);
      return desktop;
    }

    testWidgets('첫 메시지 전에는 CLI를 고를 수 있고, 보내면 데스크탑 CLI로 전달한다', (tester) async {
      final desktop = await openDraft(tester);
      expect(find.bySemanticsIdentifier('chat-tab-provider-claude'), findsOne);
      // 선택된 칩에 체크 표시가 그려지면 CLI 색 점을 덮는다
      expect(
        tester
            .widgetList<ChoiceChip>(find.byType(ChoiceChip))
            .every((chip) => chip.showCheckmark == false),
        isTrue,
      );
      expect(find.text('Claude에게 첫 메시지를 보내 대화를 시작하세요.'), findsOne);

      await tester.enterText(find.byType(TextField), 'ls 실행해');
      await tester.pump();
      await tester.tap(find.bySemanticsIdentifier('chat-tab-send'));
      await tester.pump();
      await tester.pump();

      expect(
        desktop.requests,
        contains('POST tasks/task-1/chat-tabs/chat-1/prompt'),
      );
      expect(
        desktop.bodies[desktop.requests.indexOf(
          'POST tasks/task-1/chat-tabs/chat-1/prompt',
        )],
        {'text': 'ls 실행해'},
      );
      expect(find.text('ls 실행해'), findsOne);
      // 응답 중에는 보내기 대신 중단을 보인다
      expect(find.bySemanticsIdentifier('chat-tab-interrupt'), findsOne);
      await tester.tap(find.bySemanticsIdentifier('chat-tab-interrupt'));
      await tester.pump();
      await tester.pump();
      expect(
        desktop.requests,
        contains('POST tasks/task-1/chat-tabs/chat-1/interrupt'),
      );
      await tester.pumpWidget(const SizedBox.shrink());
    });

    /// 변화를 밀어 주는 데스크탑에 첫 메시지를 보낸 뒤, 데스크탑 쪽 답이 끝난 상태로 바꿔 둔다
    Future<ProviderContainer> sendOnLiveDesktop(WidgetTester tester) async {
      final desktop = _ChatDesktop()
        ..tabs.add({
          'id': 'chat-1',
          'taskId': 'task-1',
          'provider': 'claude',
          'title': '',
          'conversationId': null,
        });
      final client = _clientFor(desktop)..supportsChatTabSubscription = true;
      await _pumpView(tester, client, draft);
      await tester.enterText(find.byType(TextField), 'ping');
      await tester.pump();
      await tester.tap(find.bySemanticsIdentifier('chat-tab-send'));
      await tester.pump();
      await tester.pump();
      expect(client.chatTabSubscriptionCalls, isNotEmpty);
      expect(find.byKey(const ValueKey('chat-tab-working')), findsOne);
      desktop
        ..messages.insert(0, {'role': 'assistant', 'fullText': 'pong'})
        ..isWorking = false;
      return ProviderScope.containerOf(
        tester.element(find.byType(ChatTabView)),
      );
    }

    testWidgets('데스크탑이 채팅 탭 변화를 밀어 주면 열린 대화가 답을 바로 보인다', (tester) async {
      final container = await sendOnLiveDesktop(tester);

      container.read(desktopSocketEventsProvider).add(_connectionId, {
        'type': 'chat-tabs-changed',
        'taskId': 'task-1',
      });
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pump();

      expect(find.text('pong'), findsOne);
      expect(find.byKey(const ValueKey('chat-tab-working')), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('push 구독이 살아 있어도 답을 기다리는 동안에는 가끔 다시 읽어 멈춰 있지 않는다', (
      tester,
    ) async {
      await sendOnLiveDesktop(tester);

      // push를 하나도 받지 못한 채 시간이 흐른다
      await tester.pump(const Duration(seconds: 6));
      await tester.pump();

      expect(find.text('pong'), findsOne);
      expect(find.byKey(const ValueKey('chat-tab-working')), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('대화를 다시 읽는 동안에도 가진 대화를 그대로 두고 불러오는 표시로 바꾸지 않는다', (
      tester,
    ) async {
      final desktop = _ChatDesktop()
        ..tabs.add({
          'id': 'chat-1',
          'taskId': 'task-1',
          'provider': 'claude',
          'title': 'ping',
          'conversationId': 'conversation-1',
        })
        ..messages.addAll([
          {'role': 'assistant', 'fullText': 'pong'},
          {'role': 'user', 'fullText': 'ping'},
        ]);
      await _pumpView(
        tester,
        _clientFor(desktop),
        const ChatTab(
          id: 'chat-1',
          taskId: 'task-1',
          provider: ChatTabProvider.claude,
          title: 'ping',
          conversationId: 'conversation-1',
        ),
      );
      expect(find.text('pong'), findsOne);

      // 연결 정보가 다시 읽혀 대화도 다시 읽는다. 응답은 몇 프레임 뒤에 온다
      desktop.chatReadDelay = const Duration(milliseconds: 100);
      ProviderScope.containerOf(tester.element(find.byType(ChatTabView)))
          .invalidate(connectionControllerProvider);
      final spinnerFrames = <int>[];
      for (var frame = 0; frame < 20; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
        if (find.byType(CircularProgressIndicator).evaluate().isNotEmpty) {
          spinnerFrames.add(frame);
        }
      }

      expect(spinnerFrames, isEmpty);
      expect(find.text('pong'), findsOne);
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('설정 시트에서 고른 모드·사고 강도·Fast와 다른 CLI의 모델을 데스크탑에 보낸다', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(1080, 2400);
      tester.view.devicePixelRatio = 2.5;
      addTearDown(tester.view.reset);
      final desktop = _ChatDesktop()
        ..tabs.add({
          'id': 'chat-1',
          'taskId': 'task-1',
          'provider': 'claude',
          'title': '',
          'conversationId': null,
        });
      const tab = ChatTab(
        id: 'chat-1',
        taskId: 'task-1',
        provider: ChatTabProvider.claude,
        title: '',
        agentSettings: ChatAgentSettings(),
      );
      await _pumpView(tester, _clientFor(desktop), tab);
      String lastSettingsBody(String key) {
        final index = desktop.requests.lastIndexOf(
          'PUT tasks/task-1/chat-tabs/chat-1/agent-settings',
        );
        expect(index, isNot(-1));
        return '${desktop.bodies[index]![key]}';
      }

      await tester.tap(find.bySemanticsIdentifier('chat-tab-agent-settings'));
      await tester.pumpAndSettle();
      expect(find.text('에이전트 설정'), findsOne);
      expect(
        find.descendant(
          of: find.bySemanticsIdentifier('chat-agent-model-row'),
          matching: find.text('기본 모델'),
        ),
        findsOne,
      );
      // 위험한 모드는 경고 색으로 구분한다
      final bypass = tester.widget<Text>(find.text('Bypass'));
      expect(bypass.style?.color, AppPalette.dark.warningText);

      await tester.tap(find.text('Bypass'));
      await tester.pumpAndSettle();
      expect(lastSettingsBody('mode'), 'bypassPermissions');

      await tester.tap(find.text('Fast'));
      await tester.pumpAndSettle();
      expect(lastSettingsBody('isFast'), 'true');

      // 사고 막대의 맨 오른쪽 끝을 누르면 Max다
      final track = tester.getRect(
        find.byKey(const ValueKey('chat-agent-effort-track')),
      );
      await tester.tapAt(Offset(track.right - 4, track.center.dy));
      await tester.pumpAndSettle();
      expect(lastSettingsBody('effort'), 'max');
      expect(find.text('Max'), findsWidgets);

      // 첫 메시지 전에는 다른 CLI의 모델을 고르면 CLI부터 바꾸고 그 모델만 남긴다
      await tester.tap(find.bySemanticsIdentifier('chat-agent-model-row'));
      await tester.pumpAndSettle();
      expect(find.bySemanticsIdentifier('chat-agent-provider-codex'), findsOne);
      await tester.enterText(
        find.bySemanticsIdentifier('chat-agent-model-search'),
        'sol',
      );
      await tester.pumpAndSettle();
      expect(find.text('Opus'), findsNothing);
      await tester.tap(find.text('GPT-6.2-Sol'));
      await tester.pumpAndSettle();
      expect(desktop.requests, contains('PATCH tasks/task-1/chat-tabs/chat-1'));
      expect(desktop.tabs.single['provider'], 'codex');
      expect(lastSettingsBody('model'), 'gpt-6.2-sol');
      expect(lastSettingsBody('mode'), 'null');
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('설정을 모르는 데스크탑의 탭에는 설정 버튼이 없다', (tester) async {
      await openDraft(tester);
      expect(
        find.bySemanticsIdentifier('chat-tab-agent-settings'),
        findsNothing,
      );
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('허용 요청은 허용·거절 카드로 보이고 고른 답을 데스크탑에 보낸다', (tester) async {
      final desktop = _ChatDesktop()
        ..isWorking = true
        ..approval = {
          'id': '90',
          'kind': 'permission',
          'title': '명령을 실행할까요?',
          'detail': 'rm -rf build',
        }
        ..tabs.add({
          'id': 'chat-1',
          'taskId': 'task-1',
          'provider': 'codex',
          'title': '정리해줘',
          'conversationId': 'thread-1',
        });
      await _pumpView(
        tester,
        _clientFor(desktop),
        const ChatTab(
          id: 'chat-1',
          taskId: 'task-1',
          provider: ChatTabProvider.codex,
          title: '정리해줘',
          conversationId: 'thread-1',
        ),
      );
      expect(find.text('명령을 실행할까요?'), findsOne);
      expect(find.text('rm -rf build'), findsOne);
      expect(
        find.bySemanticsIdentifier('chat-tab-provider-codex'),
        findsNothing,
        reason: '대화를 시작한 탭은 CLI를 바꿀 수 없다',
      );

      await tester.tap(find.bySemanticsIdentifier('chat-tab-allow'));
      await tester.pump();
      await tester.pump();
      final index = desktop.requests.indexOf(
        'POST tasks/task-1/chat-tabs/chat-1/approval',
      );
      expect(desktop.bodies[index], {'approvalId': '90', 'decision': 'allow'});
      expect(find.bySemanticsIdentifier('chat-tab-approval'), findsNothing);
      await tester.pumpWidget(const SizedBox.shrink());
    });
  });

  group('작업 상세의 채팅 탭', () {
    Future<_ChatDesktop> pumpDetail(WidgetTester tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final desktop = _ChatDesktop();
      final client = _clientFor(desktop, surfaces: _surfaces);
      await tester.pumpWidget(
        wrapWithApp(
          const TaskDetailScreen(task: _task),
          client: client,
          size: phoneSize,
        ),
      );
      await tester.pumpAndSettle();
      return desktop;
    }

    testWidgets('+로 새 채팅을 만들면 터미널 탭 뒤에 보이고 닫기는 확인을 받는다', (tester) async {
      final desktop = await pumpDetail(tester);

      await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
      await tester.pumpAndSettle();
      expect(find.bySemanticsIdentifier('new-tab-shell'), findsOne);
      await tester.tap(find.bySemanticsIdentifier('new-tab-chat'));
      await tester.pump();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));

      expect(desktop.requests, contains('POST tasks/task-1/chat-tabs'));
      expect(find.bySemanticsIdentifier('chat-tab-chat-1'), findsOne);
      expect(find.text('새 채팅'), findsWidgets);
      expect(find.byType(ChatTabView), findsOne);
      expect(
        find.bySemanticsIdentifier('terminal-tab-%19'),
        findsNothing,
        reason: '채팅을 보는 동안 pane 줄을 숨긴다',
      );
      expect(find.byType(PaneTerminalView), findsNothing);
      expect(
        find.byType(PaneTerminalView, skipOffstage: false),
        findsOne,
        reason: '채팅을 보는 동안 터미널은 숨긴 채 남긴다',
      );

      await tester.tap(find.bySemanticsIdentifier('close-chat-tab-chat-1'));
      await tester.pumpAndSettle();
      expect(find.text('채팅 탭을 닫을까요?'), findsOne);
      await tester.tap(find.widgetWithText(TextButton, '닫기'));
      await tester.pumpAndSettle();

      expect(
        desktop.requests,
        contains('DELETE tasks/task-1/chat-tabs/chat-1'),
      );
      expect(find.bySemanticsIdentifier('chat-tab-chat-1'), findsNothing);
      expect(find.byType(ChatTabView), findsNothing);
      expect(find.byType(PaneTerminalView), findsOne);
      expect(find.bySemanticsIdentifier('terminal-tab-%19'), findsOne);
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('새 채팅을 만들면 빈 대화가 한 번 보이고 그 뒤로 불러오는 표시로 바뀌지 않는다', (
      tester,
    ) async {
      final desktop = await pumpDetail(tester);
      final bodySpinner = find.descendant(
        of: find.byType(ChatTabView),
        matching: find.byType(CircularProgressIndicator),
      );
      final emptyConversation = find.text('Claude에게 첫 메시지를 보내 대화를 시작하세요.');

      await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
      await tester.pumpAndSettle();
      await tester.tap(find.bySemanticsIdentifier('new-tab-chat'));
      final frames = <String>[];
      Future<void> recordFrames() async {
        for (var frame = 0; frame < 40; frame++) {
          await tester.pump(const Duration(milliseconds: 16));
          if (find.byType(ChatTabView).evaluate().isEmpty) continue;
          frames.add(
            bodySpinner.evaluate().isNotEmpty
                ? 'spinner'
                : emptyConversation.evaluate().isNotEmpty
                ? 'empty'
                : 'other',
          );
        }
      }

      await recordFrames();
      // 연결 정보가 다시 읽혀 대화도 다시 읽는다
      ProviderScope.containerOf(tester.element(find.byType(ChatTabView)))
          .invalidate(connectionControllerProvider);
      await recordFrames();

      expect(desktop.requests, contains('POST tasks/task-1/chat-tabs'));
      expect(
        frames,
        everyElement('empty'),
        reason: '새 탭은 만든 응답으로 빈 대화를 바로 그리고, 다시 읽는 동안에도 본문을 지운 채 돌지 않는다',
      );
      expect(frames, isNotEmpty);
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('탭을 골라도 다 보이는 탭은 움직이지 않고, 가려진 탭만 다 보일 만큼 끌어온다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final desktop = _ChatDesktop();
      for (var index = 1; index <= 10; index++) {
        desktop.tabs.add({
          'id': 'chat-$index',
          'taskId': 'task-1',
          'provider': 'claude',
          'title': '질문 $index번',
          'conversationId': 'conversation-$index',
        });
      }
      await tester.pumpWidget(
        wrapWithApp(
          const TaskDetailScreen(task: _task),
          client: _clientFor(desktop, surfaces: _surfaces),
          size: phoneSize,
        ),
      );
      await tester.pumpAndSettle();
      final strip = find.descendant(
        of: find.byKey(const ValueKey('terminal-window-strip')),
        matching: find.byType(Scrollable),
      );
      final viewport = tester.getRect(strip);
      ScrollPosition position() =>
          tester.state<ScrollableState>(strip).position;
      Rect tabRect(String id) =>
          tester.getRect(find.bySemanticsIdentifier('chat-tab-$id'));
      bool isFullyVisible(Rect rect) =>
          rect.left >= viewport.left - 0.5 &&
          rect.right <= viewport.right + 0.5;

      // 폰은 탭과 pane을 한 줄에 두어 채팅 탭이 지금 탭의 pane 칩 뒤에서 시작한다. 사용자처럼 채팅 탭까지 민다
      position().jumpTo(
        position().pixels + tabRect('chat-1').left - viewport.left,
      );
      await tester.pump();

      // 지금 다 보이는 탭 가운데 가장 오른쪽 탭
      final visibleIds = [
        for (var index = 1; index <= 10; index++)
          if (isFullyVisible(tabRect('chat-$index'))) 'chat-$index',
      ];
      expect(visibleIds, isNotEmpty);
      final before = position().pixels;
      await tester.tap(
        find.bySemanticsIdentifier('chat-tab-${visibleIds.last}'),
      );
      await tester.pumpAndSettle();
      expect(
        position().pixels,
        before,
        reason: '다 보이는 탭을 고르면 탭 줄이 움직이지 않아 손가락 아래 탭이 그대로다',
      );

      // 줄을 밀어 다음 탭이 오른쪽 경계에 걸려 잘리게 둔다
      final nextIndex =
          int.parse(visibleIds.last.substring('chat-'.length)) + 1;
      position().jumpTo(
        position().pixels +
            tabRect('chat-$nextIndex').left -
            (viewport.right - 40),
      );
      await tester.pump();
      expect(isFullyVisible(tabRect('chat-$nextIndex')), isFalse);
      final clipped = tabRect('chat-$nextIndex');
      await tester.tapAt(
        Offset((clipped.left + viewport.right) / 2, clipped.center.dy),
      );
      await tester.pumpAndSettle();
      expect(isFullyVisible(tabRect('chat-$nextIndex')), isTrue);
      expect(
        tabRect('chat-$nextIndex').right,
        moreOrLessEquals(viewport.right, epsilon: 1),
        reason: '가운데로 끌어오지 않고 끝에 맞춘다',
      );
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('채팅 탭을 보는 중에 +로 셸 탭을 만들면 새 터미널로 돌아간다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final desktop = _ChatDesktop();
      final client = FakeDesktopClient(
        surfaces: _surfaces,
        onCreateTerminalTab: () async =>
            (surfaces: _surfacesWithSecondWindow, paneId: '%20'),
      )..onJsonRequest = desktop.handle;
      await tester.pumpWidget(
        wrapWithApp(
          const TaskDetailScreen(task: _task),
          client: client,
          size: phoneSize,
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
      await tester.pumpAndSettle();
      await tester.tap(find.bySemanticsIdentifier('new-tab-chat'));
      await tester.pumpAndSettle();
      expect(find.byType(ChatTabView), findsOne);

      await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
      await tester.pumpAndSettle();
      await tester.tap(find.bySemanticsIdentifier('new-tab-shell'));
      await tester.pumpAndSettle();

      expect(client.createdTabCalls, hasLength(1));
      expect(
        find.byType(ChatTabView),
        findsNothing,
        reason: '새 셸 탭을 고르므로 채팅 화면을 내린다',
      );
      expect(find.byType(PaneTerminalView), findsOne);
      expect(find.bySemanticsIdentifier('terminal-tab-%20'), findsOne);
      expect(
        find.bySemanticsIdentifier('chat-tab-chat-1'),
        findsOne,
        reason: '채팅 탭은 닫지 않고 그대로 둔다',
      );
      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('채팅 탭을 모르는 데스크탑에서는 +가 바로 셸 탭을 만든다', (tester) async {
      await tester.binding.setSurfaceSize(phoneSize);
      final client = FakeDesktopClient(
        surfaces: _surfaces,
        onCreateTerminalTab: () async => (surfaces: _surfaces, paneId: '%19'),
      );
      await tester.pumpWidget(
        wrapWithApp(
          const TaskDetailScreen(task: _task),
          client: client,
          size: phoneSize,
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.bySemanticsIdentifier('create-terminal-tab'));
      await tester.pumpAndSettle();
      expect(find.bySemanticsIdentifier('new-tab-chat'), findsNothing);
      expect(client.createdTabCalls, hasLength(1));
    });
  });
}
