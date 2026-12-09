import 'package:flutter/material.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../domain/chat_history.dart';
import 'chat_message_tile.dart';

/// 하위 에이전트 대화 전체를 읽기 전용 시트로 연다(데스크탑 `SubAgentSheet`).
/// `load`는 최신순 메시지를 돌려주고, 시트는 오래된 것부터 보인다. 실패하면 찾지 못했다는 안내를 보인다
Future<void> showChatSubAgentSheet(
  BuildContext context, {
  required String title,
  required String provider,
  required Future<List<ChatMessage>> Function() load,
}) => showModalBottomSheet<void>(
  context: context,
  isScrollControlled: true,
  useSafeArea: true,
  showDragHandle: true,
  backgroundColor: context.colors.bgSurface,
  builder: (_) =>
      ChatSubAgentSheet(title: title, provider: provider, load: load),
);

class ChatSubAgentSheet extends StatefulWidget {
  const ChatSubAgentSheet({
    required this.title,
    required this.provider,
    required this.load,
    super.key,
  });
  final String title, provider;
  final Future<List<ChatMessage>> Function() load;

  @override
  State<ChatSubAgentSheet> createState() => _ChatSubAgentSheetState();
}

class _ChatSubAgentSheetState extends State<ChatSubAgentSheet> {
  late final Future<List<ChatMessage>> _messages = widget.load();

  @override
  Widget build(BuildContext context) {
    final secondary = Theme.of(
      context,
    ).textTheme.bodyMedium?.copyWith(color: context.colors.textSecondary);
    Widget status(String text) => Padding(
      padding: const EdgeInsets.all(AppSizes.p24),
      child: Center(child: Text(text, style: secondary)),
    );
    return Semantics(
      identifier: 'chat-sub-agent-sheet',
      label: widget.title,
      child: SizedBox(
        height: MediaQuery.sizeOf(context).height * 0.8,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(
                AppSizes.p16,
                0,
                AppSizes.p8,
                AppSizes.p8,
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      widget.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                  ),
                  IconButton(
                    tooltip: context.tr('닫기'),
                    onPressed: () => Navigator.of(context).pop(),
                    icon: const Icon(Icons.close),
                  ),
                ],
              ),
            ),
            Divider(height: 1, color: context.colors.borderDefault),
            Expanded(
              child: FutureBuilder<List<ChatMessage>>(
                future: _messages,
                builder: (context, snapshot) {
                  if (snapshot.connectionState != ConnectionState.done) {
                    return status(context.tr('하위 대화를 읽는 중…'));
                  }
                  final messages = snapshot.data;
                  if (snapshot.hasError || messages == null) {
                    return status(context.tr('하위 대화 기록을 찾지 못했습니다'));
                  }
                  if (messages.isEmpty) {
                    return status(context.tr('하위 대화에 메시지가 없습니다'));
                  }
                  final chronological = messages.reversed.toList();
                  return ListView.builder(
                    padding: const EdgeInsets.all(AppSizes.p16),
                    itemCount: chronological.length,
                    itemBuilder: (context, index) => ChatMessageTile(
                      message: chronological[index],
                      provider: widget.provider,
                    ),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}
