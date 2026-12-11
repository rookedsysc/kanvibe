import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:kanvibe_mobile/src/common/constants/app_theme.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_command.dart';
import 'package:kanvibe_mobile/src/features/project_registry/data/project_scan_result.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_history.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/task_file.dart';
import 'package:kanvibe_mobile/src/features/pane_chat/domain/pane_chat.dart';
import 'package:kanvibe_mobile/src/features/connection/data/connection_store.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';
import 'package:kanvibe_mobile/src/features/notifications/domain/inbox_notification.dart';
import 'package:kanvibe_mobile/src/features/notifications/domain/notification_settings.dart';
import 'package:kanvibe_mobile/src/features/task_detail/domain/mirror_pane.dart';
import 'package:kanvibe_mobile/src/features/task_create/domain/session_type.dart';

/// 이미 연결된 상태를 흉내 낸다. 화면 검증은 페어링 이후만 다루므로 저장소에 연결이 하나 들어 있다.
///
/// 실제 저장소처럼 값을 들고 있는 이유는, 토큰이 거절됐을 때 기기에서 지워지는지도 봐야 하기 때문이다.
class FakeConnectionStore implements ConnectionStore {
  FakeConnectionStore({SavedConnections? initial})
    : _registry =
          initial ??
          const SavedConnections(
            connections: [
              DesktopConnection(
                host: '127.0.0.1',
                port: 9736,
                token: 'test-token',
              ),
            ],
            activeId: '127.0.0.1:9736',
          );

  SavedConnections _registry;

  @override
  Future<SavedConnections> readRegistry() async => _registry;

  @override
  Future<void> writeRegistry(SavedConnections registry) async =>
      _registry = registry;
}

/// 데스크탑 대신 미리 정한 값을 돌려준다.
///
/// 실제 소켓을 열지 않으므로 pane 출력은 테스트가 직접 흘려보낼 수 있다.
class FakeDesktopClient implements DesktopClient {
  Map<String, List<String>> directoriesByPath = {
    '~': ['Documents'],
    '~/Documents': [],
  };
  Object? directoryError;
  Object? scanError;
  ProjectScanResult scanResult = const ProjectScanResult(
    registered: ['new-project'],
  );
  final scannedPaths = <String>[];

  @override
  Future<List<String>> fetchProjectDirectories(
    DesktopConnection connection,
    String path,
  ) async {
    if (directoryError != null) throw directoryError!;
    return directoriesByPath[path] ?? [];
  }

  @override
  Future<ProjectScanResult> scanProjects(
    DesktopConnection connection,
    String rootPath,
  ) async {
    scannedPaths.add(rootPath);
    if (scanError != null) throw scanError!;
    return scanResult;
  }

  NotificationSettings notificationSettings = NotificationSettings(
    isEnabled: true,
    enabledStatuses: ['progress', 'pending', 'review'],
  );
  Object? notificationSettingsError;
  final savedNotificationSettings = <NotificationSettings>[];

  @override
  Future<NotificationSettings> fetchNotificationSettings(
    DesktopConnection connection,
  ) async {
    if (notificationSettingsError != null) throw notificationSettingsError!;
    return notificationSettings;
  }

  @override
  Future<NotificationSettings> updateNotificationSettings(
    DesktopConnection connection, {
    required bool isEnabled,
    required Set<String> enabledStatuses,
  }) async {
    if (notificationSettingsError != null) throw notificationSettingsError!;
    notificationSettings = NotificationSettings(
      isEnabled: isEnabled,
      enabledStatuses: enabledStatuses,
    );
    savedNotificationSettings.add(notificationSettings);
    return notificationSettings;
  }

  FakeDesktopClient({
    this.board = const {},
    this.boardsByHost = const {},
    this.tasksById = const {},
    this.boardError,
    this.pairToken,
    this.surfaces,
    this.surfacesError,
    this.onCreateTerminalTab,
    this.onRunTerminalShortcut,
    this.unpairError,
    this.branches = const ['main', 'dev'],
    this.createdTask = const {
      'id': 'task-new',
      'title': 'feat/새-태스크',
      'status': 'todo',
    },
    this.createError,
    this.statusError,
    this.deleteErrors = const [],
    this.failedPeerCount = 0,
  });

