import 'chat_history.dart';

/// 도구 묶음 머리줄 요약에 쓰는 수(데스크탑 `ToolCallRunSummary`). 수정·읽기는 같은 파일을 한 번만 센다
class ChatToolRunSummary {
  const ChatToolRunSummary({
    this.editedFileCount = 0,
    this.commandCount = 0,
    this.readFileCount = 0,
    this.searchCount = 0,
    this.webCount = 0,
    this.otherToolCount = 0,
  });

  final int editedFileCount;
  final int commandCount;
  final int readFileCount;
  final int searchCount;
  final int webCount;
  final int otherToolCount;

  /// 묶음의 도구 호출을 종류별로 센다. 추론 메시지는 세지 않는다.
  /// 코드 모드 셀은 패치와 명령을 함께 실행할 수 있어 명령 수는 종류와 상관없이 센다
  factory ChatToolRunSummary.of(Iterable<ChatMessage> messages) {
    var commandCount = 0;
    var searchCount = 0;
    var webCount = 0;
    var otherToolCount = 0;
    final editedFiles = <String>{};
    final readFiles = <String>{};
    for (final message in messages.where((message) => message.role == 'tool')) {
      final activity = message.toolActivity;
      if (activity == null) {
        otherToolCount++;
        continue;
      }
      commandCount += activity.commands.length;
      final subject = activity.subject;
      switch (activity.kind) {
        case ChatToolKind.shell:
          if (activity.commands.isEmpty) commandCount++;
        case ChatToolKind.edit || ChatToolKind.write:
          final changedPaths = message.files.map((file) => file.path);
          if (changedPaths.isNotEmpty) {
            editedFiles.addAll(changedPaths);
          } else if (subject != null) {
            editedFiles.add(subject);
          }
        case ChatToolKind.read:
          if (subject != null) {
            readFiles.add(subject);
          } else {
            otherToolCount++;
          }
        case ChatToolKind.search:
          searchCount++;
        case ChatToolKind.web:
          webCount++;
        case ChatToolKind.subAgent ||
            ChatToolKind.plan ||
            ChatToolKind.todo ||
            ChatToolKind.other:
          otherToolCount++;
      }
    }
    return ChatToolRunSummary(
      editedFileCount: editedFiles.length,
      commandCount: commandCount,
      readFileCount: readFiles.length,
      searchCount: searchCount,
      webCount: webCount,
      otherToolCount: otherToolCount,
    );
  }
}
