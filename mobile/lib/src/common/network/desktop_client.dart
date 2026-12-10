import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';
import 'package:web_socket_channel/io.dart';

import '../../features/board/domain/task_status.dart';
import '../../features/project_registry/data/project_scan_result.dart';
import '../../features/chat_history/domain/chat_history.dart';
import '../../features/chat_history/domain/task_file.dart';
import '../../features/notifications/domain/inbox_notification.dart';
import '../../features/notifications/domain/notification_settings.dart';
import '../../features/pane_chat/domain/pane_chat.dart';
import '../../features/task_create/domain/session_type.dart';
import '../../features/task_detail/domain/mirror_pane.dart';
import 'desktop_command.dart';
import 'desktop_connection.dart';
import 'pinned_http_client.dart';
import 'pane_connection.dart';
import 'header_close_retry_client.dart';

/// 페어링 결과. 인증서 지문은 다음 요청부터 고정할 값이다
class PairingResult {
  const PairingResult({
    required this.token,
    required this.certificateFingerprint,
  });

  final String token;
  final String certificateFingerprint;
}

/// 데스크탑의 `/api/mobile/*`와 이야기하는 유일한 통로.
///
/// 페어링만 토큰 없이 호출하고 나머지는 전부 토큰을 실어 보낸다.
/// 데스크탑의 `/api/hooks/*`는 hook 전용이라 TLS 포트에는 없고, 이 클라이언트도 그쪽을 부르지 않는다.
class DesktopClient {
  DesktopClient({http.Client? httpClient, DateTime Function()? readNow})
    : _injectedHttpClient = httpClient == null
          ? null
          : HeaderCloseRetryClient(httpClient),
      _readNow = readNow ?? DateTime.now;

  final DateTime Function() _readNow;

  /// 직접 연결이 닿지 않았던 B 주소와 그때의 시각. 그 동안에는 기다리지 않고 A의 중계로 간다
  final Map<String, DateTime> _unreachableDirectHosts = {};

  /// 테스트가 넣는 클라이언트. 있으면 연결과 무관하게 이것을 쓴다
  final http.Client? _injectedHttpClient;
  late final http.Client _legacyPlaintextClient = HeaderCloseRetryClient(
    http.Client(),
  );

  /// 지문마다 클라이언트를 재사용해 요청마다 TLS 핸드셰이크를 하지 않는다
  final Map<String, http.Client> _pinnedClients = {};

  /// 연결 식별자별로 지금 열려 있는 상태 소켓. 명령은 이 소켓으로만 나간다
  final Map<String, _CommandChannel> _commandChannels = {};
  int _nextRequestNumber = 0;

  http.Client _clientFor(DesktopConnection connection) {
    final injected = _injectedHttpClient;
    if (injected != null) return injected;

    final fingerprint = connection.certificateFingerprint;
    if (fingerprint == null) return _legacyPlaintextClient;
    return _pinnedClients.putIfAbsent(
      fingerprint,
      () =>
          HeaderCloseRetryClient(IOClient(createPinnedHttpClient(fingerprint))),
    );
  }

  HttpClient? _webSocketClientFor(DesktopConnection connection) {
    final fingerprint = connection.certificateFingerprint;
    return fingerprint == null ? null : createPinnedHttpClient(fingerprint);
  }

  /// 사람이 기다려 줄 만한 시간. 넘어가면 주소가 틀렸을 가능성이 더 크다
  static const _requestTimeout = Duration(seconds: 8);

  /// 태스크 생성만 따로 길게 잡는다.
  ///
  /// 데스크탑이 git worktree를 만들고 hooks 파일까지 깔아야 끝나는 요청이라, 조회와 같은 잣대로 재면
  /// 실제로는 만들어지고 있는데 기기만 먼저 포기한다. 그러면 사용자가 다시 눌러 같은 브랜치를 또 치게 된다.
  static const _createTaskTimeout = Duration(seconds: 60);

  static const _createTerminalTabTimeout = Duration(seconds: 30);

  /// 꺼져 있던 세션은 데스크탑이 띄운 뒤에 탭 목록을 돌려준다. 조회 한도로 재면 뜨는 중인 세션을 실패로 보여 준다
  static const _fetchSurfacesTimeout = Duration(seconds: 30);

  /// 세션 종류 변경은 데스크탑이 hooks를 깔고 새 세션을 연결한 뒤 이전 세션까지 닫아야 끝난다
  static const _changeSessionTypeTimeout = Duration(seconds: 30);

  /// 화면의 6자리 코드를 토큰으로 바꾼다. 성공하면 그 뒤로 코드는 필요 없다.
  ///
  /// 이 요청에서 본 인증서의 지문을 고정한다. 코드를 맞힌 상대가 그 인증서의 주인이므로,
  /// 페어링이 끝난 뒤에는 다른 인증서로 끼어들 수 없다.
  Future<PairingResult?> pair({
    required String host,
    required int port,
    required String code,
    required String deviceName,
  }) async {
    String? certificateFingerprint;
    final pairingClient = IOClient(
      createFingerprintCapturingHttpClient(
        (fingerprint) => certificateFingerprint = fingerprint,
      ),
    );
    try {
      final response = await pairingClient
          .post(
            Uri.https('$host:$port', '/api/mobile/pair'),
            headers: {'Content-Type': 'application/json'},
            body: jsonEncode({'code': code, 'deviceName': deviceName}),
          )
          .timeout(_requestTimeout);

      if (response.statusCode != 200) {
        return null;
      }

      final body = jsonDecode(response.body) as Map<String, dynamic>;
      final token = body['token'];
      final fingerprint = certificateFingerprint;
      return token is String && fingerprint != null
          ? PairingResult(token: token, certificateFingerprint: fingerprint)
          : null;
    } finally {
      pairingClient.close();
    }
  }

