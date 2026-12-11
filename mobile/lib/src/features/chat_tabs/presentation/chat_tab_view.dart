import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../chat_history/domain/chat_history.dart';
import '../../chat_history/presentation/chat_message_tile.dart';
import '../../chat_history/presentation/chat_transcript_rows.dart';
import '../../pane_chat/presentation/pane_chat_transcript_list.dart';
import '../application/chat_tabs_controller.dart';
import '../domain/chat_agent_settings.dart';
import '../domain/chat_tab.dart';
import 'chat_agent_settings_sheet.dart';

/// 탭과 CLI 선택 칩이 CLI를 구분하는 색. 데스크탑 채팅 탭의 아이콘 색과 같다
Color chatTabProviderColor(ChatTabProvider provider) => switch (provider) {
  ChatTabProvider.claude => AppColors.agentClaude,
  ChatTabProvider.codex => AppColors.agentCodex,
};

/// 데스크탑 New chat 탭의 대화. 터미널 없이 데스크탑이 띄운 CLI와 주고받고, 대화는 pane 채팅과 같은 줄로 그린다.
/// 첫 메시지 전에는 위에 CLI 선택 줄을 두고, 대화가 시작되면 그 CLI에 묶인다
class ChatTabView extends ConsumerStatefulWidget {
  const ChatTabView({required this.tab, super.key});
  final ChatTab tab;

  @override
  ConsumerState<ChatTabView> createState() => _ChatTabViewState();
}

class _ChatTabViewState extends ConsumerState<ChatTabView> {
  final _input = TextEditingController();
  bool _isChangingProvider = false;

  ChatTabTarget get _target =>
      (taskId: widget.tab.taskId, tabId: widget.tab.id);

  @override
  void dispose() {
    _input.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    final text = _input.text;
    if (text.trim().isEmpty) return;
    _input.clear();
    final isSent = await ref
        .read(chatTabChatProvider(_target).notifier)
        .send(text);
    // 보내지 못했으면 적은 글을 돌려놓아 다시 보낼 수 있게 한다
    if (!isSent && mounted && _input.text.isEmpty) _input.text = text;
  }

  Future<void> _changeProvider(ChatTabProvider provider) async {
    if (_isChangingProvider || provider == widget.tab.provider) return;
    setState(() => _isChangingProvider = true);
    try {
      await ref
          .read(chatTabsProvider(widget.tab.taskId).notifier)
          .setProvider(widget.tab.id, provider);
    } catch (_) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(context.tr('CLI를 바꾸지 못했습니다. 잠시 뒤 다시 시도해 주세요.')),
          ),
        );
      }
    } finally {
      if (mounted) setState(() => _isChangingProvider = false);
    }
  }

  /// 첫 메시지 전 탭은 대화가 비어 있다는 것을 이미 안다. 대화를 읽는 동안 이것을 그려 본문이 불러오는 표시로 바뀌지 않게 한다
  ChatTabChatState? get _knownEmptyChat => widget.tab.isDraft
      ? ChatTabChatState(
          snapshot: ChatTabSnapshot(
            tab: widget.tab,
            isWorking: widget.tab.isWorking,
            messages: const [],
          ),
        )
      : null;

  @override
  Widget build(BuildContext context) {
    final provider = chatTabChatProvider(_target);
    final chat = ref.watch(provider);
    // 다시 읽는 동안에는 가진 대화를 그대로 두어 본문이 불러오는 표시와 번갈아 보이지 않게 한다
    return chat.when(
      skipLoadingOnReload: true,
      loading: () => switch (_knownEmptyChat) {
        final emptyChat? => _buildChat(context, emptyChat),
        null => const Center(child: CircularProgressIndicator()),
      },
      error: (_, _) => Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(context.tr('채팅을 불러오지 못했습니다.')),
            TextButton(
              onPressed: () => ref.invalidate(provider),
              child: Text(context.tr('다시 확인')),
            ),
          ],
        ),
      ),
      data: (state) => _buildChat(context, state),
    );
  }

  Widget _buildChat(BuildContext context, ChatTabChatState state) {
    final notifier = ref.read(chatTabChatProvider(_target).notifier);
    final snapshot = state.snapshot;
    final notices = [?state.readError, ?snapshot.error, ?state.actionError];
    return Column(
      children: [
        if (widget.tab.isDraft && snapshot.messages.isEmpty)
          _ProviderChooser(
            current: widget.tab.provider,
            isEnabled: !_isChangingProvider && !state.isActing,
            onChanged: _changeProvider,
          ),
        for (final notice in notices) _ChatTabNotice(text: context.tr(notice)),
        Expanded(
          child: _ChatTabTranscript(
            tab: widget.tab,
            messages: snapshot.messages,
            pendingPrompt: state.pendingPrompt,
            isWorking: snapshot.isWorking || state.pendingPrompt != null,
          ),
        ),
        if (snapshot.approval case final approval?)
          _ApprovalCard(
            approval: approval,
            isEnabled: !state.isActing,
            onAnswer: (isAllowed) =>
                unawaited(notifier.answerApproval(isAllowed: isAllowed)),
          ),
        _ChatTabComposer(
          input: _input,
          agentSettings: widget.tab.agentSettings,
          onOpenAgentSettings: () =>
              unawaited(showChatAgentSettingsSheet(context, widget.tab)),
          canSend: state.canSend,
          isWorking: snapshot.isWorking,
          canInterrupt: !state.isActing,
          onSend: () => unawaited(_send()),
          onInterrupt: () => unawaited(notifier.interrupt()),
        ),
      ],
    );
  }
}

