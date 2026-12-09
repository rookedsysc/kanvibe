class InboxNotification {
  const InboxNotification({
    required this.id,
    required this.title,
    required this.body,
    required this.taskId,
    required this.isRead,
    required this.createdAt,
    this.actionType,
    this.paneId,
    this.taskContext,
  });

  final String id;
  final String title;
  final String body;
  final String? taskId;
  final bool isRead;
  final DateTime createdAt;
  final String? actionType;

  /// 알림을 보낸 hook의 터미널 pane. 누르면 태스크와 함께 이 pane을 연다. 옛 데스크톱은 보내지 않는다
  final String? paneId;

  /// 작업 상태 알림의 머신·상태 줄·설명·답변. 옛 데스크톱과 작업 상태가 아닌 알림에는 없다
  final TaskStatusNotificationContext? taskContext;
  bool get hasSyncReview => actionType == 'background-sync-review';

  InboxNotification asRead() => InboxNotification(
    id: id,
    title: title,
    body: body,
    taskId: taskId,
    isRead: true,
    createdAt: createdAt,
    actionType: actionType,
    paneId: paneId,
    taskContext: taskContext,
  );

  static InboxNotification? fromJson(Map<String, dynamic> json) {
    final id = json['id'];
    final title = json['title'];
    final body = json['body'];
    final taskId = json['taskId'];
    final isRead = json['isRead'];
    final createdAt = json['createdAt'];
    if (id is! String ||
        id.isEmpty ||
        title is! String ||
        body is! String ||
        (taskId != null && taskId is! String) ||
        isRead is! bool ||
        createdAt is! String) {
      return null;
    }
    final timestamp = DateTime.tryParse(createdAt);
    if (timestamp == null) return null;
    return InboxNotification(
      id: id,
      title: title,
      body: body,
      taskId: taskId is String && taskId.isNotEmpty ? taskId : null,
      isRead: isRead,
      createdAt: timestamp,
      actionType: json['actionType'] is String
          ? json['actionType'] as String
          : null,
      paneId: _readPaneId(json['paneId']),
      taskContext: TaskStatusNotificationContext.fromJson(json['taskContext']),
    );
  }

  static String? _readPaneId(Object? paneId) =>
      paneId is String && paneId.isNotEmpty ? paneId : null;
}

/// 작업 상태 알림을 줄별로 그리기 위한 내용. 데스크톱 `TaskStatusNotificationContext`와 같은 필드다
class TaskStatusNotificationContext {
  const TaskStatusNotificationContext({
    required this.statusMessage,
    this.sshHost,
    this.description,
    this.lastAssistantMessage,
  });

  /// 작업이 도는 원격 호스트 별칭. 없으면 로컬 머신이다
  final String? sshHost;
  final String statusMessage;
  final String? description;
  final String? lastAssistantMessage;

  /// 상태 줄이 없거나 모양이 다르면 본문만 보이도록 null을 돌려준다
  static TaskStatusNotificationContext? fromJson(Object? json) {
    if (json is! Map<String, dynamic>) return null;
    final statusMessage = json['statusMessage'];
    if (statusMessage is! String || statusMessage.isEmpty) return null;
    return TaskStatusNotificationContext(
      statusMessage: statusMessage,
      sshHost: _readText(json['sshHost']),
      description: _readText(json['description']),
      lastAssistantMessage: _readText(json['lastAssistantMessage']),
    );
  }

  static String? _readText(Object? value) =>
      value is String && value.isNotEmpty ? value : null;
}
