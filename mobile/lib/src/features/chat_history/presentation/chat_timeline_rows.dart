import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../domain/chat_history.dart';
import 'widgets/chat_message_content.dart';

/// 하위 에이전트 대화 전체를 여는 동작(데스크탑 "하위 대화 전체 보기"). 열 수 없는 화면은 넘기지 않는다
typedef OpenSubAgent = void Function(String linkKey, String title);

/// 토큰 수 표시. 1,000 미만은 그대로, 넘으면 반올림한 `k`(데스크탑 `format_token_count`)
String formatTokenCount(int tokens) =>
    tokens < 1000 ? '$tokens' : '${(tokens + 500) ~/ 1000}k';

/// 알림 줄의 읽는 글(데스크탑 `notice_label`)
String chatNoticeLabel(
  BuildContext context,
  ChatNotice notice,
  String text,
) => switch (notice) {
  ChatCompactionNotice(:final trigger, :final preTokens, :final postTokens) => () {
    final label = context.tr(switch (trigger) {
      'auto' => '자동 압축',
      'manual' => '수동 압축',
      _ => '대화 압축',
    });
    if (preTokens == null || postTokens == null) return label;
    return '$label · ${formatTokenCount(preTokens)} → ${formatTokenCount(postTokens)}';
  }(),
  ChatMessageNotice(:final level) => '${_levelLabel(context, level)}: $text',
  ChatInterruptedNotice() => context.tr('사용자가 중단함'),
};

String _levelLabel(BuildContext context, ChatNoticeLevel level) =>
    context.tr(switch (level) {
      ChatNoticeLevel.info => '안내',
      ChatNoticeLevel.warning => '경고',
      ChatNoticeLevel.error => '오류',
    });

