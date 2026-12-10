import 'dart:convert';

class ChatSession {
  const ChatSession({
    required this.id,
    required this.provider,
    required this.title,
    this.updatedAt,
    this.preview,
    this.messageCount = 0,
  });
  final String id;
  final String provider;
  final String title;
  final DateTime? updatedAt;
  final String? preview;
  final int messageCount;
  String get key => '$provider:$id';

  factory ChatSession.fromJson(Map<String, dynamic> value) => ChatSession(
    id: value['id'] as String,
    provider: value['provider'] as String,
    title:
        value['title'] as String? ??
        value['firstUserPrompt'] as String? ??
        value['id'] as String,
    updatedAt: DateTime.tryParse(value['updatedAt'] as String? ?? ''),
    preview: value['firstUserPrompt'] as String?,
    messageCount: value['messageCount'] as int? ?? 0,
  );
}

class ChatMessage {
  const ChatMessage({
    required this.role,
    required this.text,
    this.timestamp,
    this.attachments = const [],
    this.toolName,
    this.toolStatus,
    this.files = const [],
    this.toolActivity,
    this.notice,
  });
  final String role;
  final String text;
  final DateTime? timestamp;
  final List<ChatAttachment> attachments;

  /// 도구 실행 메시지에서 AI가 부른 도구 이름. 오래된 데스크탑은 보내지 않는다
  final String? toolName;
  final String? toolStatus;

  /// 이 메시지에서 AI가 만들거나 고친 파일
  final List<ChatMessageFile> files;

  /// 데스크탑 리더가 도구 호출 원문에서 읽어 둔 종류·대상·명령. 오래된 데스크탑은 보내지 않는다
  final ChatToolActivity? toolActivity;

  /// 도구가 아닌 타임라인 줄(압축·알림·중단). 오래된 데스크탑은 보내지 않는다
  final ChatNotice? notice;

  factory ChatMessage.fromJson(Map<String, dynamic> value) => ChatMessage(
    role: value['role'] as String,
    text: value['fullText'] as String? ?? value['text'] as String? ?? '',
    timestamp: DateTime.tryParse(value['timestamp'] as String? ?? ''),
    attachments: (value['attachments'] as List? ?? [])
        .map((entry) => ChatAttachment.fromJson(entry as Map<String, dynamic>))
        .toList(),
    toolStatus: value['toolStatus'] is String
        ? value['toolStatus'] as String
        : null,
    toolName: value['toolName'] is String ? value['toolName'] as String : null,
    files: [
      if (value['files'] case final List<dynamic> entries)
        for (final entry in entries) ?ChatMessageFile.tryParse(entry),
    ],
    toolActivity: ChatToolActivity.tryParse(value['toolActivity']),
    notice: ChatNotice.tryParse(value['notice']),
  );
}

/// 알림 줄의 단계(데스크탑 `NoticeLevel`)
enum ChatNoticeLevel { info, warning, error }

/// 도구가 아닌 타임라인 줄(데스크탑 `TimelineNotice`). 모르는 종류는 읽지 않아 보통 메시지로 보인다
sealed class ChatNotice {
  const ChatNotice();

  static ChatNotice? tryParse(Object? value) {
    if (value is! Map) return null;
    int? count(Object? raw) => raw is int && raw >= 0 ? raw : null;
    return switch (value['type']) {
      'compaction' => ChatCompactionNotice(
        trigger: value['trigger'] is String ? value['trigger'] as String : null,
        preTokens: count(value['preTokens']),
        postTokens: count(value['postTokens']),
      ),
      'message' => ChatMessageNotice(
        ChatNoticeLevel.values
                .where((level) => level.name == value['level'])
                .firstOrNull ??
            ChatNoticeLevel.info,
      ),
      'interrupted' => const ChatInterruptedNotice(),
      _ => null,
    };
  }
}

class ChatCompactionNotice extends ChatNotice {
  const ChatCompactionNotice({this.trigger, this.preTokens, this.postTokens});

  /// `auto`·`manual`. Codex는 남기지 않는다
  final String? trigger;
  final int? preTokens, postTokens;
}

class ChatMessageNotice extends ChatNotice {
  const ChatMessageNotice(this.level);
  final ChatNoticeLevel level;
}

class ChatInterruptedNotice extends ChatNotice {
  const ChatInterruptedNotice();
}