  final Map<String, dynamic> board;
  final Map<String, Map<String, dynamic>> boardsByHost;
  final Map<String, Map<String, dynamic>> tasksById;

  /// 테스트가 도중에 바꿔 끼울 수 있다. 첫 조회는 성공하고 새로고침만 실패하는 경우를 흉내낸다
  Object? boardError;

  /// 정해 두면 보드 응답을 이 함수가 끝낼 때까지 붙잡는다
  Future<Map<String, dynamic>> Function()? onFetchBoard;
  final String? pairToken;

  /// 테스트가 도중에 바꿔 끼울 수 있다. 데스크탑이 세션을 바꾼 뒤 다시 받은 pane을 흉내낸다
  TaskSurfaces? surfaces;
  final Object? surfacesError;
  Future<TaskSurfaces> Function()? onFetchSurfaces;
  final surfaceRequests = <({bool minimal, String? tabId})>[];
  final Future<({TaskSurfaces surfaces, String paneId})> Function()?
  onCreateTerminalTab;
  final createdTabCalls = <({String taskId, String connectionId})>[];
  final Object? unpairError;
  final List<String> branches;

  /// 정해 두면 브랜치 목록 응답을 이 함수가 대신한다. 지연이나 실패를 흉내낸다
  Future<List<String>> Function()? onFetchProjectBranches;
  final Map<String, dynamic> createdTask;
  final Object? createError;
  final Object? statusError;

  /// 삭제 요청마다 차례로 던질 오류. 칸이 모자라거나 null이면 그 요청은 성공한다
  final List<Object?> deleteErrors;

  /// 삭제는 됐지만 꺼져 있어 전파받지 못한 다른 데스크탑 수
  final int failedPeerCount;

  /// 데스크탑에 보낸 태스크 초안. 어떤 칸을 실어 보냈는지까지 봐야 데스크탑 생성 창과 같은 요청인지 알 수 있다
  final createCalls = <Map<String, Object?>>[];

  /// 옮겨 달라고 보낸 상태. 누른 버튼이 실제로 그 상태를 보내는지 본다
  final statusCalls = <({String taskId, TaskStatus status})>[];

  /// 소켓으로 보낸 모든 명령. 삭제 말고 탭 닫기 조회·종료까지 순서대로 남는다
  final commandCalls = <DesktopCommand>[];

  /// 삭제가 아닌 명령에 대한 응답. 테스트가 명령마다 값이나 예외를 정한다
  Future<Map<String, dynamic>> Function(DesktopCommand command)? onRunCommand;

  final paneChatSubscriptionCalls = <DesktopCommand>[];

  /// 지정하면 구독을 아는 데스크탑처럼 답한다
  Map<String, dynamic> Function(DesktopCommand command)? onPaneChatSubscription;

  final chatTabSubscriptionCalls = <DesktopCommand>[];

  /// 참이면 채팅 탭 변화 구독을 아는 데스크탑처럼 받아들인다
  bool supportsChatTabSubscription = false;

  /// 데스크탑 앱 설정에 저장된 작업별 pane 채팅 모드. 저장 명령이 여기에 쌓인다
  final paneChatModesByTask = <String, Map<String, bool>>{};

  /// pane 채팅 모드를 읽고 쓰려고 보낸 명령
  final paneChatModeCalls = <DesktopCommand>[];

  /// false이면 pane 채팅 모드 명령을 모르는 구버전 데스크탑처럼 답한다
  bool supportsPaneChatModes = true;

  /// 지워 달라고 보낸 요청. 강제 여부까지 봐야 거절 뒤 강제 삭제로 다시 보냈는지 안다
  final deleteCalls = <({String taskId, bool isForced})>[];
  final removedRegistrationIds = <String>[];

  /// 데스크탑에 끊겠다고 알린 기록. 이미 거절된 토큰으로는 부르지 말아야 해서 호출 여부까지 본다
  final unpairCalls = <DesktopConnection>[];
  final pairCalls = <String>[];

