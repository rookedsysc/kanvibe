import '../../chat_history/domain/chat_history.dart';
import 'chat_agent_settings.dart';

/// 채팅 탭이 띄우는 CLI. 첫 메시지를 보내기 전에만 바꿀 수 있다
enum ChatTabProvider {
  claude('Claude'),
  codex('Codex');

  const ChatTabProvider(this.label);
  final String label;

  static ChatTabProvider fromJson(Object? value) =>
      values.where((provider) => provider.name == value).firstOrNull ??
      ChatTabProvider.claude;
}

typedef ChatTabTarget = ({String taskId, String tabId});

/// 데스크탑이 터미널 없이 직접 띄운 Claude·Codex 대화 하나. 데스크탑 작업 상세의 New chat 탭과 같은 탭이다
class ChatTab {
  const ChatTab({
    required this.id,
    required this.taskId,
    required this.provider,
    required this.title,
    this.conversationId,
    this.isWorking = false,
    this.agentSettings,
  });

  final String id;
  final String taskId;
  final ChatTabProvider provider;

  /// 첫 메시지의 앞부분. 비어 있으면 화면은 "새 채팅"으로 보인다
  final String title;
  final String? conversationId;
  final bool isWorking;

  /// 고른 모델·사고 강도·권한 모드. 이 기능을 모르는 데스크탑이면 null이고, 화면은 설정 버튼을 숨긴다
  final ChatAgentSettings? agentSettings;

  /// 첫 메시지 전인 탭. 이때만 CLI를 바꿀 수 있다
  bool get isDraft => title.isEmpty && conversationId == null;

  factory ChatTab.fromJson(Map<String, dynamic> value) => ChatTab(
    id: value['id'] as String,
    taskId: value['taskId'] as String? ?? '',
    provider: ChatTabProvider.fromJson(value['provider']),
    title: value['title'] as String? ?? '',
    conversationId: value['conversationId'] as String?,
    isWorking: value['isWorking'] == true,
    agentSettings: switch (value['agentSettings']) {
      final Map<String, dynamic> settings => ChatAgentSettings.fromJson(
        settings,
      ),
      _ => null,
    },
  );
}

/// 작업의 채팅 탭 줄. 이 기능을 모르는 데스크탑이면 [isSupported]가 false다
class ChatTabList {
  const ChatTabList({
    required this.tabs,
    required this.defaultProvider,
    this.isSupported = true,
  });

  const ChatTabList.unsupported()
    : tabs = const [],
      defaultProvider = ChatTabProvider.claude,
      isSupported = false;

  final List<ChatTab> tabs;

  /// 새 탭이 쓸 CLI. 마지막으로 대화를 시작한 CLI이고 처음이면 Claude다
  final ChatTabProvider defaultProvider;
  final bool isSupported;
}

/// CLI가 도구를 실행하기 전에 묻는 허용 요청
class ChatTabApproval {
  const ChatTabApproval({
    required this.id,
    required this.title,
    required this.detail,
  });
  final String id;
  final String title;
  final String detail;
}

/// 채팅 탭 하나의 지금 상태. 메시지는 pane 채팅 대화처럼 최신순이다
class ChatTabSnapshot {
  const ChatTabSnapshot({
    required this.tab,
    required this.isWorking,
    required this.messages,
    this.error,
    this.approval,
  });

  final ChatTab tab;
  final bool isWorking;
  final List<ChatMessage> messages;
  final String? error;
  final ChatTabApproval? approval;

  factory ChatTabSnapshot.fromJson(Map<String, dynamic> value) {
    final approval = value['approval'];
    return ChatTabSnapshot(
      tab: ChatTab.fromJson(value['tab'] as Map<String, dynamic>),
      isWorking: value['isWorking'] == true,
      error: value['error'] as String?,
      messages: [
        for (final message in value['messages'] as List<dynamic>? ?? const [])
          ChatMessage.fromJson(message as Map<String, dynamic>),
      ],
      approval: approval is Map<String, dynamic>
          ? ChatTabApproval(
              id: approval['id']?.toString() ?? '',
              title: approval['title'] as String? ?? '',
              detail: approval['detail'] as String? ?? '',
            )
          : null,
    );
  }
}
