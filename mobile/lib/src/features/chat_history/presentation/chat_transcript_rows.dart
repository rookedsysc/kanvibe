import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../domain/chat_history.dart';
import '../domain/chat_tool_run_summary.dart';
import 'chat_message_tile.dart';
import 'chat_timeline_rows.dart';

/// Newest-first rows for both a running pane and an archived session.
class ChatTranscriptRow {
  const ChatTranscriptRow(
    this.key,
    this.messages,
    this.messageKeys, {
    this.todoItems,
    this.previousTodoItems,
  });
  final LocalKey key;
  final List<ChatMessage> messages;
  final List<LocalKey> messageKeys;

  /// 이어진 할 일 호출 덩어리의 마지막 목록. 할 일 줄이 아니면 비어 있다
  final List<ChatTodoItem>? todoItems;

  /// 이 덩어리 앞에 나온 마지막 목록. 처음 나온 목록이면 비어 있어 전체 카드로 보인다
  final List<ChatTodoItem>? previousTodoItems;

  Widget render({
    required String provider,
    required String taskId,
    required String? sessionId,
    OpenSubAgent? onOpenSubAgent,
  }) {
    if (todoItems case final items?) {
      return ChatTodoUpdate(
        key: key,
        items: items,
        previous: previousTodoItems,
      );
    }
    if (messages.length == 1) {
      return ChatMessageTile(
        key: key,
        message: messages.single,
        provider: provider,
        taskId: taskId,
        sessionId: sessionId,
        onOpenSubAgent: onOpenSubAgent,
      );
    }
    return ChatToolRunCard(
      key: key,
      messages: messages,
      messageKeys: messageKeys,
      provider: provider,
      taskId: taskId,
      sessionId: sessionId,
      onOpenSubAgent: onOpenSubAgent,
    );
  }
}

/// 할 일 호출이면 그 목록(데스크탑 `todo_items`)
List<ChatTodoItem>? _todoItems(ChatMessage message) =>
    switch (message.toolActivity?.detail) {
      ChatTodoDetail(:final items) => items,
      _ => null,
    };

/// 묶음에 넣는 도구 호출. 계획은 승인을 기다릴 수 있어 묶지 않는다(데스크탑 `group_tool_runs`)
bool _isRunnableTool(ChatMessage message) =>
    (message.role == 'tool' || message.role == 'reasoning') &&
    message.toolActivity?.kind != ChatToolKind.plan;

List<ChatTranscriptRow> chatTranscriptRows(List<ChatMessage> messages) {
  final occurrences = <(String, DateTime?, String), int>{};
  final keys = <LocalKey>[];
  for (final message in messages.reversed) {
    final identity = (
      message.role,
      message.timestamp,
      message.timestamp == null ? message.text : message.toolName ?? '',
    );
    final occurrence = occurrences.update(
      identity,
      (n) => n + 1,
      ifAbsent: () => 0,
    );
    keys.add(ValueKey((identity, occurrence)));
  }
  final messageKeys = keys.reversed.toList(growable: false);
  final previousTodoLists = _previousTodoLists(messages);
  final rows = <ChatTranscriptRow>[];
  var start = 0;
  while (start < messages.length) {
    var end = start + 1;
    final todoItems = _todoItems(messages[start]);
    if (todoItems != null) {
      while (end < messages.length && _todoItems(messages[end]) != null) {
        end++;
      }
      rows.add(
        ChatTranscriptRow(
          ValueKey(('todo', messageKeys[start])),
          messages.sublist(start, end),
          messageKeys.sublist(start, end),
          todoItems: todoItems,
          previousTodoItems: previousTodoLists[end - 1],
        ),
      );
      start = end;
      continue;
    }
    if (_isRunnableTool(messages[start])) {
      while (end < messages.length &&
          _isRunnableTool(messages[end]) &&
          _todoItems(messages[end]) == null) {
        end++;
      }
    }
    final rowKey = end - start > 1
        ? ValueKey(('tool-run', messageKeys[end - 1]))
        : messageKeys[start];
    rows.add(
      ChatTranscriptRow(
        rowKey,
        messages.sublist(start, end),
        messageKeys.sublist(start, end),
      ),
    );
    start = end;
  }
  return rows;
}

/// 최신순 목록의 각 할 일 호출보다 앞(더 오래된 쪽)에 나온 마지막 목록. 처음 나온 목록은 빈 값이다
Map<int, List<ChatTodoItem>?> _previousTodoLists(List<ChatMessage> messages) {
  final previous = <int, List<ChatTodoItem>?>{};
  List<ChatTodoItem>? latest;
  for (var index = messages.length - 1; index >= 0; index--) {
    final items = _todoItems(messages[index]);
    if (items == null) continue;
    previous[index] = latest;
    latest = items;
  }
  return previous;
}