  final openedEvents = <String, StreamController<Map<String, dynamic>>>{};
  final closedEvents = <String>[];
  final eventCloseCodes = <String, int>{};
  final notificationRegistrations = <Map<String, String>>[];
  final notificationUnregistrations = <String>[];
  final fetchedTasks = <String>[];

  /// pane별로 열린 구독. 테스트가 출력을 밀어 넣고 닫힘 여부를 확인한다
  final openedPanes = <String, StreamController<String>>{};
  final closedPanes = <String>[];

  /// pane별 소켓 종료 코드. 서버가 사유를 나눠 보내는 것을 위젯이 읽는지 보려면 테스트가 이 값을 정해야 한다
  final paneCloseCodes = <String, int>{};

  /// pane별로 모바일이 보낸 입력. 어느 pane이 키를 받았는지까지 봐야 입력 대상이 옮겨졌는지 알 수 있다
  final Future<({TaskSurfaces surfaces, String? screen})> Function()?
  onRunTerminalShortcut;
  final shortcutActions = <String>[];

  @override
  Future<({TaskSurfaces surfaces, String? screen})> runTerminalShortcut(
    DesktopConnection connection,
    String taskId,
    String paneId,
    String action,
  ) async {
    shortcutActions.add(action);
    if (onRunTerminalShortcut != null) return onRunTerminalShortcut!();
    return (surfaces: await fetchSurfaces(connection, taskId), screen: null);
  }

  final writtenInput = <String, List<String>>{};
  final resizedPanes = <String, List<({int cols, int rows})>>{};
  final historyRefreshRequests = <String>[];
  final scrolledPanes = <String, List<({bool isUp, int column, int row})>>{};
  int paneStreamOpenCount = 0;

  @override
  Future<void> unpairDevice(DesktopConnection connection) async {
    unpairCalls.add(connection);
    if (unpairError != null) {
      throw unpairError!;
    }
  }

  final boardCalls = <String>[];

  @override
  Future<Map<String, dynamic>> fetchBoard(DesktopConnection connection) async {
    boardCalls.add(connection.id);
    if (boardError != null) {
      throw boardError!;
    }
    if (onFetchBoard != null) {
      return onFetchBoard!();
    }
    return boardsByHost[connection.host] ?? board;
  }

  @override
  Future<Map<String, dynamic>?> fetchTask(
    DesktopConnection connection,
    String taskId,
  ) async {
    fetchedTasks.add(taskId);
    if (boardError != null) throw boardError!;
    if (tasksById.containsKey(taskId)) return tasksById[taskId];
    final currentBoard = boardsByHost[connection.host] ?? board;
    final projects = currentBoard['projects'] as List<dynamic>? ?? const [];
    for (final project in projects.whereType<Map<String, dynamic>>()) {
      final tasks = project['tasks'] as List<dynamic>? ?? const [];
      for (final task in tasks.whereType<Map<String, dynamic>>()) {
        if (task['id'] == taskId) return task;
      }
    }
    return null;
  }

  @override
  Future<List<InboxNotification>> fetchNotifications(
    DesktopConnection connection,
  ) async => const [];

  @override
  Future<InboxNotification> markNotificationRead(
    DesktopConnection connection,
    String id,
  ) async => throw const DesktopRequestException(404);

  @override
  Future<void> markAllNotificationsRead(DesktopConnection connection) async {}

  @override
  Future<void> markTaskNotificationsRead(
    DesktopConnection connection,
    String taskId,
  ) async {}

  @override
  Future<void> registerNotifications(
    DesktopConnection connection, {
    required String pushToken,
    required String platform,
  }) async {
    notificationRegistrations.add({
      'connectionId': connection.id,
      'pushToken': pushToken,
      'platform': platform,
    });
  }

  @override
  Future<void> unregisterNotifications(DesktopConnection connection) async {
    notificationUnregistrations.add(connection.id);
  }

  @override
  DesktopEventStream openEventStream(DesktopConnection connection) {
    final controller = StreamController<Map<String, dynamic>>.broadcast();
    openedEvents[connection.id] = controller;
    return DesktopEventStream(
      events: controller.stream,
      onClose: () async {
        closedEvents.add(connection.id);
        await controller.close();
      },
      readCloseCode: () => eventCloseCodes[connection.id],
    );
  }

