import '../../../common/network/desktop_client.dart';
import '../../../common/network/desktop_connection.dart';
import '../domain/chat_agent_settings.dart';
import '../domain/chat_tab.dart';

/// 데스크탑의 New chat 탭 경로(`/api/mobile/tasks/<작업>/chat-tabs`)
class ChatTabsRepository {
  const ChatTabsRepository(this.client);
  final DesktopClient client;

  /// CLI를 처음 띄우는 첫 메시지는 일반 조회보다 오래 걸릴 수 있다
  static const _sendTimeout = Duration(seconds: 60);

  Future<ChatTabList> fetchTabs(
    DesktopConnection connection,
    String taskId,
  ) async {
    final envelope = await client.requestJson(connection, 'GET', [
      'tasks',
      taskId,
      'chat-tabs',
    ]);
    final tabs = envelope['tabs'];
    // 채팅 탭을 모르는 데스크탑의 응답에는 탭 목록이 없다
    if (tabs is! List) throw const FormatException('채팅 탭 목록이 없습니다.');
    return ChatTabList(
      tabs: [
        for (final tab in tabs) ChatTab.fromJson(tab as Map<String, dynamic>),
      ],
      defaultProvider: ChatTabProvider.fromJson(envelope['defaultProvider']),
    );
  }

  Future<ChatTab> createTab(DesktopConnection connection, String taskId) async {
    final envelope = await client.requestJson(connection, 'POST', [
      'tasks',
      taskId,
      'chat-tabs',
    ]);
    return ChatTab.fromJson(envelope['tab'] as Map<String, dynamic>);
  }

  Future<void> setProvider(
    DesktopConnection connection,
    ChatTabTarget target,
    ChatTabProvider provider,
  ) async {
    await client.requestJson(
      connection,
      'PATCH',
      _tabSegments(target),
      body: {'provider': provider.name},
    );
  }

  /// 탭의 에이전트 설정과 두 CLI의 선택지
  Future<ChatAgentSettingsState> fetchAgentSettings(
    DesktopConnection connection,
    ChatTabTarget target,
  ) async {
    final envelope = await client.requestJson(connection, 'GET', [
      ..._tabSegments(target),
      'agent-settings',
    ]);
    return ChatAgentSettingsState.fromJson(envelope);
  }

  /// 설정을 바꾸고 데스크탑이 확인한 값을 돌려받는다. 대화 중이면 다음 메시지부터 적용된다
  Future<ChatAgentSettingsState> updateAgentSettings(
    DesktopConnection connection,
    ChatTabTarget target,
    ChatAgentSettings settings,
  ) async {
    final envelope = await client.requestJson(connection, 'PUT', [
      ..._tabSegments(target),
      'agent-settings',
    ], body: settings.toJson());
    return ChatAgentSettingsState.fromJson(envelope);
  }

  Future<void> closeTab(
    DesktopConnection connection,
    ChatTabTarget target,
  ) async {
    await client.requestJson(connection, 'DELETE', _tabSegments(target));
  }

  Future<ChatTabSnapshot> fetchChat(
    DesktopConnection connection,
    ChatTabTarget target,
  ) async {
    final envelope = await client.requestJson(
      connection,
      'GET',
      _tabSegments(target),
    );
    return ChatTabSnapshot.fromJson(envelope['chat'] as Map<String, dynamic>);
  }

  Future<void> sendPrompt(
    DesktopConnection connection,
    ChatTabTarget target,
    String text,
  ) async {
    await client.requestJson(
      connection,
      'POST',
      [..._tabSegments(target), 'prompt'],
      body: {'text': text},
      timeout: _sendTimeout,
    );
  }

  Future<void> interrupt(
    DesktopConnection connection,
    ChatTabTarget target,
  ) async {
    await client.requestJson(connection, 'POST', [
      ..._tabSegments(target),
      'interrupt',
    ]);
  }

  Future<void> answerApproval(
    DesktopConnection connection,
    ChatTabTarget target,
    String approvalId, {
    required bool isAllowed,
  }) async {
    await client.requestJson(
      connection,
      'POST',
      [..._tabSegments(target), 'approval'],
      body: {
        'approvalId': approvalId,
        'decision': isAllowed ? 'allow' : 'deny',
      },
    );
  }

  List<String> _tabSegments(ChatTabTarget target) => [
    'tasks',
    target.taskId,
    'chat-tabs',
    target.tabId,
  ];
}