  /// 이 토큰이 가리키는 기기를 데스크탑의 목록에서도 지운다.
  ///
  /// 기기에서만 지우면 데스크탑은 그 토큰을 계속 통과시키므로, 끊었다는 말이 반쪽이 된다.
  /// 데스크탑은 제시한 토큰의 기기 하나만 지우고, 모르는 토큰에는 401로 답한다.
  Future<void> unpairDevice(DesktopConnection connection) async {
    final response = await _clientFor(connection)
        .delete(
          connection.buildHttpUri('/api/mobile/device'),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
  }

  /// 보드 전체를 한 번에 받는다
  Future<Map<String, dynamic>> fetchBoard(DesktopConnection connection) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri('/api/mobile/board', {
            'iconFormat': 'deduplicated',
          }),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }

    final board =
        (jsonDecode(response.body) as Map<String, dynamic>)['board']
            as Map<String, dynamic>;
    final icons = board['projectIcons'];
    final projects = board['projects'];
    if (icons is Map<String, dynamic> && projects is List) {
      board['projects'] = [
        for (final project in projects)
          if (project is Map<String, dynamic> &&
              icons[project['iconKey']] is String)
            {...project, 'iconDataUrl': icons[project['iconKey']]}
          else
            project,
      ];
    }
    return board;
  }

  Future<ChatHistoryPage> fetchChatHistory(
    DesktopConnection connection,
    String taskId, {
    String? query,
    String? cursor,
  }) async {
    final response = await _clientFor(connection)
        .get(
          connection
              .buildHttpUri('', {
                if (query != null && query.isNotEmpty) 'query': query,
                'cursor': ?cursor,
                'limit': '20',
              })
              .replace(
                pathSegments: ['api', 'mobile', 'tasks', taskId, 'ai-sessions'],
              ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    return ChatHistoryPage.fromJson(
      (jsonDecode(response.body) as Map<String, dynamic>)['history']
          as Map<String, dynamic>,
    );
  }

  Future<ChatMessagePage> fetchChatMessages(
    DesktopConnection connection,
    String taskId,
    ChatSession session, {
    String? cursor,
    String? query,
    Set<String> roles = const {},
  }) async {
    final response = await _clientFor(connection)
        .get(
          connection
              .buildHttpUri('', {
                'cursor': ?cursor,
                'limit': '20',
                if (roles.isNotEmpty) 'roles': roles.join(','),
                if (query != null && query.trim().isNotEmpty)
                  'query': query.trim(),
              })
              .replace(
                pathSegments: [
                  'api',
                  'mobile',
                  'tasks',
                  taskId,
                  'ai-sessions',
                  session.provider,
                  session.id,
                ],
              ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    return ChatMessagePage.fromJson(
      (jsonDecode(response.body) as Map<String, dynamic>)['detail']
          as Map<String, dynamic>,
    );
  }

  // Foreground-process inspection and exact transcript lookup can each outlast a normal board request.
  static const _paneChatTimeout = Duration(seconds: 30);

  /// [includeScreen]이 false면 대화 기록을 보여 줄 수 있는 동안 데스크탑이 CLI 화면을 읽지 않는다
  Future<PaneChatSnapshot> fetchPaneChat(
    DesktopConnection connection,
    PaneChatTarget target, {
    bool includeScreen = true,
  }) async {
    final body = await _getPaneChat(connection, target, {
      if (!includeScreen) 'wantsScreen': 'false',
    });
    return _readPaneChatSnapshot(body, target);
  }

  /// pane에서 돌고 있는 에이전트 CLI의 이름만 묻는다. 화면과 대화 기록은 받지 않는다
  Future<String?> fetchPaneAgentProvider(
    DesktopConnection connection,
    PaneChatTarget target,
  ) async {
    final body = await _getPaneChat(connection, target, {'detail': 'agent'});
    // 이름만 답하는 조회를 모르는 데스크탑은 스냅샷 전체를 돌려주므로 그 안의 이름을 쓴다
    if (body.containsKey('provider')) return body['provider'] as String?;
    return _readPaneChatSnapshot(body, target).provider;
  }

  Future<Map<String, dynamic>> _getPaneChat(
    DesktopConnection connection,
    PaneChatTarget target,
    Map<String, String> extraQueryParameters,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection
              .buildHttpUri('/')
              .replace(
                pathSegments: [
                  'api',
                  'mobile',
                  'tasks',
                  target.taskId,
                  'pane-chat',
                ],
                queryParameters: {
                  'paneId': target.paneId,
                  ...extraQueryParameters,
                },
              ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_paneChatTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
    return jsonDecode(response.body) as Map<String, dynamic>;
  }

  PaneChatSnapshot _readPaneChatSnapshot(
    Map<String, dynamic> body,
    PaneChatTarget target,
  ) {
    final snapshot = PaneChatSnapshot.fromJson(
      body['snapshot'] as Map<String, dynamic>,
    );
    if (snapshot.taskId != target.taskId ||
        (snapshot.paneId != null && snapshot.paneId != target.paneId)) {
      throw const FormatException('선택한 pane과 응답의 대상이 다릅니다.');
    }
    return snapshot;
  }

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
  }) async {
    final response = await _clientFor(connection)
        .post(
          connection
              .buildHttpUri('/')
              .replace(
                pathSegments: [
                  'api',
                  'mobile',
                  'tasks',
                  taskId,
                  'pane-chat',
                  action.path,
                ],
              ),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'targetToken': targetToken,
            if (action == PaneChatAction.prompt) 'text': text,
            if (action == PaneChatAction.key) 'key': key?.name,
            'attachmentIds': ?attachmentIds,
            'requestId': ?requestId,
            'importedInputDraft': ?importedInputDraft,
            'change': ?modelSettingChange,
          }),
        )
        .timeout(_paneChatTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
    if ((jsonDecode(response.body) as Map<String, dynamic>)['success'] !=
        true) {
      throw const FormatException('CLI가 동작을 수락하지 않았습니다.');
    }
  }

  Uri _paneComposerUri(
    DesktopConnection connection,
    String taskId,
    String part, [
    Map<String, String>? query,
  ]) => connection
      .buildHttpUri('/')
      .replace(
        pathSegments: ['api', 'mobile', 'tasks', taskId, 'pane-chat', part],
        queryParameters: query,
      );

  Map<String, dynamic> _composerBody(http.Response response) {
    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (body['success'] != true) throw const FormatException('요청을 완료하지 못했습니다.');
    return body;
  }

  Future<String> stagePaneChatAttachment(
    DesktopConnection connection,
    String taskId,
    String targetToken, {
    required String name,
    required String mimeType,
    required List<int> bytes,
  }) async {
    final response = await _clientFor(connection)
        .post(
          _paneComposerUri(connection, taskId, 'attachments'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'targetToken': targetToken,
            'attachment': {
              'name': name,
              'mimeType': mimeType,
              'dataUrl': 'data:$mimeType;base64,${base64Encode(bytes)}',
            },
          }),
        )
        .timeout(_paneChatTimeout);
    return (_composerBody(response)['attachment'] as Map<String, dynamic>)['id']
        as String;
  }

  Future<void> removePaneChatAttachment(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String id,
  ) async {
    final response = await _clientFor(connection)
        .delete(
          _paneComposerUri(connection, taskId, 'attachments'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({'targetToken': targetToken, 'id': id}),
        )
        .timeout(_paneChatTimeout);
    _composerBody(response);
  }

  /// [limit]을 주면 데스크톱이 그 개수까지 돌려준다. 구버전 데스크톱은 무시하고 기본 개수만 준 뒤 더 있다고 알린다
  Future<({List<PaneChatSuggestion> items, bool isTruncated})>
  getPaneChatSuggestions(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String kind,
    String query, {
    int? limit,
  }) async {
    final response = await _clientFor(connection)
        .get(
          _paneComposerUri(connection, taskId, 'suggestions', {
            'targetToken': targetToken,
            'kind': kind,
            'query': query,
            if (limit != null) 'limit': '$limit',
          }),
          headers: connection.authorizationHeaders,
        )
        .timeout(_paneChatTimeout);
    final body = _composerBody(response);
    if (body['targetToken'] != targetToken) {
      throw const FormatException('CLI 대상이 변경되었습니다.');
    }
    final items = (body['items'] as List)
        .map(
          (item) => PaneChatSuggestion.fromJson(item as Map<String, dynamic>),
        )
        .toList();
    return (items: items, isTruncated: body['truncated'] == true);
  }

  /// pane 대화 속 하위 에이전트 호출의 대화 전체, 최신순. 이 경로를 모르는 예전 데스크탑은 404로 답한다
  Future<List<ChatMessage>> getPaneChatSubAgentMessages(
    DesktopConnection connection,
    String taskId,
    String targetToken,
    String linkKey,
  ) async {
    final response = await _clientFor(connection)
        .get(
          _paneComposerUri(connection, taskId, 'sub-agent', {
            'targetToken': targetToken,
            'linkKey': linkKey,
          }),
          headers: connection.authorizationHeaders,
        )
        .timeout(_paneChatTimeout);
    final body = _composerBody(response);
    return [
      for (final message in body['messages'] as List)
        ChatMessage.fromJson(message as Map<String, dynamic>),
    ];
  }

  Future<List<int>> fetchChatAttachment(
    DesktopConnection connection,
    String taskId,
    String provider,
    String sessionId,
    String attachmentId,
  ) async {
    final uri = connection
        .buildHttpUri('/')
        .replace(
          pathSegments: [
            'api',
            'mobile',
            'tasks',
            taskId,
            'ai-sessions',
            provider,
            sessionId,
            'attachments',
            attachmentId,
          ],
        );
    final response = await _clientFor(connection)
        .get(uri, headers: connection.authorizationHeaders)
        .timeout(_paneChatTimeout);
    final attachment =
        _composerBody(response)['attachment'] as Map<String, dynamic>;
    final data = UriData.parse(attachment['dataUrl'] as String);
    if (!data.mimeType.startsWith('image/')) {
      throw const FormatException('이미지 형식이 아닙니다.');
    }
    final bytes = data.contentAsBytes();
    if (bytes.length > 10 * 1024 * 1024) {
      throw const FormatException('이미지가 너무 큽니다.');
    }
    return bytes;
  }

  /// 대화에 나온 파일의 본문을 읽는다. 경로는 AI가 기록한 그대로 보내고, 태스크 폴더 안인지는 데스크탑이 판정한다.
  ///
  /// 이 경로가 없는 오래된 데스크탑도 404로 답하므로 [TaskFileFailure.notFound]는 두 경우를 함께 뜻한다.
  Future<TaskFile> fetchTaskFile(
    DesktopConnection connection,
    String taskId,
    String path,
  ) async {
    final uri = connection
        .buildHttpUri('/')
        .replace(
          pathSegments: ['api', 'mobile', 'tasks', taskId, 'workspace-file'],
          queryParameters: {'path': path},
        );
    final response = await _clientFor(connection)
        .get(uri, headers: connection.authorizationHeaders)
        .timeout(_paneChatTimeout);
    final failure = switch (response.statusCode) {
      400 => TaskFileFailure.outsideTaskFolder,
      404 => TaskFileFailure.notFound,
      413 => TaskFileFailure.tooLarge,
      _ => null,
    };
    if (failure != null) throw TaskFileException(failure);
    return TaskFile.fromJson(
      _composerBody(response)['file'] as Map<String, dynamic>,
    );
  }

  Future<List<InboxNotification>> fetchNotifications(
    DesktopConnection connection,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri('/api/mobile/notifications'),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final entries =
        (jsonDecode(response.body) as Map<String, dynamic>)['notifications']
            as List<dynamic>;
    return entries
        .whereType<Map<String, dynamic>>()
        .map(InboxNotification.fromJson)
        .whereType<InboxNotification>()
        .toList();
  }

  Future<NotificationSettings> fetchNotificationSettings(
    DesktopConnection connection,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri('/api/mobile/notification-settings'),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    return _readNotificationSettings(response);
  }

  Future<NotificationSettings> updateNotificationSettings(
    DesktopConnection connection, {
    required bool isEnabled,
    required Set<String> enabledStatuses,
  }) async {
    final response = await _clientFor(connection)
        .patch(
          connection.buildHttpUri('/api/mobile/notification-settings'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'isEnabled': isEnabled,
            'enabledStatuses': enabledStatuses.toList(),
          }),
        )
        .timeout(_requestTimeout);
    return _readNotificationSettings(response);
  }

  NotificationSettings _readNotificationSettings(http.Response response) {
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final settings =
        (jsonDecode(response.body) as Map<String, dynamic>)['settings']
            as Map<String, dynamic>;
    return NotificationSettings(
      isEnabled: settings['isEnabled'] as bool,
      enabledStatuses: (settings['enabledStatuses'] as List<dynamic>)
          .cast<String>(),
    );
  }

  Future<InboxNotification> markNotificationRead(
    DesktopConnection connection,
    String id,
  ) async {
    final uri = connection
        .buildHttpUri('/api/mobile/notifications')
        .replace(pathSegments: ['api', 'mobile', 'notifications', id, 'read']);
    final response = await _clientFor(connection)
        .patch(uri, headers: connection.authorizationHeaders)
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final json =
        (jsonDecode(response.body) as Map<String, dynamic>)['notification'];
    final notification = json is Map<String, dynamic>
        ? InboxNotification.fromJson(json)
        : null;
    if (notification == null || notification.id != id || !notification.isRead) {
      throw const FormatException('알림 읽음 응답이 올바르지 않습니다.');
    }
    return notification;
  }

  Future<void> markAllNotificationsRead(DesktopConnection connection) async {
    final response = await _clientFor(connection)
        .post(
          connection.buildHttpUri('/api/mobile/notifications/read-all'),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
  }

  /// 태스크 상세를 보고 있을 때 데스크탑과 같은 경로로 그 태스크의 알림을 읽음 처리한다.
  Future<void> markTaskNotificationsRead(
    DesktopConnection connection,
    String taskId,
  ) async {
    final uri = connection
        .buildHttpUri('/api/mobile/tasks')
        .replace(
          pathSegments: [
            'api',
            'mobile',
            'tasks',
            taskId,
            'notifications',
            'read',
          ],
        );
    final response = await _clientFor(connection)
        .post(uri, headers: connection.authorizationHeaders)
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
  }

  /// 알림을 누른 시점의 태스크를 다시 읽는다. 삭제된 태스크는 더 이상 열 수 없다.
  Future<Map<String, dynamic>?> fetchTask(
    DesktopConnection connection,
    String taskId,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}',
          ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode == 404) return null;
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }

    return (jsonDecode(response.body) as Map<String, dynamic>)['task']
        as Map<String, dynamic>;
  }

  /// 푸시에는 페어링 토큰 대신 기기 내부의 연결 식별자만 넣는다.
  Future<void> registerNotifications(
    DesktopConnection connection, {
    required String pushToken,
    required String platform,
  }) async {
    final response = await _clientFor(connection)
        .put(
          connection.buildHttpUri('/api/mobile/notifications'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'pushToken': pushToken,
            'platform': platform,
            'connectionId': connection.id,
          }),
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
  }

  Future<void> unregisterNotifications(DesktopConnection connection) async {
    final response = await _clientFor(connection)
        .delete(
          connection.buildHttpUri('/api/mobile/notifications'),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
  }

  Future<({TaskSurfaces surfaces, String? screen})> runTerminalShortcut(
    DesktopConnection connection,
    String taskId,
    String paneId,
    String action,
  ) async {
    final response = await _clientFor(connection)
        .post(
          connection
              .buildHttpUri('/')
              .replace(
                pathSegments: [
                  'api',
                  'mobile',
                  'tasks',
                  taskId,
                  'panes',
                  paneId,
                  'shortcuts',
                ],
              ),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({'action': action}),
        )
        .timeout(_createTerminalTabTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    return (
      surfaces: TaskSurfaces.fromJson(body['surfaces'] as Map<String, dynamic>),
      screen: body['screen'] as String?,
    );
  }

  /// 태스크의 탭과 pane 목록
  Future<TaskSurfaces> fetchSurfaces(
    DesktopConnection connection,
    String taskId, {
    bool minimal = false,
    String? tabId,
  }) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}/surfaces',
            minimal ? {'metadata': 'minimal', 'tabId': ?tabId} : null,
          ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_fetchSurfacesTimeout);

    /// 200도 409도 아니면 본문이 JSON이라는 보장이 없다. 상태를 먼저 걸러야
    /// 앞단이 끼워 넣은 HTML 오류 페이지가 [FormatException]으로 둔갑하지 않는다
    if (response.statusCode != 200 && response.statusCode != 409) {
      throw DesktopRequestException(response.statusCode);
    }

    final body = jsonDecode(response.body) as Map<String, dynamic>;

    /// 세션이 없거나 꺼진 것은 오류가 아니라 화면이 안내해야 하는 상태다
    if (response.statusCode == 409) {
      throw SurfaceUnavailableException(
        SurfaceUnavailableReason.fromWire(body['reason']?.toString()),
      );
    }

    return TaskSurfaces.fromJson(body['surfaces'] as Map<String, dynamic>);
  }

  Future<({TaskSurfaces surfaces, String paneId})> createTerminalTab(
    DesktopConnection connection,
    String taskId,
  ) async {
    final response = await _clientFor(connection)
        .post(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}/tabs',
          ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_createTerminalTabTimeout);
    if (response.statusCode != 200 && response.statusCode != 409) {
      throw DesktopRequestException(response.statusCode);
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode == 409) {
      throw SurfaceUnavailableException(
        SurfaceUnavailableReason.fromWire(body['reason']?.toString()),
      );
    }
    return (
      surfaces: TaskSurfaces.fromJson(body['surfaces'] as Map<String, dynamic>),
      paneId: body['paneId'] as String,
    );
  }

  Future<List<String>> fetchProjectDirectories(
    DesktopConnection connection,
    String path,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri('/api/mobile/directories', {'path': path}),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    return List<String>.from(body['directories'] as List);
  }

  Future<ProjectScanResult> scanProjects(
    DesktopConnection connection,
    String rootPath,
  ) async {
    final response = await _clientFor(connection)
        .post(
          connection.buildHttpUri('/api/mobile/projects/scan'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({'rootPath': rootPath}),
        )
        .timeout(_createTaskTimeout);
    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    return ProjectScanResult.fromJson(body['result'] as Map<String, dynamic>);
  }

  /// 태스크 생성 화면의 베이스 브랜치 칸을 채운다
  Future<List<String>> fetchProjectBranches(
    DesktopConnection connection,
    String projectId,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri(
            '/api/mobile/projects/${Uri.encodeComponent(projectId)}/branches',
          ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }

    final body = jsonDecode(response.body) as Map<String, dynamic>;
    return (body['branches'] as List<dynamic>? ?? const [])
        .whereType<String>()
        .toList();
  }

  /// 태스크를 새로 만든다. 데스크탑에 worktree와 터미널 세션까지 생긴다.
  ///
  /// 돌려주는 것은 보드 응답의 태스크 한 칸과 같은 모양이라, 화면이 [BoardTask.fromJson]으로 옮겨 쓴다.
  /// 데스크탑이 값을 거절하면 그 사유를 함께 실어 던진다. 기기에서 고칠 수 있는 것은 폼에 그대로 보여 줘야 한다.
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
    final response = await _clientFor(connection)
        .post(
          connection.buildHttpUri('/api/mobile/tasks'),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'projectId': projectId,
            'branchName': branchName,
            'baseBranch': baseBranch,
            'description': description,
            'priority': priority,
            'sessionType': ?sessionType,
            'status': ?status,
            'title': ?title,
          }),
        )
        .timeout(_createTaskTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }

    return (jsonDecode(response.body) as Map<String, dynamic>)['task']
        as Map<String, dynamic>;
  }

  /// 태스크를 다른 상태로 옮긴다. 데스크탑 상태 패널을 누른 것과 같은 결과가 된다
  Future<void> updateTaskStatus(
    DesktopConnection connection,
    String taskId,
    TaskStatus status,
  ) async {
    final response = await _clientFor(connection)
        .patch(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}/status',
          ),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({'status': status.wireValue}),
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
  }

  /// 태스크의 기존 세션이 켜져 있는지 묻는다. 켜져 있을 때만 닫을지 물어보기 위해서다
  Future<bool> fetchTaskSessionAlive(
    DesktopConnection connection,
    String taskId,
  ) async {
    final response = await _clientFor(connection)
        .get(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}/session-alive',
          ),
          headers: connection.authorizationHeaders,
        )
        .timeout(_requestTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(response.statusCode);
    }

    return (jsonDecode(response.body) as Map<String, dynamic>)['isAlive'] ==
        true;
  }

  /// 태스크의 세션 종류를 바꾼다. 실제 전환은 데스크탑이 하고, 기기는 결과 세션을 다시 받아 붙는다
  Future<void> changeTaskSessionType(
    DesktopConnection connection,
    String taskId, {
    required SessionType sessionType,
    required bool shouldCloseExistingSession,
  }) async {
    final response = await _clientFor(connection)
        .patch(
          connection.buildHttpUri(
            '/api/mobile/tasks/${Uri.encodeComponent(taskId)}/session-type',
          ),
          headers: {
            ...connection.authorizationHeaders,
            'Content-Type': 'application/json',
          },
          body: jsonEncode({
            'sessionType': sessionType.wireValue,
            'shouldCloseExistingSession': shouldCloseExistingSession,
          }),
        )
        .timeout(_changeSessionTypeTimeout);

    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
  }

  /// 데스크탑이 실어 보낸 거절 사유. 본문이 JSON이 아닐 수도 있어 실패하면 사유 없이 넘어간다
  static String? _readErrorMessage(String body) {
    try {
      final parsed = jsonDecode(body);
      final message = parsed is Map<String, dynamic> ? parsed['error'] : null;
      return message is String && message.isNotEmpty ? message : null;
    } on FormatException {
      return null;
    }
  }

  /// 직접 경로는 쓰기 전에만 선택한다. 연결이 끊긴 뒤 보낸 키를 재전송하지 않는다.
  Future<PaneStream> openPaneStream(
    DesktopConnection connection,
    String taskId,
    String paneId, {
    Future<void>? cancelled,
    bool canPrepareDirectConnection = true,
  }) async {
    final cancellation = Completer<void>();
    cancelled?.then((_) {
      if (!cancellation.isCompleted) cancellation.complete();
    });
    final grant = connection.isEncrypted && canPrepareDirectConnection
        ? await _preparePaneConnection(connection, taskId, paneId, cancellation)
        : null;
    if (cancellation.isCompleted) throw http.RequestAbortedException();
    if (grant != null && !_isDirectHostUnreachable(grant.directUri.host)) {
      try {
        return await _connectPaneStream(
          grant.directUri,
          {'Authorization': 'Bearer ${grant.token}'},
          grant.certificateFingerprint,
          cancellation.future,
          _directPaneConnectTimeout,
        );
      } catch (_) {
        if (cancellation.isCompleted) throw http.RequestAbortedException();
        // 직접 TCP 경로가 막혀도 같은 권한을 A의 인증된 고정 relay 경로로 전달할 수 있다.
        _unreachableDirectHosts[grant.directUri.host] = _readNow();
      }
    }
    return _connectPaneStream(
      connection.buildWebSocketUri('/api/mobile/stream', {
        'taskId': taskId,
        'paneId': paneId,
        if (grant != null) 'grantId': grant.grantId,
      }),
      connection.authorizationHeaders,
      connection.certificateFingerprint,
      cancellation.future,
      _requestTimeout,
    );
  }

  // 기존 첫 화면 제한15초 안에 relay를 시도할 여유를 남긴다.
  static const _directPaneConnectTimeout = Duration(seconds: 2);

  /// 닿지 않는 B는 대개 NAT나 방화벽 뒤라 곧바로 다시 닿지 않는다. 그 동안 터미널을 열 때마다 직접 연결을 기다리지 않는다.
  /// 네트워크를 옮긴 뒤에는 다시 닿을 수 있어 영영 포기하지는 않는다.
  static const _directHostRetryInterval = Duration(minutes: 5);

  bool _isDirectHostUnreachable(String host) {
    final failedAt = _unreachableDirectHosts[host];
    if (failedAt == null) return false;
    if (_readNow().difference(failedAt) < _directHostRetryInterval) return true;
    _unreachableDirectHosts.remove(host);
    return false;
  }

  Future<PaneConnection?> _preparePaneConnection(
    DesktopConnection connection,
    String taskId,
    String paneId,
    Completer<void> cancellation,
  ) async {
    final uri = connection
        .buildHttpUri('/')
        .replace(
          pathSegments: [
            'api',
            'mobile',
            'tasks',
            taskId,
            'panes',
            paneId,
            'connection',
          ],
        );
    final request = http.AbortableRequest(
      'POST',
      uri,
      abortTrigger: cancellation.future,
    )..headers.addAll(connection.authorizationHeaders);
    final response =
        await _awaitPaneSetup(
          _clientFor(connection).send(request).then(http.Response.fromStream),
          cancellation.future,
        ).timeout(
          _requestTimeout,
          onTimeout: () {
            if (!cancellation.isCompleted) cancellation.complete();
            throw TimeoutException('Terminal connection preparation timed out');
          },
        );
    if (response.statusCode == 404 || response.statusCode == 405) return null;
    if (response.statusCode != 200) {
      throw DesktopRequestException(
        response.statusCode,
        message: _readErrorMessage(response.body),
      );
    }
    final body = jsonDecode(response.body);
    if (body is! Map<String, dynamic> ||
        body['success'] != true ||
        !body.containsKey('connection')) {
      throw const FormatException('터미널 연결 응답이 올바르지 않습니다.');
    }
    return body['connection'] == null
        ? null
        : PaneConnection.fromJson(body['connection']);
  }

  Future<PaneStream> _connectPaneStream(
    Uri uri,
    Map<String, String> headers,
    String? fingerprint,
    Future<void> cancelled,
    Duration timeout,
  ) async {
    final attemptClosed = Completer<void>();
    final client = fingerprint == null
        ? HttpClient()
        : createPinnedHttpClient(fingerprint, cancelled: attemptClosed.future);
    final channel = IOWebSocketChannel.connect(
      uri,
      headers: headers,
      customClient: client,
    );
    var closed = false;
    void close() {
      if (closed) return;
      closed = true;
      attemptClosed.complete();
      client.close(force: true);
      unawaited(channel.sink.close().catchError((_) {}));
    }

    cancelled.then((_) => close());
    try {
      await _awaitPaneSetup(channel.ready, cancelled).timeout(timeout);
      if (closed) throw http.RequestAbortedException();
    } catch (_) {
      // Future.timeout는 실제 소켓을 취소하지 않으므로 늦은 handshake도 이 시도와 함께 닫는다.
      close();
      unawaited(channel.stream.drain<void>().catchError((_) {}));
      rethrow;
    }
    return PaneStream(
      output: channel.stream
          .map((event) => event.toString())
          .transform(
            StreamTransformer<String, String>.fromHandlers(
              handleDone: (sink) {
                close();
                sink.close();
              },
            ),
          ),
      onWrite: (input) {
        if (!closed) channel.sink.add(input);
      },
      onResize: (cols, rows) {
        if (!closed) {
          channel.sink.add(
            utf8.encode(
              jsonEncode({'type': 'resize', 'cols': cols, 'rows': rows}),
            ),
          );
        }
      },
      onRefreshHistory: () {
        if (!closed) {
          channel.sink.add(
            utf8.encode(jsonEncode({'type': 'refresh-history'})),
          );
        }
      },
      onScroll: (isUp, column, row) {
        if (!closed) {
          channel.sink.add(
            utf8.encode(
              jsonEncode({
                'type': 'scroll',
                'direction': isUp ? 'up' : 'down',
                'column': column,
                'row': row,
              }),
            ),
          );
        }
      },
      onClose: () async {
        close();
      },
      readCloseCode: () => channel.closeCode,
    );
  }

  Future<T> _awaitPaneSetup<T>(Future<T> operation, Future<void> cancelled) =>
      Future.any([
        operation,
        cancelled.then<T>((_) => throw http.RequestAbortedException()),
      ]);

  /// 터미널 화면과 관계없이 hook 상태 변경을 받는다.
  DesktopEventStream openEventStream(DesktopConnection connection) {
    final socketClient = _webSocketClientFor(connection);
    final channel = IOWebSocketChannel.connect(
      connection.buildWebSocketUri('/api/mobile/events', const {}),
      headers: connection.authorizationHeaders,
      pingInterval: const Duration(seconds: 25),
      connectTimeout: _requestTimeout,
      customClient: socketClient,
    );
    // handshake 실패는 events에도 전달된다. 별도 ready Future의 중복 오류만 소비한다.
    channel.ready.ignore();

    final commandChannel = _CommandChannel(channel.sink.add);
    _commandChannels[connection.id] = commandChannel;
    void release() {
      commandChannel.failAll();
      if (identical(_commandChannels[connection.id], commandChannel)) {
        _commandChannels.remove(connection.id);
      }
      // 소켓마다 만든 클라이언트라 닫지 않으면 다시 연결할 때마다 하나씩 남는다.
      socketClient?.close(force: true);
    }

    // command-result는 요청한 쪽에만 돌려주고 나머지 이벤트만 구독자에게 흘린다
    final events = channel.stream
        .map((event) => jsonDecode(event.toString()) as Map<String, dynamic>)
        .where(commandChannel.absorbCommandTraffic)
        .transform(
          StreamTransformer<
            Map<String, dynamic>,
            Map<String, dynamic>
          >.fromHandlers(
            handleData: (event, sink) => sink.add(event),
            handleError: (error, stackTrace, sink) {
              release();
              sink.addError(error, stackTrace);
            },
            handleDone: (sink) {
              release();
              sink.close();
            },
          ),
        );

    return DesktopEventStream(
      events: events,
      onClose: () {
        release();
        return channel.sink.close();
      },
      readCloseCode: () => channel.closeCode,
    );
  }

  /// 열려 있는 상태 소켓으로 명령 한 건을 보내고 응답의 값을 돌려준다.
  ///
  /// 소켓이 없으면 아무것도 보내지 않고 [DesktopDisconnectedException]으로 실패한다.
  /// 데스크탑이 명령을 모르면 [DesktopUpdateRequiredException], 데스크탑이 거절하면 [DesktopCommandFailure]다.
  Future<Map<String, dynamic>> runCommand(
    DesktopConnection connection,
    DesktopCommand command, {
    Duration? timeout,
  }) {
    final commandChannel = _commandChannels[connection.id];
    if (commandChannel == null) {
      return Future.error(const DesktopDisconnectedException());
    }
    return commandChannel.send(
      command,
      requestId: 'cmd-${_nextRequestNumber++}',
      timeout: timeout ?? command.timeout,
    );
  }

  Future<Map<String, dynamic>> requestJson(
    DesktopConnection connection,
    String method,
    List<String> segments, {
    Map<String, String>? query,
    Map<String, dynamic>? body,
    Duration timeout = const Duration(seconds: 30),
  }) async {
    if (!const {'GET', 'POST', 'PATCH', 'PUT', 'DELETE'}.contains(method) ||
        segments.any((segment) => segment.isEmpty || segment == '..')) {
      throw ArgumentError('잘못된 모바일 요청입니다.');
    }
    final uri = connection
        .buildHttpUri('')
        .replace(
          pathSegments: ['api', 'mobile', ...segments],
          queryParameters: query,
        );
    final request = http.Request(method, uri)
      ..headers.addAll(connection.authorizationHeaders);
    if (body != null) {
      request.headers['Content-Type'] = 'application/json';
      request.body = jsonEncode(body);
    }
    final response = await http.Response.fromStream(
      await _clientFor(connection).send(request).timeout(timeout),
    ).timeout(timeout);
    Map<String, dynamic>? payload;
    try {
      payload =
          jsonDecode(utf8.decode(response.bodyBytes)) as Map<String, dynamic>;
    } on FormatException {
      throw DesktopRequestException(
        response.statusCode,
        message: '데스크탑 응답을 읽지 못했습니다.',
      );
    }
    if (response.statusCode < 200 ||
        response.statusCode >= 300 ||
        payload['success'] == false) {
      throw DesktopRequestException(
        response.statusCode,
        message: payload['error'] is String ? payload['error'] as String : null,
      );
    }
    return payload;
  }

  PaneStream openAuthenticatedTerminal(
    DesktopConnection connection,
    List<String> segments,
  ) {
    final uri = connection
        .buildWebSocketUri('', const {})
        .replace(
          pathSegments: ['api', 'mobile', ...segments],
          queryParameters: const {'cols': '80', 'rows': '24'},
        );
    final channel = IOWebSocketChannel.connect(
      uri,
      headers: connection.authorizationHeaders,
      customClient: _webSocketClientFor(connection),
      connectTimeout: _requestTimeout,
    );
    return PaneStream(
      output: channel.stream.map((raw) => raw.toString()),
      onWrite: (data) =>
          channel.sink.add(jsonEncode({'type': 'input', 'data': data})),
      onResize: (cols, rows) => channel.sink.add(
        jsonEncode({'type': 'resize', 'cols': cols, 'rows': rows}),
      ),
      // 로그인 터미널은 데스크탑이 다시 보내 줄 지난 출력이 없다
      onRefreshHistory: () {},
      onClose: () => channel.sink.close(),
      readCloseCode: () => channel.closeCode,
    );
  }

  void close() {
    _injectedHttpClient?.close();
    _legacyPlaintextClient.close();
    for (final client in _pinnedClients.values) {
      client.close();
    }
  }
}