  @override
  Future<TaskSurfaces> fetchSurfaces(
    DesktopConnection connection,
    String taskId, {
    bool minimal = false,
    String? tabId,
  }) async {
    surfaceRequests.add((minimal: minimal, tabId: tabId));
    if (onFetchSurfaces != null) return onFetchSurfaces!();
    if (surfacesError != null) {
      throw surfacesError!;
    }
    return surfaces ?? const TaskSurfaces(tabs: []);
  }

  @override
  Future<({TaskSurfaces surfaces, String paneId})> createTerminalTab(
    DesktopConnection connection,
    String taskId,
  ) async {
    createdTabCalls.add((taskId: taskId, connectionId: connection.id));
    return onCreateTerminalTab!();
  }

  @override
  Future<List<String>> fetchProjectBranches(
    DesktopConnection connection,
    String projectId,
  ) async =>
      onFetchProjectBranches != null ? onFetchProjectBranches!() : branches;

  @override
  Future<Map<String, dynamic>> createTask(
    DesktopConnection connection, {
    required String projectId,
    required String branchName,
    String? baseBranch,
    String? description,
    String? priority,
    String? sessionType,
    String? status,
    String? title,
  }) async {
    createCalls.add({
      'projectId': projectId,
      'branchName': branchName,
      'baseBranch': baseBranch,
      'description': description,
      'priority': priority,
      'sessionType': ?sessionType,
      'status': ?status,
      'title': ?title,
    });

    if (createError != null) {
      throw createError!;
    }
    return createdTask;
  }

  @override
  Future<void> updateTaskStatus(
    DesktopConnection connection,
    String taskId,
    TaskStatus status,
  ) async {
    statusCalls.add((taskId: taskId, status: status));
    if (statusError != null) {
      throw statusError!;
    }
  }

  /// 기존 세션이 켜져 있다고 답할지
  bool isTaskSessionAlive = true;
  Object? sessionTypeChangeError;

  /// 바꿔 달라고 보낸 세션 종류와 기존 세션 닫기 여부
  final sessionTypeChangeCalls =
      <
        ({
          String taskId,
          SessionType sessionType,
          bool shouldCloseExistingSession,
        })
      >[];

  @override
  Future<bool> fetchTaskSessionAlive(
    DesktopConnection connection,
    String taskId,
  ) async => isTaskSessionAlive;

  @override
  Future<void> changeTaskSessionType(
    DesktopConnection connection,
    String taskId, {
    required SessionType sessionType,
    required bool shouldCloseExistingSession,
  }) async {
    sessionTypeChangeCalls.add((
      taskId: taskId,
      sessionType: sessionType,
      shouldCloseExistingSession: shouldCloseExistingSession,
    ));
    if (sessionTypeChangeError != null) {
      throw sessionTypeChangeError!;
    }
  }

  @override
  Future<Map<String, dynamic>> runCommand(
    DesktopConnection connection,
    DesktopCommand command, {
    Duration? timeout,
  }) async {
    if (command.name == 'set-chat-tab-subscription') {
      chatTabSubscriptionCalls.add(command);
      // 기본은 구독을 모르는 데스크탑이다. 그러면 앱은 주기 조회로 동작한다
      if (!supportsChatTabSubscription) {
        throw const DesktopUpdateRequiredException();
      }
      return {};
    }
    if (command.name == 'set-pane-chat-subscription') {
      paneChatSubscriptionCalls.add(command);
      final answer = onPaneChatSubscription;
      // 기본은 구독을 모르는 데스크탑이다. 그러면 앱은 주기 조회로 동작한다
      if (answer == null) throw const DesktopUpdateRequiredException();
      return answer(command);
    }
    if (command.name == 'get-pane-chat-modes' ||
        command.name == 'set-pane-chat-mode') {
      paneChatModeCalls.add(command);
      if (!supportsPaneChatModes) throw const DesktopUpdateRequiredException();
      final taskId = command.fields['taskId']! as String;
      if (command.name == 'get-pane-chat-modes') {
        return {
          'modes': {...?paneChatModesByTask[taskId]},
        };
      }
      paneChatModesByTask[taskId] = {
        ...?paneChatModesByTask[taskId],
        command.fields['paneId']! as String:
            command.fields['isEnabled']! as bool,
      };
      return {};
    }
    commandCalls.add(command);
    if (command.name == 'remove-task-registration') {
      removedRegistrationIds.add(command.fields['taskId']! as String);
      return {'ok': true, 'failedPeerCount': 0};
    }
    if (command.name != 'delete-task') {
      return onRunCommand!(command);
    }

    final isForced = command.fields['isForced'] == true;
    final callIndex = deleteCalls.length;
    deleteCalls.add((
      taskId: command.fields['taskId']! as String,
      isForced: isForced,
    ));
    final error = callIndex < deleteErrors.length
        ? deleteErrors[callIndex]
        : null;
    if (error != null) {
      throw error;
    }
    return {'ok': true, 'failedPeerCount': failedPeerCount};
  }

