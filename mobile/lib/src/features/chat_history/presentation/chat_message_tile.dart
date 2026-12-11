import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart' show RenderAbstractViewport;
import 'package:flutter/semantics.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/l10n/app_localizations.dart';
import '../domain/chat_history.dart';
import 'chat_shell_detail.dart';
import 'chat_attachment_tile.dart';
import 'chat_file_card.dart';
import 'chat_provider_badge.dart';
import 'chat_text_copy.dart';
import 'chat_timeline_rows.dart';
import 'widgets/chat_message_content.dart';

void updateKeepingToolSummaryPosition(
  BuildContext context,
  GlobalKey summaryKey,
  VoidCallback update,
) {
  final header = summaryKey.currentContext?.findRenderObject();
  final viewport = RenderAbstractViewport.maybeOf(header);
  final scroll = Scrollable.maybeOf(context);
  final position = scroll?.position;
  update();
  if (header == null ||
      viewport == null ||
      position == null ||
      !position.hasPixels) {
    return;
  }
  final relativeOffset =
      viewport.getOffsetToReveal(header, 0).offset - position.pixels;
  // A reversed transcript grows toward the top. Keep the tapped summary at
  // the same place when inserting or removing details underneath.
  WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!context.mounted ||
        !header.attached ||
        !viewport.attached ||
        !identical(Scrollable.maybeOf(context)?.position, position) ||
        !position.hasContentDimensions) {
      return;
    }
    final offset =
        (viewport.getOffsetToReveal(header, 0).offset - relativeOffset).clamp(
          position.minScrollExtent,
          position.maxScrollExtent,
        );
    if ((position.pixels - offset).abs() > 0.5) position.jumpTo(offset);
  });
}

class ChatMessageTile extends StatefulWidget {
  const ChatMessageTile({
    required this.message,
    required this.provider,
    this.taskId,
    this.sessionId,
    this.onOpenSubAgent,
    super.key,
  });
  final ChatMessage message;
  final String provider;
  final String? taskId, sessionId;

  /// 하위 에이전트 카드의 "하위 대화 전체 보기". 열 수 없는 화면은 넘기지 않는다
  final OpenSubAgent? onOpenSubAgent;

  @override
  State<ChatMessageTile> createState() => _ChatMessageTileState();
}

/// 도구 카드 머리줄 이름(데스크탑 `tool_display_name`). 알려진 종류는 같은 이름을, 그 밖의 도구는 기록된 이름을 쓴다
String? _toolDisplayName(ChatMessage message) =>
    switch (message.toolActivity?.kind) {
      ChatToolKind.shell => 'Shell',
      ChatToolKind.edit => 'Edit',
      ChatToolKind.write => 'Write',
      ChatToolKind.read => 'Read',
      ChatToolKind.search => 'Search',
      ChatToolKind.web => 'Web',
      ChatToolKind.subAgent ||
      ChatToolKind.plan ||
      ChatToolKind.todo ||
      ChatToolKind.other ||
      null => message.toolName,
    };

class _ChatMessageTileState extends State<ChatMessageTile> {
  bool _expanded = false;
  final _summaryKey = GlobalKey();

  void _toggleDetails() {
    updateKeepingToolSummaryPosition(
      context,
      _summaryKey,
      () => setState(() => _expanded = !_expanded),
    );
  }