/// 데스크탑이 이 기기를 목록에서 지워 스트림을 끊었을 때의 종료 코드.
///
/// 스트림 실패(4000)와 나누어야 "세션을 못 비춘다"와 "이 기기는 더 이상 연결되어 있지 않다"를 구분할 수 있다.
/// 서버 쪽 `electron/mobileRoutes.js`의 `DEVICE_UNPAIRED_CLOSE_CODE`와 같은 값이어야 한다.
const int deviceUnpairedCloseCode = 4001;

/// 데스크탑이 태스크의 세션 종류를 바꿔 이전 세션 스트림을 끊었을 때의 종료 코드.
///
/// 오류가 아니라 새 세션으로 다시 붙으라는 신호다. 서버 쪽 `electron/mobileRoutes.js`의
/// `TASK_SESSION_CHANGED_CLOSE_CODE`와 같은 값이어야 한다.
const int taskSessionChangedCloseCode = 4002;

/// `connected` 이벤트가 오기를 기다리는 한도. 넘으면 소켓이 사실상 열리지 않은 것으로 본다
const _capabilityWait = Duration(seconds: 5);

/// 상태 소켓 하나 위에서 명령을 보내고 응답을 requestId로 짝짓는다
class _CommandChannel {
  _CommandChannel(this._send);