  @override
  Future<PaneStream> openPaneStream(
    DesktopConnection connection,
    String taskId,
    String paneId, {
    Future<void>? cancelled,
    bool canPrepareDirectConnection = true,
  }) async {
    final controller = StreamController<String>.broadcast();
    openedPanes[paneId] = controller;
    paneStreamOpenCount += 1;

    return PaneStream(
      output: controller.stream,
      onWrite: (input) => writtenInput.putIfAbsent(paneId, () => []).add(input),
      onResize: (cols, rows) => resizedPanes.putIfAbsent(paneId, () => []).add((
        cols: cols,
        rows: rows,
      )),
      onRefreshHistory: () => historyRefreshRequests.add(paneId),
      onScroll: (isUp, column, row) => scrolledPanes
          .putIfAbsent(paneId, () => [])
          .add((isUp: isUp, column: column, row: row)),
      onClose: () async {
        closedPanes.add(paneId);
        await controller.close();
      },
      readCloseCode: () => paneCloseCodes[paneId],
    );
  }

  @override
  Future<PairingResult?> pair({
    required String host,
    required int port,
    required String code,
    required String deviceName,
  }) async {
    pairCalls.add('$host:$port');
    final token = pairToken;
    return token == null
        ? null
        : PairingResult(
            token: token,
            certificateFingerprint: 'fake-fingerprint',
          );
  }

  @override
  Future<ChatHistoryPage> fetchChatHistory(
    DesktopConnection connection,
    String taskId, {
    String? query,
    String? cursor,
  }) async => const ChatHistoryPage(sessions: [], providers: []);

  @override
  Future<ChatMessagePage> fetchChatMessages(
    DesktopConnection connection,
    String taskId,
    ChatSession session, {
    String? cursor,
    String? query,
    Set<String> roles = const {},
  }) async => const ChatMessagePage(messages: []);

  Future<Map<String, dynamic>> Function(
    String method,
    List<String> segments,
    Map<String, String>? query,
    Map<String, dynamic>? body,
  )?
  onJsonRequest;
  PaneStream Function(List<String> segments)? onAuthenticatedTerminal;

