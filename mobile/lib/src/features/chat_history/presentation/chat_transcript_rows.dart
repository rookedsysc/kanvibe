import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../domain/chat_history.dart';
import 'chat_message_tile.dart';

/// Newest-first rows for both a running pane and an archived session.
class ChatTranscriptRow {
  const ChatTranscriptRow(this.key, this.messages, this.messageKeys);
  final LocalKey key;
  final List<ChatMessage> messages;
  final List<LocalKey> messageKeys;

  Widget render({
    required String provider,
    required String taskId,
    required String? sessionId,
  }) {
    if (messages.length == 1) {
      return ChatMessageTile(
        key: key,
        message: messages.single,
        provider: provider,
        taskId: taskId,
        sessionId: sessionId,
      );
    }
    return ChatToolRunCard(
      key: key,
      messages: messages,
      messageKeys: messageKeys,
      provider: provider,
      taskId: taskId,
      sessionId: sessionId,
    );
  }
}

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
  final rows = <ChatTranscriptRow>[];
  bool isTool(ChatMessage message) =>
      message.role == 'tool' || message.role == 'reasoning';
  var start = 0;
  while (start < messages.length) {
    var end = start + 1;
    if (isTool(messages[start])) {
      while (end < messages.length && isTool(messages[end])) {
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

/// 연달아 실행한 도구와 추론을 한 줄로 접어 답변 본문이 먼저 읽히게 한다
class ChatToolRunCard extends StatefulWidget {
  const ChatToolRunCard({
    required this.messages,
    required this.messageKeys,
    required this.provider,
    required this.taskId,
    required this.sessionId,
    super.key,
  });

  final List<ChatMessage> messages;
  final List<LocalKey> messageKeys;
  final String provider;
  final String taskId;
  final String? sessionId;

  @override
  State<ChatToolRunCard> createState() => ChatToolRunCardState();
}

class ChatToolRunCardState extends State<ChatToolRunCard> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final toolCount = widget.messages
        .where((message) => message.role == 'tool')
        .length;
    final reasoningCount = widget.messages.length - toolCount;
    final summary = [
      if (toolCount > 0) '도구 실행 $toolCount개',
      if (reasoningCount > 0) '추론 $reasoningCount개',
    ].join(' · ');
    return Container(
      margin: const EdgeInsets.only(bottom: AppSizes.p16),
      decoration: BoxDecoration(
        color: context.colors.bgSurface,
        border: Border.all(color: context.colors.borderDefault),
        borderRadius: BorderRadius.circular(AppSizes.radiusLg),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            expanded: _expanded,
            child: InkWell(
              onTap: () => setState(() => _expanded = !_expanded),
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: AppSizes.minTouchTarget,
                ),
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: AppSizes.p12),
                  child: Row(
                    children: [
                      const Icon(Icons.build_outlined, size: AppSizes.p16),
                      const SizedBox(width: AppSizes.p8),
                      Expanded(
                        child: Text(
                          summary,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.bodySmall
                              ?.copyWith(color: context.colors.textSecondary),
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
            // 실행한 순서대로 읽히도록 오래된 것부터 놓는다
            for (var index = widget.messages.length - 1; index >= 0; index--)
              ChatMessageTile(
                key: widget.messageKeys[index],
                message: widget.messages[index],
                provider: widget.provider,
                taskId: widget.taskId,
                sessionId: widget.sessionId,
              ),
        ],
      ),
    );
  }
}