  final void Function(String message) _send;
  final Map<String, Completer<Map<String, dynamic>>> _pending = {};

  /// `connected`가 알린 명령 목록. 목록이 없는 옛 데스크탑은 빈 목록이고, 소켓이 끊기면 null이다
  final Completer<List<String>?> _supportedCommands = Completer();

  /// 명령 관련 프레임이면 여기서 처리하고 false를 돌려 구독자에게 흘리지 않는다. `connected`는 기록만 하고 흘린다
  bool absorbCommandTraffic(Map<String, dynamic> event) {
    final type = event['type'];
    if (type == 'connected' && !_supportedCommands.isCompleted) {
      final commands = event['commands'];
      _supportedCommands.complete(
        commands is List ? commands.whereType<String>().toList() : const [],
      );
    }
    if (type != 'command-result') return true;

    final requestId = event['requestId'];
    final pending = requestId is String ? _pending.remove(requestId) : null;
    pending?.complete(event);
    return false;
  }

  Future<Map<String, dynamic>> send(
    DesktopCommand command, {
    required String requestId,
    required Duration timeout,
  }) async {
    final supported = await _supportedCommands.future.timeout(
      _capabilityWait,
      onTimeout: () => null,
    );
    if (supported == null) throw const DesktopDisconnectedException();
    if (!supported.contains(command.name)) {
      throw const DesktopUpdateRequiredException();
    }

    final response = Completer<Map<String, dynamic>>();
    _pending[requestId] = response;
    _send(jsonEncode(command.toMessage(requestId)));

    try {
      final result = await response.future.timeout(timeout);
      return _readResult(result);
    } finally {
      _pending.remove(requestId);
    }
  }

