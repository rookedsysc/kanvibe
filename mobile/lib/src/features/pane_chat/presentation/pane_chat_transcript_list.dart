import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../../chat_history/domain/chat_history.dart';
import '../../chat_history/presentation/chat_message_tile.dart';
import '../../chat_history/presentation/chat_sub_agent_sheet.dart';
import '../../chat_history/presentation/chat_transcript_rows.dart';
import '../application/pane_chat_controller.dart';
import '../domain/pane_chat.dart';

/// 현재 CLI의 최근 대화. 최신 메시지가 아래에 오고, 읽던 위치는 새 응답이 와도 움직이지 않는다
class PaneChatTranscriptList extends ConsumerStatefulWidget {
  const PaneChatTranscriptList({
    required this.target,
    required this.snapshot,
    required this.storageKey,
    super.key,
  });

  final PaneChatTarget target;
  final PaneChatSnapshot snapshot;

  /// 같은 CLI의 스크롤 위치만 이어 가도록 연결과 대상 토큰으로 만든 키
  final String storageKey;

  @override
  ConsumerState<PaneChatTranscriptList> createState() =>
      _PaneChatTranscriptListState();
}

class _PaneChatTranscriptListState
    extends ConsumerState<PaneChatTranscriptList> {
  final _scroll = ScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  /// 최신 메시지에서 한 화면 넘게 올라가 있는지.
  ///
  /// CLI 대상이 바뀌는 프레임에는 이전 목록과 새 목록이 함께 붙어 있고, 새 목록은 아직 배치 전이라
  /// 그동안에는 판단하지 않는다.
  bool get _isAwayFromLatest =>
      _scroll.positions.length == 1 &&
      _scroll.position.hasViewportDimension &&
      _scroll.offset > _scroll.position.viewportDimension;

  void _jumpToLatest() {
    if (MediaQuery.disableAnimationsOf(context)) {
      _scroll.jumpTo(0);
    } else {
      _scroll.animateTo(0, duration: Durations.short4, curve: Curves.easeOut);
    }
  }

  void _keepReadingPosition() {
    if (!_scroll.hasClients) return;
    final offset = _scroll.offset;
    final extent = _scroll.position.maxScrollExtent;
    if (offset <= AppSizes.minTouchTarget) return;
    // Reverse lists grow beneath the reader when a live response arrives.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients || _scroll.offset != offset) return;
      _scroll.jumpTo(
        (offset + _scroll.position.maxScrollExtent - extent).clamp(
          0.0,
          _scroll.position.maxScrollExtent,
        ),
      );
    });
  }

  @override
  void didUpdateWidget(PaneChatTranscriptList oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.snapshot != widget.snapshot) _keepReadingPosition();
  }

  /// 하위 에이전트 카드의 "하위 대화 전체 보기". 이 CLI를 가리키는 토큰과 호출 열쇠로 데스크탑에 묻는다
  void _openSubAgent(String linkKey, String title) {
    final snapshot = widget.snapshot;
    final targetToken = snapshot.targetToken;
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    final client = ref.read(desktopClientProvider);
    showChatSubAgentSheet(
      context,
      title: title,
      provider: snapshot.provider ?? 'AI',
      load: () async {
        if (connection == null || targetToken == null) {
          throw StateError('no pane target');
        }
        return client.getPaneChatSubAgentMessages(
          connection,
          widget.target.taskId,
          targetToken,
          linkKey,
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final snapshot = widget.snapshot;
    final messages = snapshot.transcript.messages;
    final pendingPrompt = ref.watch(
      paneChatPendingPromptProvider(widget.target),
    );
    if (messages.isEmpty && pendingPrompt == null) {
      return const Center(child: Text('현재 CLI에 첫 메시지를 보내세요.'));
    }
    final isAgentWorking =
        snapshot.canSend &&
        ref.watch(paneChatAgentWorkingProvider(widget.target));
    final rows = chatTranscriptRows(messages);
    final workingIndex = isAgentWorking ? 0 : -1;
    final pendingIndex = pendingPrompt == null ? -1 : (isAgentWorking ? 1 : 0);
    final firstRow = (isAgentWorking ? 1 : 0) + (pendingPrompt == null ? 0 : 1);
    final rowCount = firstRow + rows.length;
    final entryIndexes = {
      for (var index = 0; index < rows.length; index++)
        rows[index].key: firstRow + index,
    };
    final provider = snapshot.provider ?? 'AI';
    return Stack(
      children: [
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              maxWidth: AppSizes.tabletBreakpoint,
            ),
            child: ListView.builder(
              key: PageStorageKey('pane-chat-transcript:${widget.storageKey}'),
              findChildIndexCallback: (key) => entryIndexes[key],
              controller: _scroll,
              reverse: true,
              shrinkWrap: true,
              padding: const EdgeInsets.fromLTRB(
                AppSizes.p12,
                AppSizes.p16,
                AppSizes.p12,
                AppSizes.p16,
              ),
              itemCount:
                  rowCount + (snapshot.transcript.nextCursor != null ? 1 : 0),
              itemBuilder: (context, index) {
                if (index == rowCount) {
                  return const Padding(
                    padding: EdgeInsets.all(AppSizes.p16),
                    child: Text('최근 대화를 표시합니다. 이전 대화는 채팅 History에서 볼 수 있습니다.'),
                  );
                }
                if (index == workingIndex) {
                  return const AgentWorkingIndicator(
                    key: ValueKey('pane-chat-working'),
                  );
                }
                if (index == pendingIndex) {
                  return Semantics(
                    key: const ValueKey('pane-chat-pending'),
                    identifier: 'pane-chat-pending',
                    child: Opacity(
                      opacity: 0.6,
                      child: ChatMessageTile(
                        message: ChatMessage(
                          role: 'user',
                          text: pendingPrompt!,
                        ),
                        provider: provider,
                      ),
                    ),
                  );
                }
                return rows[index - firstRow].render(
                  provider: provider,
                  taskId: widget.target.taskId,
                  sessionId: snapshot.transcript.sessionId,
                  onOpenSubAgent: _openSubAgent,
                );
              },
            ),
          ),
        ),
        Positioned(
          bottom: AppSizes.p16,
          right: AppSizes.p16,
          // 스크롤할 때마다 목록 전체를 다시 그리지 않도록 버튼만 스크롤을 듣는다
          child: ListenableBuilder(
            listenable: _scroll,
            builder: (context, _) => _isAwayFromLatest
                ? IconButton.filledTonal(
                    tooltip: '최신 메시지로 이동',
                    style: IconButton.styleFrom(
                      backgroundColor: context.colors.bgSurface,
                      foregroundColor: context.colors.textPrimary,
                    ),
                    onPressed: _jumpToLatest,
                    icon: const Icon(Icons.arrow_downward),
                  )
                : const SizedBox.shrink(),
          ),
        ),
      ],
    );
  }
}