/// 묶음 요약 한 줄(데스크탑 `tool_call_run_label`). 0인 항목은 빼고, 도구가 하나도 없으면 "생각"이다
String toolRunLabel(BuildContext context, ChatToolRunSummary summary) {
  String counted(int count, String one, String other) =>
      count == 1 ? context.tr(one) : context.tr(other, {'count': count});
  final parts = [
    if (summary.editedFileCount > 0)
      counted(summary.editedFileCount, '파일 1개 수정', '파일 {count}개 수정'),
    if (summary.commandCount > 0)
      counted(summary.commandCount, '명령 1개 실행', '명령 {count}개 실행'),
    if (summary.readFileCount > 0)
      counted(summary.readFileCount, '파일 1개 읽음', '파일 {count}개 읽음'),
    if (summary.searchCount > 0)
      counted(summary.searchCount, '검색 1번', '검색 {count}번'),
    if (summary.webCount > 0)
      counted(summary.webCount, '웹 1번', '웹 {count}번'),
    if (summary.otherToolCount > 0)
      counted(summary.otherToolCount, '다른 도구 1개 사용', '다른 도구 {count}개 사용'),
  ];
  final joined = switch (parts) {
    [] => context.tr('생각'),
    [final only] => only,
    [final first, final second] => context.tr('{first}, {second}', {
      'first': first,
      'second': second,
    }),
    [...final rest, final last] => context.tr('{rest}, {last}', {
      'rest': rest.join(context.tr(', ')),
      'last': last,
    }),
  };
  return joined.isEmpty
      ? joined
      : joined[0].toUpperCase() + joined.substring(1);
}

/// Short runs show each action; long runs can be opened as a group.
class ChatToolRunCard extends StatefulWidget {
  const ChatToolRunCard({
    required this.messages,
    required this.messageKeys,
    required this.provider,
    required this.taskId,
    required this.sessionId,
    this.onOpenSubAgent,
    super.key,
  });

  final List<ChatMessage> messages;
  final List<LocalKey> messageKeys;
  final String provider;
  final String taskId;
  final String? sessionId;
  final OpenSubAgent? onOpenSubAgent;

  @override
  State<ChatToolRunCard> createState() => ChatToolRunCardState();
}

class ChatToolRunCardState extends State<ChatToolRunCard> {
  final _summaryKey = GlobalKey();
  late bool _expanded = widget.messages.length <= 4;

  @override
  Widget build(BuildContext context) {
    final summary = toolRunLabel(
      context,
      ChatToolRunSummary.of(widget.messages),
    );
    return Container(
      margin: const EdgeInsets.only(bottom: AppSizes.p16),
      decoration: BoxDecoration(
        border: Border.symmetric(
          horizontal: BorderSide(color: context.colors.borderDefault),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            expanded: _expanded,
            child: InkWell(
              key: _summaryKey,
              onTap: () => updateKeepingToolSummaryPosition(
                context,
                _summaryKey,
                () => setState(() => _expanded = !_expanded),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 39),
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 6),
                  child: Row(
                    children: [
                      const Icon(Icons.build_outlined, size: AppSizes.p16),
                      const SizedBox(width: AppSizes.p8),
                      Expanded(
                        child: Row(
                          children: [
                            Flexible(
                              child: Text(
                                summary,
                                overflow: TextOverflow.ellipsis,
                                style: Theme.of(context).textTheme.bodySmall
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                            ),
                            if (widget.messages.any(
                              (message) => message.toolStatus == 'failed',
                            )) ...[
                              const SizedBox(width: 7),
                              Text(
                                context.tr('실패 포함'),
                                style: Theme.of(context).textTheme.labelSmall
                                    ?.copyWith(
                                      fontSize: 10,
                                      color: AppColors.statusProgress,
                                    ),
                              ),
                            ],
                          ],
                        ),
                      ),
                      Icon(
                        _expanded ? Icons.expand_more : Icons.chevron_right,
                        size: AppSizes.p16,
                        color: context.colors.textSecondary,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          if (_expanded)
            Container(
              margin: const EdgeInsets.fromLTRB(4, 0, 4, 7),
              padding: const EdgeInsets.only(left: 5),
              decoration: BoxDecoration(
                border: Border(
                  left: BorderSide(color: context.colors.borderStrong),
                ),
              ),
              child: Column(
                children: [
                  for (
                    var index = widget.messages.length - 1;
                    index >= 0;
                    index--
                  )
                    ChatMessageTile(
                      key: widget.messageKeys[index],
                      message: widget.messages[index],
                      provider: widget.provider,
                      taskId: widget.taskId,
                      sessionId: widget.sessionId,
                      onOpenSubAgent: widget.onOpenSubAgent,
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