  Map<String, dynamic> _readResult(Map<String, dynamic> result) {
    if (result['ok'] == true) return result;

    final code = result['code'];
    if (code == 'unsupported-command') {
      throw const DesktopUpdateRequiredException();
    }
    final message = result['error'];
    throw DesktopCommandFailure(
      code is String ? code : 'server-error',
      message is String ? message : '서버 오류',
    );
  }

  /// 소켓이 끊기면 기다리던 요청은 결과를 알 수 없으므로 모두 끊김으로 끝낸다
  void failAll() {
    if (!_supportedCommands.isCompleted) _supportedCommands.complete(null);
    for (final response in _pending.values.toList()) {
      if (!response.isCompleted) {
        response.completeError(const DesktopDisconnectedException());
      }
    }
    _pending.clear();
  }
}

class DesktopEventStream {
  const DesktopEventStream({
    required this.events,
    required this.onClose,
    required this.readCloseCode,
  });

  final Stream<Map<String, dynamic>> events;
  final Future<void> Function() onClose;
  final int? Function() readCloseCode;

  Future<void> close() => onClose();
}

/// 열려 있는 pane 구독 하나.
///
/// 소켓을 직접 들지 않고 흐름과 동작만 받는다. 터미널 위젯이 소켓 없이도 검증될 수 있어야 하기 때문이다.
class PaneStream {
  const PaneStream({
    required this.output,
    required this.onWrite,
    required this.onResize,
    required this.onRefreshHistory,
    this.onScroll = _ignoreScroll,
    required this.onClose,
    required this.readCloseCode,
  });