/// 보낸 메시지를 에이전트가 처리하는 동안 대화 맨 아래에 붙는 표시.
///
/// Claude 데스크톱 앱처럼 아이콘이 숨 쉬듯 깜빡이고 경과 초가 올라가, 기록이 아직 늘지 않아도 일이 진행 중임을 알 수 있다.
/// 애니메이션 줄이기를 켠 기기에서는 깜빡이지 않는다.
class AgentWorkingIndicator extends StatefulWidget {
  const AgentWorkingIndicator({super.key});

  @override
  State<AgentWorkingIndicator> createState() => _AgentWorkingIndicatorState();
}

class _AgentWorkingIndicatorState extends State<AgentWorkingIndicator>
    with SingleTickerProviderStateMixin {
  static const _pulseDuration = Duration(milliseconds: 900);
  static const _dimmestOpacity = 0.35;

  late final AnimationController _pulse = AnimationController(
    vsync: this,
    duration: _pulseDuration,
    lowerBound: _dimmestOpacity,
  );
  late final Timer _elapsedTicker;
  int _elapsedSeconds = 0;

  @override
  void initState() {
    super.initState();
    _elapsedTicker = Timer.periodic(
      const Duration(seconds: 1),
      (_) => setState(() => _elapsedSeconds++),
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      _pulse.value = 1;
    } else if (!_pulse.isAnimating) {
      _pulse.repeat(reverse: true);
    }
  }

  @override
  void dispose() {
    _elapsedTicker.cancel();
    _pulse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final style = Theme.of(context).textTheme.bodySmall
        ?.copyWith(color: context.colors.textSecondary);
    return Semantics(
      identifier: 'pane-chat-working',
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: AppSizes.p8),
        child: Row(
          children: [
            FadeTransition(
              opacity: _pulse,
              child: const Icon(
                Icons.auto_awesome,
                size: AppSizes.p16,
                color: AppColors.brandPrimary,
              ),
            ),
            const SizedBox(width: AppSizes.p8),
            Text(context.tr('작업 중…'), style: style),
            if (_elapsedSeconds > 0) ...[
              const SizedBox(width: AppSizes.p8),
              Text(
                context.tr('{seconds}초', {'seconds': _elapsedSeconds}),
                style: style,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