/// 압축 구분선, 알림·경고·오류 줄, 흐린 중단 줄. 색만으로 알리지 않고 아이콘과 단계 이름을 함께 둔다
class ChatNoticeRow extends StatelessWidget {
  const ChatNoticeRow({required this.notice, required this.text, super.key});
  final ChatNotice notice;
  final String text;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final label = chatNoticeLabel(context, notice, text);
    final small = Theme.of(context).textTheme.bodySmall;
    if (notice is ChatCompactionNotice) {
      final rule = Expanded(child: Divider(color: colors.borderDefault));
      return Semantics(
        label: label,
        child: ExcludeSemantics(
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: AppSizes.p8),
            child: Row(
              children: [
                rule,
                const SizedBox(width: AppSizes.p8),
                Icon(Icons.unfold_less, size: 14, color: colors.textSecondary),
                const SizedBox(width: 4),
                Text(
                  label,
                  style: small?.copyWith(color: colors.textSecondary),
                ),
                const SizedBox(width: AppSizes.p8),
                rule,
              ],
            ),
          ),
        ),
      );
    }
    final (icon, color) = switch (notice) {
      ChatMessageNotice(level: ChatNoticeLevel.error) => (
        Icons.error_outline,
        AppColors.statusError,
      ),
      ChatMessageNotice(level: ChatNoticeLevel.warning) => (
        Icons.warning_amber,
        AppColors.statusProgress,
      ),
      ChatMessageNotice() => (Icons.info_outline, colors.textSecondary),
      _ => (Icons.stop_circle_outlined, colors.textSecondary),
    };
    final level = notice is ChatMessageNotice
        ? _levelLabel(context, (notice as ChatMessageNotice).level)
        : null;
    return Semantics(
      label: label,
      child: ExcludeSemantics(
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(icon, size: 14, color: color),
              const SizedBox(width: 6),
              if (level != null) ...[
                Text(level, style: small?.copyWith(color: color)),
                const SizedBox(width: 6),
              ],
              Expanded(
                child: Text(
                  level == null ? label : text,
                  style: small?.copyWith(color: colors.textSecondary),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// 할 일 제목("할 일 1/3")
String chatTodoTitle(BuildContext context, List<ChatTodoItem> items) {
  final done = items
      .where((item) => item.status == ChatTodoStatus.completed)
      .length;
  return context.tr('할 일 {done}/{total}', {
    'done': done,
    'total': items.length,
  });
}

/// 앞 목록과 비교한 변화 줄 글(데스크탑 `todo_change_label`). 글이 같은 항목끼리 맞춘다
String chatTodoChangeLabel(
  BuildContext context,
  List<ChatTodoItem> previous,
  List<ChatTodoItem> items,
) {
  final completed = <String>[], started = <String>[], added = <String>[];
  for (final item in items) {
    final before = previous.where((old) => old.text == item.text).firstOrNull;
    if (before == null) {
      added.add(item.text);
    } else if (item.status != before.status) {
      if (item.status == ChatTodoStatus.completed) completed.add(item.text);
      if (item.status == ChatTodoStatus.inProgress) started.add(item.text);
    }
  }
  return [
    for (final text in completed) context.tr("'{text}' 끝남", {'text': text}),
    for (final text in started) context.tr("'{text}' 시작", {'text': text}),
    for (final text in added) context.tr("'{text}' 추가", {'text': text}),
    chatTodoTitle(context, items),
  ].join(' · ');
}

/// 할 일 전체 카드
class ChatTodoCard extends StatelessWidget {
  const ChatTodoCard({required this.items, super.key});
  final List<ChatTodoItem> items;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final small = Theme.of(context).textTheme.bodySmall;
    return Container(
      margin: const EdgeInsets.only(bottom: AppSizes.p8),
      padding: const EdgeInsets.all(AppSizes.p12),
      decoration: BoxDecoration(
        color: colors.bgSurface,
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        border: Border.all(color: colors.borderDefault),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.checklist, size: 14, color: colors.textSecondary),
              const SizedBox(width: 6),
              Text(
                chatTodoTitle(context, items),
                style: small?.copyWith(color: colors.textSecondary),
              ),
            ],
          ),
          const SizedBox(height: 6),
          for (final item in items)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 2),
              child: Row(
                children: [
                  Icon(
                    switch (item.status) {
                      ChatTodoStatus.completed => Icons.check,
                      ChatTodoStatus.inProgress => Icons.radio_button_checked,
                      ChatTodoStatus.pending => Icons.radio_button_unchecked,
                    },
                    size: 14,
                    color: switch (item.status) {
                      ChatTodoStatus.completed => AppColors.statusDone,
                      ChatTodoStatus.inProgress => AppColors.brandPrimary,
                      ChatTodoStatus.pending => colors.textSecondary,
                    },
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      item.status == ChatTodoStatus.inProgress
                          ? item.activeText ?? item.text
                          : item.text,
                      style: small?.copyWith(
                        color: item.status == ChatTodoStatus.completed
                            ? colors.textSecondary
                            : colors.textPrimary,
                        decoration: item.status == ChatTodoStatus.completed
                            ? TextDecoration.lineThrough
                            : null,
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// 이어진 할 일 호출 덩어리. 처음 나온 목록은 전체 카드, 그 뒤는 누르면 펼쳐지는 변화 한 줄
class ChatTodoUpdate extends StatefulWidget {
  const ChatTodoUpdate({required this.items, this.previous, super.key});
  final List<ChatTodoItem> items;
  final List<ChatTodoItem>? previous;

  @override
  State<ChatTodoUpdate> createState() => _ChatTodoUpdateState();
}

class _ChatTodoUpdateState extends State<ChatTodoUpdate> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final previous = widget.previous;
    if (previous == null) return ChatTodoCard(items: widget.items);
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          expanded: _expanded,
          child: TextButton(
            onPressed: () => setState(() => _expanded = !_expanded),
            style: TextButton.styleFrom(
              foregroundColor: colors.textSecondary,
              alignment: Alignment.centerLeft,
              minimumSize: const Size(0, AppSizes.minTouchTarget),
            ),
            child: Row(
              children: [
                Icon(Icons.checklist, size: 14, color: colors.textSecondary),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    chatTodoChangeLabel(context, previous, widget.items),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ),
                Icon(
                  _expanded ? Icons.expand_more : Icons.chevron_right,
                  size: AppSizes.p16,
                  color: colors.textSecondary,
                ),
              ],
            ),
          ),
        ),
        if (_expanded) ChatTodoCard(items: widget.items),
      ],
    );
  }
}

/// 웹·하위 에이전트·계획 카드. 승인을 기다리는 계획은 처음부터 펼쳐 둔다
class ChatTimelineCard extends StatefulWidget {
  const ChatTimelineCard({
    required this.message,
    required this.detail,
    this.onOpenSubAgent,
    super.key,
  });
  final ChatMessage message;
  final ChatToolDetail detail;
  final OpenSubAgent? onOpenSubAgent;

  @override
  State<ChatTimelineCard> createState() => _ChatTimelineCardState();
}

class _ChatTimelineCardState extends State<ChatTimelineCard> {
  late bool _expanded =
      widget.detail is ChatPlanDetail && widget.message.toolStatus == 'running';

  bool get _isRunning => widget.message.toolStatus == 'running';

  (IconData, String, List<String>) _heading(BuildContext context) {
    switch (widget.detail) {
      case ChatWebDetail(:final url, :final query):
        if (url != null) {
          final rest = url.contains('://') ? url.split('://').last : url;
          final slash = rest.indexOf('/');
          final domain = slash < 0 ? rest : rest.substring(0, slash);
          final path = slash < 0 ? null : rest.substring(slash);
          return (Icons.language, 'Web $domain', [?path]);
        }
        return (Icons.language, 'Web', [?query]);
      case ChatPlanDetail():
        return (
          Icons.map_outlined,
          context.tr('계획'),
          [if (_isRunning) context.tr('승인 대기')],
        );
      case ChatSubAgentDetail(
        :final description,
        :final agentType,
        :final summary,
      ):
        final title = description ?? agentType ?? widget.message.toolName ?? '';
        if (summary == null) {
          return (Icons.smart_toy_outlined, title, [?agentType]);
        }
        final isFinished = summary.isFinished && !_isRunning;
        return (
          Icons.smart_toy_outlined,
          title,
          [
            context.tr(isFinished ? '끝남' : '실행 중'),
            context.tr('도구 {count}개', {'count': summary.toolCount}),
            if (!isFinished) ?summary.lastTool,
          ],
        );
      case ChatTodoDetail():
        return (Icons.checklist, chatTodoTitle(context, const []), const []);
    }
  }

  Widget? _body(BuildContext context) {
    final small = Theme.of(context).textTheme.bodySmall;
    final secondary = context.colors.textSecondary;
    switch (widget.detail) {
      case ChatPlanDetail(:final plan):
        return ChatMessageContent(text: plan, isUser: false);
      case ChatSubAgentDetail(:final summary):
        if (summary == null) return null;
        final answer = summary.isFinished ? summary.lastAnswer : null;
        final text = answer ?? summary.lastTool ?? summary.lastAnswer;
        if (text == null) return null;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              context.tr(
                answer != null || summary.lastTool == null ? '마지막 답' : '마지막 도구',
              ),
              style: small?.copyWith(color: secondary),
            ),
            ChatMessageContent(text: text, isUser: false),
          ],
        );
      case ChatWebDetail(:final url, :final prompt):
        final output =
            widget.message.toolActivity?.outputOf(widget.message.text).trim() ??
            '';
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (prompt != null)
              Text(
                '${context.tr('물은 것')}: $prompt',
                style: small?.copyWith(color: secondary),
              ),
            if (output.isNotEmpty) ...[
              const SizedBox(height: 6),
              Text(output, style: small),
            ],
            if (url != null) ...[
              const SizedBox(height: 6),
              SelectableText(
                url,
                style: small?.copyWith(color: AppColors.brandPrimary),
              ),
            ],
          ],
        );
      case ChatTodoDetail():
        return null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final (icon, title, details) = _heading(context);
    final body = _expanded ? _body(context) : null;
    final detail = widget.detail;
    final linkKey = detail is ChatSubAgentDetail && detail.summary != null
        ? detail.linkKey
        : null;
    final onOpen = widget.onOpenSubAgent;
    final card = Container(
      decoration: BoxDecoration(
        color: colors.bgSurface,
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        border: Border.all(color: colors.borderDefault),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            expanded: _expanded,
            label: [title, ...details].join(' · '),
            child: ExcludeSemantics(
              child: InkWell(
                onTap: () => setState(() => _expanded = !_expanded),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(
                    minHeight: AppSizes.minTouchTarget,
                  ),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: AppSizes.p12,
                    ),
                    child: Row(
                      children: [
                        if (_isRunning)
                          const SizedBox.square(
                            dimension: 12,
                            child: CircularProgressIndicator(strokeWidth: 1.5),
                          )
                        else
                          Icon(
                            _expanded ? Icons.expand_more : Icons.chevron_right,
                            size: 14,
                            color: colors.textSecondary,
                          ),
                        const SizedBox(width: 6),
                        Icon(icon, size: 14, color: colors.textSecondary),
                        const SizedBox(width: 6),
                        Flexible(
                          child: Text(
                            title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall
                                ?.copyWith(color: colors.textPrimary),
                          ),
                        ),
                        if (details.isNotEmpty) ...[
                          const SizedBox(width: 6),
                          Expanded(
                            child: Text(
                              details.join(' · '),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: Theme.of(context).textTheme.bodySmall
                                  ?.copyWith(color: colors.textSecondary),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
          if (body != null)
            Container(
              padding: const EdgeInsets.all(AppSizes.p12),
              decoration: BoxDecoration(
                color: colors.bgPage,
                border: Border(top: BorderSide(color: colors.borderDefault)),
              ),
              child: body,
            ),
        ],
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: AppSizes.p8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          card,
          if (detail is ChatSubAgentDetail && onOpen != null)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: TextButton(
                onPressed: linkKey == null
                    ? null
                    : () => onOpen(linkKey, title),
                child: Text(context.tr('하위 대화 전체 보기')),
              ),
            ),
        ],
      ),
    );
  }
}