  /// pane이 뱉는 바이트. 터미널이 그대로 먹는다
  final Stream<String> output;

  /// 모바일에서 누른 키를 pane으로 보낸다
  final void Function(String input) onWrite;

  final void Function(int cols, int rows) onResize;

  /// 화면 프레임만 받는 세션의 지난 출력을 최신으로 다시 보내 달라고 요청한다
  final void Function() onRefreshHistory;

  /// 휠 한 칸을 멀티플렉서에 넘긴다. 멀티플렉서가 pane 모드를 보고 휠 보고·화살표 키·자체 스크롤백 중 하나로 처리한다
  final void Function(bool isUp, int column, int row) onScroll;

  /// 멀티플렉서를 거치지 않는 로그인 터미널처럼 휠을 넘길 곳이 없는 스트림의 기본값
  static void _ignoreScroll(bool isUp, int column, int row) {}

  final Future<void> Function() onClose;

  /// 소켓이 왜 닫혔는지. 서버가 나눠 보낸 사유를 위젯이 읽을 유일한 통로다
  final int? Function() readCloseCode;

  // B의 WebSocket frame 제한과 맞추되 Unicode 문자를 프레임 사이에서 자르지 않는다.
  static const _maxInputBytes = 1024 * 1024;

  void refreshHistory() => onRefreshHistory();

  void write(String input) {
    if (utf8.encode(input).length <= _maxInputBytes) {
      onWrite(input);
      return;
    }
    final chunk = StringBuffer();
    var bytes = 0;
    for (final rune in input.runes) {
      final character = String.fromCharCode(rune);
      final size = utf8.encode(character).length;
      if (bytes + size > _maxInputBytes) {
        onWrite(chunk.toString());
        chunk.clear();
        bytes = 0;
      }
      chunk.write(character);
      bytes += size;
    }
    if (chunk.isNotEmpty) onWrite(chunk.toString());
  }

  void resize(int cols, int rows) => onResize(cols, rows);

  void scroll({required bool isUp, required int column, required int row}) =>
      onScroll(isUp, column, row);

  Future<void> close() => onClose();
}

/// 데스크탑이 200이 아닌 응답을 준 경우
class DesktopRequestException implements Exception {
  const DesktopRequestException(this.statusCode, {this.message});

  final int statusCode;

  /// 데스크탑이 알려 준 거절 사유. 사용자가 고칠 수 있는 값일 때만 실려 온다
  final String? message;

  /// 토큰이 거절된 것과 그 밖의 실패는 화면에서 다르게 안내해야 한다
  bool get isUnauthorized => statusCode == 401;
}