class _ProviderChooser extends StatelessWidget {
  const _ProviderChooser({
    required this.current,
    required this.isEnabled,
    required this.onChanged,
  });
  final ChatTabProvider current;
  final bool isEnabled;
  final ValueChanged<ChatTabProvider> onChanged;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(
      AppSizes.p12,
      AppSizes.p8,
      AppSizes.p12,
      0,
    ),
    child: Row(
      children: [
        Text(
          'CLI',
          style: Theme.of(context).textTheme.bodySmall
              ?.copyWith(color: context.colors.textSecondary),
        ),
        const SizedBox(width: AppSizes.p8),
        for (final provider in ChatTabProvider.values) ...[
          Semantics(
            identifier: 'chat-tab-provider-${provider.name}',
            // 선택 표시는 칩 배경으로 충분하다. 체크 표시를 켜 두면 CLI 색 점 위에 겹쳐 그려진다
            child: ChoiceChip(
              showCheckmark: false,
              avatar: CircleAvatar(
                radius: 4,
                backgroundColor: chatTabProviderColor(provider),
              ),
              label: Text(provider.label),
              selected: provider == current,
              onSelected: isEnabled ? (_) => onChanged(provider) : null,
            ),
          ),
          const SizedBox(width: AppSizes.p8),
        ],
      ],
    ),
  );
}

class _ChatTabTranscript extends StatelessWidget {
  const _ChatTabTranscript({
    required this.tab,
    required this.messages,
    required this.pendingPrompt,
    required this.isWorking,
  });
  final ChatTab tab;
  final List<ChatMessage> messages;
  final String? pendingPrompt;
  final bool isWorking;

  @override
  Widget build(BuildContext context) {
    final pending = pendingPrompt;
    if (messages.isEmpty && pending == null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(AppSizes.p24),
          child: Text(
            context.tr('{provider}에게 첫 메시지를 보내 대화를 시작하세요.', {
              'provider': tab.provider.label,
            }),
            textAlign: TextAlign.center,
          ),
        ),
      );
    }
    final rows = chatTranscriptRows(messages);
    final leading = <Widget>[
      if (isWorking)
        const AgentWorkingIndicator(key: ValueKey('chat-tab-working')),
      if (pending != null)
        Opacity(
          key: const ValueKey('chat-tab-pending'),
          opacity: 0.6,
          child: ChatMessageTile(
            message: ChatMessage(role: 'user', text: pending),
            provider: tab.provider.name,
          ),
        ),
    ];
    final entryIndexes = {
      for (var index = 0; index < rows.length; index++)
        rows[index].key: leading.length + index,
    };
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: AppSizes.tabletBreakpoint),
        child: ListView.builder(
          key: PageStorageKey('chat-tab-transcript:${tab.id}'),
          reverse: true,
          findChildIndexCallback: (key) => entryIndexes[key],
          padding: const EdgeInsets.all(AppSizes.p12),
          itemCount: leading.length + rows.length,
          itemBuilder: (context, index) => index < leading.length
              ? leading[index]
              : rows[index - leading.length].render(
                  provider: tab.provider.name,
                  taskId: tab.taskId,
                  sessionId: tab.conversationId,
                ),
        ),
      ),
    );
  }
}