/// 할 일 상태(데스크탑 `TodoStatus`)
enum ChatTodoStatus { pending, inProgress, completed }

class ChatTodoItem {
  const ChatTodoItem({
    required this.text,
    required this.status,
    this.activeText,
  });
  final String text;
  final ChatTodoStatus status;

  /// 진행 중일 때 보일 글(Claude `activeForm`)
  final String? activeText;

  static ChatTodoItem? tryParse(Object? value) {
    if (value is! Map || value['text'] is! String) return null;
    return ChatTodoItem(
      text: value['text'] as String,
      status:
          ChatTodoStatus.values
              .where((status) => status.name == value['status'])
              .firstOrNull ??
          ChatTodoStatus.pending,
      activeText: value['activeText'] is String
          ? value['activeText'] as String
          : null,
    );
  }
}

/// 하위 에이전트가 한 일의 요약(데스크탑 `SubAgentSummary`)
class ChatSubAgentSummary {
  const ChatSubAgentSummary({
    required this.toolCount,
    required this.isFinished,
    this.lastTool,
    this.lastAnswer,
  });
  final int toolCount;
  final bool isFinished;
  final String? lastTool, lastAnswer;
}

/// 종류별로 화면이 따로 그리는 원문 값(데스크탑 `ToolActivityDetail`)
sealed class ChatToolDetail {
  const ChatToolDetail();

  static ChatToolDetail? tryParse(Object? value) {
    if (value is! Map) return null;
    String? text(String key) =>
        value[key] is String && (value[key] as String).isNotEmpty
        ? value[key] as String
        : null;
    switch (value['type']) {
      case 'web':
        return ChatWebDetail(
          url: text('url'),
          query: text('query'),
          prompt: text('prompt'),
        );
      case 'plan':
        return ChatPlanDetail(text('plan') ?? '');
      case 'todo':
        return ChatTodoDetail([
          if (value['items'] case final List<dynamic> items)
            for (final item in items) ?ChatTodoItem.tryParse(item),
        ]);
      case 'subAgent':
        final summary = value['summary'];
        return ChatSubAgentDetail(
          description: text('description'),
          agentType: text('agentType'),
          linkKey: text('linkKey'),
          summary: summary is Map
              ? ChatSubAgentSummary(
                  toolCount: summary['toolCount'] is int
                      ? summary['toolCount'] as int
                      : 0,
                  isFinished: summary['isFinished'] == true,
                  lastTool: summary['lastTool'] is String
                      ? summary['lastTool'] as String
                      : null,
                  lastAnswer: summary['lastAnswer'] is String
                      ? summary['lastAnswer'] as String
                      : null,
                )
              : null,
        );
    }
    return null;
  }
}

class ChatWebDetail extends ChatToolDetail {
  const ChatWebDetail({this.url, this.query, this.prompt});
  final String? url, query, prompt;
}

class ChatPlanDetail extends ChatToolDetail {
  const ChatPlanDetail(this.plan);
  final String plan;
}

class ChatTodoDetail extends ChatToolDetail {
  const ChatTodoDetail(this.items);
  final List<ChatTodoItem> items;
}

class ChatSubAgentDetail extends ChatToolDetail {
  const ChatSubAgentDetail({
    this.description,
    this.agentType,
    this.linkKey,
    this.summary,
  });
  final String? description, agentType;

  /// 하위 대화를 읽을 열쇠. 없으면 전체 보기를 열 수 없다
  final String? linkKey;
  final ChatSubAgentSummary? summary;
}

/// 도구 호출이 한 일의 종류(데스크탑 `ToolActivityKind`). 모르는 값은 기타로 본다
enum ChatToolKind {
  shell,
  edit,
  write,
  read,
  search,
  web,
  subAgent,
  plan,
  todo,
  other,
}

class ChatToolActivity {
  const ChatToolActivity({
    required this.kind,
    this.subject,
    this.commands = const [],
    this.outputStart,
    this.detail,
  });

  final ChatToolKind kind;

  /// 웹·하위 에이전트·계획·할 일의 원문 값. 오래된 데스크탑은 보내지 않는다
  final ChatToolDetail? detail;

  /// 카드 머리줄에 보일 대상(명령 첫 줄, 파일 경로, 검색어)
  final String? subject;