  @override
  Future<Map<String, dynamic>> requestJson(
    DesktopConnection connection,
    String method,
    List<String> segments, {
    Map<String, String>? query,
    Map<String, dynamic>? body,
    Duration timeout = const Duration(seconds: 30),
  }) async {
    if (method == 'GET' &&
        segments.join('/') == 'directories' &&
        query?['sshHost'] == null) {
      return {
        'directories': await fetchProjectDirectories(
          connection,
          query?['path'] ?? '~',
        ),
      };
    }
    final handler = onJsonRequest;
    if (handler == null &&
        method == 'GET' &&
        segments.join('/') == 'sync/status') {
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
    if (handler == null) throw DesktopRequestException(404);
    return handler(method, segments, query, body);
  }

  @override
  PaneStream openAuthenticatedTerminal(
    DesktopConnection connection,
    List<String> segments,
  ) {
    final handler = onAuthenticatedTerminal;
    if (handler == null) throw StateError('로그인 터미널 응답이 준비되지 않았습니다.');
    return handler(segments);
  }

  @override
  Future<PaneChatSnapshot> fetchPaneChat(
    DesktopConnection connection,
    PaneChatTarget target, {
    bool includeScreen = true,
  }) async => PaneChatSnapshot(
    taskId: target.taskId,
    paneId: target.paneId,
    provider: null,
    targetToken: null,
    canSend: false,
    inputState: PaneChatInputState.unknown,
    screen: '',
    reason: 'no-foreground-ai-cli',
    transcript: const PaneChatTranscript(available: false, messages: []),
    modelPickerSupported: false,
  );

  /// pane 채팅 조회를 바꾼 테스트가 에이전트 확인에도 같은 답을 쓰도록 그 조회를 따른다
  @override
  Future<String?> fetchPaneAgentProvider(
    DesktopConnection connection,
    PaneChatTarget target,
  ) async => (await fetchPaneChat(connection, target)).provider;

  @override
  Future<void> sendPaneChatAction(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    PaneChatAction action, {
    String? text,
    PaneChatKey? key,
    List<String>? attachmentIds,
    String? requestId,
    String? importedInputDraft,
    Map<String, Object?>? modelSettingChange,
  }) async => throw StateError('No live pane fixture configured');

  @override
  Future<String> stagePaneChatAttachment(
    DesktopConnection connection,
    String taskId,
    String targetToken, {
    required String name,
    required String mimeType,
    required List<int> bytes,
  }) async => throw StateError('No attachment fixture');

  @override
  Future<void> removePaneChatAttachment(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String id,
  ) async => throw StateError('No attachment fixture');

  @override
  Future<({List<PaneChatSuggestion> items, bool isTruncated})>
  getPaneChatSuggestions(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String kind,
    String query, {
    int? limit,
  }) async => (items: const <PaneChatSuggestion>[], isTruncated: false);

  /// 하위 대화 조회에 돌려줄 최신순 메시지. 값이 없으면 예전 데스크탑처럼 경로를 모른다고 답한다
  List<ChatMessage>? subAgentMessages;
  final requestedSubAgents =
      <(String taskId, String targetToken, String linkKey)>[];

  @override
  Future<List<ChatMessage>> getPaneChatSubAgentMessages(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String linkKey,
  ) async {
    requestedSubAgents.add((taskId, targetToken, linkKey));
    final messages = subAgentMessages;
    if (messages == null) throw DesktopRequestException(404);
    return messages;
  }

  @override
  Future<List<int>> fetchChatAttachment(
    DesktopConnection connection,
    String taskId,
    String provider,
    String sessionId,
    String attachmentId,
  ) async => throw StateError('No media fixture');

  /// 경로별로 돌려줄 파일 본문. 값이 예외면 그대로 던져 실패 화면을 볼 수 있게 한다
  final taskFilesByPath = <String, Object>{};
  final requestedTaskFilePaths = <String>[];

  @override
  Future<TaskFile> fetchTaskFile(
    DesktopConnection connection,
    String taskId,
    String path,
  ) async {
    requestedTaskFilePaths.add(path);
    final fixture = taskFilesByPath[path];
    if (fixture is String) return TaskFile(path: path, content: fixture);
    throw fixture ?? StateError('No task file fixture');
  }

  @override
  void close() {}
}

/// 지정한 화면 크기로 위젯을 띄운다. 폰과 태블릿 배치를 가르는 것은 너비뿐이다
Widget wrapWithApp(
  Widget child, {
  required FakeDesktopClient client,
  required Size size,
}) {
  return ProviderScope(
    overrides: [
      desktopClientProvider.overrideWithValue(client),
      connectionStoreProvider.overrideWithValue(FakeConnectionStore()),
    ],
    child: MaterialApp(
      theme: buildAppTheme(),
      home: MediaQuery(
        data: MediaQueryData(size: size),
        child: SizedBox(width: size.width, height: size.height, child: child),
      ),
    ),
  );
}

const phoneSize = Size(390, 844);
const tabletSize = Size(1024, 768);