  @override
  Widget build(BuildContext context) {
    final message = widget.message;
    if (message.notice case final notice?) {
      return ChatNoticeRow(notice: notice, text: message.text);
    }
    final detail = message.toolActivity?.detail;
    if (detail != null && detail is! ChatTodoDetail) {
      return ChatTimelineCard(
        message: message,
        detail: detail,
        onOpenSubAgent: widget.onOpenSubAgent,
      );
    }
    final isUser = message.role == 'user';
    final isTool = message.role == 'tool' || message.role == 'reasoning';
    final label = switch (message.role) {
      'user' => context.tr('나'),
      'assistant' => chatProviderName(widget.provider),
      'tool' => context.tr('도구 실행'),
      'reasoning' => context.tr('추론 과정'),
      'system' => context.tr('시스템'),
      'developer' => context.tr('개발자'),
      _ => message.role,
    };
    final time = message.timestamp?.toLocal();
    final colors = context.colors;
    final status = switch (message.toolStatus) {
      'completed' => (Icons.check, '완료', AppColors.statusDone),
      'failed' => (Icons.close, '실패', Theme.of(context).colorScheme.error),
      'running' => (
        Icons.pending_outlined,
        '실행 중',
        Theme.of(context).colorScheme.primary,
      ),
      _ => null,
    };
    final content = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final attachment in message.attachments)
          ChatAttachmentTile(
            attachment: attachment,
            taskId: widget.taskId,
            provider: widget.provider,
            sessionId: widget.sessionId,
          ),
        if (message.text.isNotEmpty)
          ChatMessageContent(text: message.text, isUser: isUser),
      ],
    );
    final files = widget.taskId == null || message.files.isEmpty
        ? null
        : Wrap(
            spacing: AppSizes.p8,
            runSpacing: AppSizes.p8,
            children: [
              for (final file in message.files)
                ChatFileCard(taskId: widget.taskId!, file: file),
            ],
          );
    void copy() => copyChatText(
      context,
      message.text,
      copiedNotice: context.tr('메시지를 복사했습니다.'),
      failedNotice: context.tr('메시지를 복사하지 못했습니다. 다시 시도해 주세요.'),
    );
    if (isTool) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            key: _summaryKey,
            expanded: _expanded,
            child: TextButton(
              onPressed: _toggleDetails,
              style: TextButton.styleFrom(
                foregroundColor: colors.textSecondary,
                minimumSize: Size(
                  0,
                  message.toolName == null ? AppSizes.minTouchTarget : 39,
                ),
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
              ),
              child: Row(
                children: [
                  ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: MediaQuery.sizeOf(context).width * 0.24,
                    ),
                    child: Text(
                      _toolDisplayName(message) ?? label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: monoStyle(
                        fontSize: 11,
                        fontWeight: FontWeight.w600,
                        color: colors.textPrimary,
                      ),
                    ),
                  ),
                  const SizedBox(width: 5),
                  Expanded(
                    child: Text(
                      message.toolActivity?.subject ??
                          message.text.trimLeft().split('\n').first,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
                  if (status != null) ...[
                    Icon(status.$1, color: status.$3, size: 12),
                    Text(
                      context.tr(status.$2),
                      style: Theme.of(context).textTheme.labelSmall?.copyWith(
                        color: message.toolStatus == 'failed'
                            ? status.$3
                            : colors.textSecondary,
                      ),
                    ),
                  ],
                  Icon(
                    _expanded ? Icons.expand_more : Icons.chevron_right,
                    size: 14,
                  ),
                ],
              ),
            ),
          ),
          if (_expanded)
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              decoration: BoxDecoration(
                color: colors.bgSurface,
                border: Border.all(color: colors.borderDefault),
                borderRadius: BorderRadius.circular(6),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (message.toolActivity case final activity?
                      when activity.commands.isNotEmpty)
                    ChatShellDetail(activity: activity, fullText: message.text)
                  else
                    content,
                  Row(
                    children: [
                      if (time != null) _MessageTime(time),
                      const Spacer(),
                      IconButton(
                        tooltip: context.tr('메시지 복사'),
                        icon: const Icon(Icons.copy_outlined, size: 16),
                        onPressed: copy,
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ?files,
        ],
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 16),
      child: Align(
        alignment: isUser ? Alignment.centerRight : Alignment.centerLeft,
        child: FractionallySizedBox(
          widthFactor: isUser ? 0.88 : 1,
          child: Tooltip(
            message: context.tr('메시지 복사'),
            triggerMode: TooltipTriggerMode.manual,
            child: GestureDetector(
              onLongPress: copy,
              child: Semantics(
                customSemanticsActions: {
                  CustomSemanticsAction(label: context.tr('메시지 복사')): copy,
                },
                child: Column(
                  crossAxisAlignment: isUser
                      ? CrossAxisAlignment.end
                      : CrossAxisAlignment.start,
                  children: [
                    InkWell(
                      onTap: copy,
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (!isUser) ...[
                            ChatProviderBadge(
                              message.role == 'assistant'
                                  ? widget.provider
                                  : '',
                            ),
                            const SizedBox(width: 6),
                          ],
                          Flexible(
                            child: Text(
                              label,
                              overflow: TextOverflow.ellipsis,
                              style: Theme.of(context).textTheme.bodySmall
                                  ?.copyWith(fontWeight: FontWeight.w600),
                            ),
                          ),
                          if (time != null) ...[
                            const SizedBox(width: 6),
                            _MessageTime(time),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(height: 6),
                    Container(
                      width: isUser ? null : double.infinity,
                      padding: isUser
                          ? const EdgeInsets.symmetric(
                              horizontal: 13,
                              vertical: 11,
                            )
                          : null,
                      decoration: isUser
                          ? BoxDecoration(
                              color: colors.buttonNeutral,
                              borderRadius: const BorderRadius.only(
                                topLeft: Radius.circular(14),
                                topRight: Radius.circular(14),
                                bottomLeft: Radius.circular(14),
                                bottomRight: Radius.circular(4),
                              ),
                            )
                          : null,
                      child: content,
                    ),
                    ?files,
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _MessageTime extends StatelessWidget {
  const _MessageTime(this.time);
  final DateTime time;
  @override
  Widget build(BuildContext context) {
    final clock = MaterialLocalizations.of(context)
        .formatTimeOfDay(TimeOfDay.fromDateTime(time));
    final hh = time.hour.toString().padLeft(2, '0');
    final mm = time.minute.toString().padLeft(2, '0');
    return Tooltip(
      message: '${time.year}. ${time.month}. ${time.day}. $hh:$mm',
      child: Text(
        clock,
        style: Theme.of(context).textTheme.labelSmall?.copyWith(fontSize: 10),
      ),
    );
  }
}
