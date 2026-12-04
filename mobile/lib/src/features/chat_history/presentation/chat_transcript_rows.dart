import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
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

/// Short runs show each action; long runs can be opened as a group.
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
  final _summaryKey = GlobalKey();
  late bool _expanded = widget.messages.length <= 4;

  @override
  Widget build(BuildContext context) {
    final toolCount = widget.messages
        .where((message) => message.role == 'tool')
        .length;
    final reasoningCount = widget.messages.length - toolCount;
    final summary = [
      if (toolCount > 0) context.tr('도구 실행 {count}건', {'count': toolCount}),
      if (reasoningCount > 0)
        context.tr('추론 {count}개', {'count': reasoningCount}),
    ].join(' · ');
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
                      const Icon(Icons.terminal, size: AppSizes.p16),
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
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