  /// 이 호출이 실행한 셸 명령. Codex 코드 모드 셀 하나는 명령을 여러 개 실행할 수 있다
  final List<String> commands;

  /// 메시지 전체 글(`fullText`)에서 도구 결과가 시작하는 UTF-8 바이트 위치. 결과를 아직 받지 못했으면 없다
  final int? outputStart;

  static ChatToolActivity? tryParse(Object? value) {
    if (value is! Map) return null;
    final kind = ChatToolKind.values
        .where((kind) => kind.name == value['kind'])
        .firstOrNull;
    final subject = value['subject'];
    final commands = value['commands'];
    final outputStart = value['outputStart'];
    return ChatToolActivity(
      kind: kind ?? ChatToolKind.other,
      subject: subject is String && subject.isNotEmpty ? subject : null,
      commands: [
        if (commands is List)
          for (final command in commands)
            if (command is String) command,
      ],
      outputStart: outputStart is int && outputStart >= 0 ? outputStart : null,
      detail: ChatToolDetail.tryParse(value['detail']),
    );
  }

  /// 합쳐진 글에서 결과 부분. 결과 위치를 모르거나 글 범위를 벗어나면 결과가 없는 것으로 본다
  String outputOf(String fullText) {
    final start = outputStart;
    if (start == null) return '';
    final bytes = utf8.encode(fullText);
    if (start > bytes.length) return '';
    return utf8.decode(bytes.sublist(start), allowMalformed: true);
  }
}

enum ChatMessageFileChange { created, modified }

class ChatMessageFile {
  const ChatMessageFile({required this.path, required this.change});

  /// AI가 기록한 경로. 대개 PC의 절대 경로다
  final String path;
  final ChatMessageFileChange change;

  String get name => path.split(RegExp(r'[/\\]')).last;

  /// 모양이 맞지 않는 항목은 메시지 전체를 버리지 않고 그 항목만 건너뛴다
  static ChatMessageFile? tryParse(Object? entry) {
    if (entry is! Map) return null;
    final path = entry['path'];
    final change = ChatMessageFileChange.values
        .where((change) => change.name == entry['change'])
        .firstOrNull;
    if (path is! String || path.isEmpty || change == null) return null;
    return ChatMessageFile(path: path, change: change);
  }
}

class ChatHistoryPage {
  const ChatHistoryPage({
    required this.sessions,
    required this.providers,
    this.providerCounts = const {},
    this.nextCursor,
  });
  final List<ChatSession> sessions;
  final List<String> providers;
  final Map<String, int> providerCounts;
  final String? nextCursor;

  factory ChatHistoryPage.fromJson(Map<String, dynamic> value) =>
      ChatHistoryPage(
        sessions: (value['sessions'] as List)
            .map((entry) => ChatSession.fromJson(entry as Map<String, dynamic>))
            .toList(),
        providers: (value['sources'] as List)
            .where((entry) => entry['available'] == true)
            .map((entry) => entry['provider'] as String)
            .toList(),
        providerCounts: {
          for (final source in (value['sources'] as List).whereType<Map>())
            if (source['provider'] is String && source['sessionCount'] is int)
              source['provider'] as String: source['sessionCount'] as int,
        },
        nextCursor: value['nextCursor'] as String?,
      );
}

class ChatMessagePage {
  const ChatMessagePage({required this.messages, this.nextCursor});
  final List<ChatMessage> messages;
  final String? nextCursor;

  factory ChatMessagePage.fromJson(Map<String, dynamic> value) =>
      ChatMessagePage(
        messages: (value['messages'] as List)
            .map((entry) => ChatMessage.fromJson(entry as Map<String, dynamic>))
            .toList(),
        nextCursor: value['nextCursor'] as String?,
      );
}

class ChatAttachment {
  const ChatAttachment({
    required this.id,
    required this.kind,
    required this.name,
    this.mimeType,
    this.sizeBytes,
  });
  final String id, kind, name;
  final String? mimeType;
  final int? sizeBytes;
  factory ChatAttachment.fromJson(Map<String, dynamic> value) => ChatAttachment(
    id: value['id'] as String,
    kind: value['kind'] as String,
    name: value['name'] as String,
    mimeType: value['mimeType'] as String?,
    sizeBytes: value['sizeBytes'] as int?,
  );
}