class _ApprovalCard extends StatelessWidget {
  const _ApprovalCard({
    required this.approval,
    required this.isEnabled,
    required this.onAnswer,
  });
  final ChatTabApproval approval;
  final bool isEnabled;
  final ValueChanged<bool> onAnswer;

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'chat-tab-approval',
    container: true,
    child: Container(
      width: double.infinity,
      margin: const EdgeInsets.symmetric(
        horizontal: AppSizes.p12,
        vertical: AppSizes.p4,
      ),
      padding: const EdgeInsets.all(AppSizes.p12),
      decoration: BoxDecoration(
        color: context.colors.bgSurface,
        border: Border.all(color: AppColors.brandPrimary),
        borderRadius: BorderRadius.circular(AppSizes.radiusLg),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(approval.title, style: Theme.of(context).textTheme.titleSmall),
          if (approval.detail.isNotEmpty) ...[
            const SizedBox(height: AppSizes.p8),
            ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 160),
              child: SingleChildScrollView(
                child: SelectableText(approval.detail, style: monoStyle()),
              ),
            ),
          ],
          const SizedBox(height: AppSizes.p8),
          // 앱 테마의 버튼은 가로를 꽉 채우므로 두 버튼이 줄을 나눠 갖는다
          Row(
            children: [
              Expanded(
                child: Semantics(
                  identifier: 'chat-tab-deny',
                  child: OutlinedButton(
                    onPressed: isEnabled ? () => onAnswer(false) : null,
                    child: Text(context.tr('거절')),
                  ),
                ),
              ),
              const SizedBox(width: AppSizes.p8),
              Expanded(
                child: Semantics(
                  identifier: 'chat-tab-allow',
                  child: FilledButton(
                    onPressed: isEnabled ? () => onAnswer(true) : null,
                    child: Text(context.tr('허용')),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    ),
  );
}

class _ChatTabComposer extends StatelessWidget {
  const _ChatTabComposer({
    required this.input,
    required this.agentSettings,
    required this.onOpenAgentSettings,
    required this.canSend,
    required this.isWorking,
    required this.canInterrupt,
    required this.onSend,
    required this.onInterrupt,
  });
  final TextEditingController input;

  /// 이 기능을 모르는 데스크탑이면 null이고, 설정 버튼을 숨긴다
  final ChatAgentSettings? agentSettings;
  final VoidCallback onOpenAgentSettings;
  final bool canSend;
  final bool isWorking;
  final bool canInterrupt;
  final VoidCallback onSend;
  final VoidCallback onInterrupt;

  @override
  Widget build(BuildContext context) => SafeArea(
    top: false,
    child: Padding(
      padding: const EdgeInsets.fromLTRB(
        AppSizes.p12,
        AppSizes.p4,
        AppSizes.p4,
        AppSizes.p8,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (agentSettings case final settings?)
            _AgentSettingsButton(
              settings: settings,
              onPressed: onOpenAgentSettings,
            ),
          _buildInputRow(context),
        ],
      ),
    ),
  );

  Widget _buildInputRow(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.end,
    children: [
      Expanded(
        child: Semantics(
          identifier: 'chat-tab-input',
          child: TextField(
            controller: input,
            minLines: 1,
            maxLines: 6,
            textInputAction: TextInputAction.newline,
            decoration: InputDecoration(
              hintText: context.tr(isWorking ? '응답을 만드는 중입니다…' : '메시지를 입력하세요'),
            ),
          ),
        ),
      ),
      if (isWorking)
        Semantics(
          identifier: 'chat-tab-interrupt',
          child: IconButton(
            tooltip: context.tr('중단'),
            onPressed: canInterrupt ? onInterrupt : null,
            icon: const Icon(Icons.stop_circle_outlined),
            constraints: const BoxConstraints(
              minWidth: AppSizes.minTouchTarget,
              minHeight: AppSizes.minTouchTarget,
            ),
          ),
        )
      else
        Semantics(
          identifier: 'chat-tab-send',
          child: ListenableBuilder(
            listenable: input,
            builder: (context, _) => IconButton(
              tooltip: context.tr('보내기'),
              onPressed: canSend && input.text.trim().isNotEmpty
                  ? onSend
                  : null,
              icon: const Icon(Icons.send),
              constraints: const BoxConstraints(
                minWidth: AppSizes.minTouchTarget,
                minHeight: AppSizes.minTouchTarget,
              ),
            ),
          ),
        ),
    ],
  );
}

/// 입력창 위의 설정 버튼. 대화 중에도 눌러 모델·사고 강도·권한 모드를 바꾼다
class _AgentSettingsButton extends StatelessWidget {
  const _AgentSettingsButton({required this.settings, required this.onPressed});
  final ChatAgentSettings settings;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final model = settings.model ?? context.tr('기본 모델');
    final label = [model, ?settings.effort].join(' · ');
    return Semantics(
      identifier: 'chat-tab-agent-settings',
      button: true,
      child: TextButton.icon(
        style: TextButton.styleFrom(
          foregroundColor: context.colors.textSecondary,
          minimumSize: const Size(0, AppSizes.minTouchTarget),
          padding: const EdgeInsets.symmetric(horizontal: AppSizes.p8),
        ),
        onPressed: onPressed,
        icon: const Icon(Icons.tune, size: 18),
        label: Text(label),
      ),
    );
  }
}

class _ChatTabNotice extends StatelessWidget {
  const _ChatTabNotice({required this.text});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(
      horizontal: AppSizes.p16,
      vertical: AppSizes.p4,
    ),
    child: Align(
      alignment: Alignment.centerLeft,
      child: Text(
        text,
        style: Theme.of(context).textTheme.bodySmall
            ?.copyWith(color: AppColors.statusError),
      ),
    ),
  );
}
