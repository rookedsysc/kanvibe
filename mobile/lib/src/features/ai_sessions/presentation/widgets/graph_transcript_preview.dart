import 'package:flutter/material.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../chat_history/domain/chat_history.dart';

class GraphMessagePreview extends StatelessWidget {
  const GraphMessagePreview(this.message, {super.key});

  final ChatMessage message;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final tool = message.toolName != null || message.role == 'tool';
    final label =
        message.toolName ??
        switch (message.role) {
          'user' => context.tr('사용자'),
          'assistant' => context.tr('답변'),
          'tool' => context.tr('도구'),
          _ => message.role,
        };
    final style = theme.textTheme.labelSmall;
    final text = Text(
      message.text,
      maxLines: tool ? 1 : 3,
      overflow: TextOverflow.ellipsis,
      style: theme.textTheme.bodySmall,
    );
    return Container(
      margin: EdgeInsets.only(bottom: 5, left: message.role == 'user' ? 14 : 0),
      padding: const EdgeInsets.symmetric(vertical: 5, horizontal: 7),
      decoration: BoxDecoration(
        color: tool
            ? theme.colorScheme.surfaceContainerLow
            : message.role == 'user'
            ? theme.colorScheme.primaryContainer
            : null,
        borderRadius: BorderRadius.circular(4),
        border: tool ? Border.all(color: theme.dividerColor) : null,
      ),
      child: tool
          ? Row(
              children: [
                const Icon(Icons.build_outlined, size: 12),
                const SizedBox(width: 4),
                Text(label, style: style),
                const SizedBox(width: 4),
                Expanded(child: text),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(label, style: style),
                text,
              ],
            ),
    );
  }
}

class GraphTerminalPreview extends StatelessWidget {
  const GraphTerminalPreview(this.screen, {super.key});
  final String screen;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Container(
      padding: const EdgeInsets.all(7),
      decoration: BoxDecoration(
        color: theme.colorScheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(5),
        border: Border.all(color: theme.dividerColor),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(Icons.terminal, size: 12),
              const SizedBox(width: 4),
              Text(context.tr('터미널 출력'), style: theme.textTheme.labelSmall),
            ],
          ),
          const Divider(height: 12),
          SelectableText(
            screen.isEmpty ? context.tr('출력을 확인할 수 없습니다.') : screen,
            maxLines: 5,
            style: const TextStyle(
              fontFamily: 'monospace',
              fontSize: 11,
              height: 1.4,
            ),
          ),
        ],
      ),
    );
  }
}
