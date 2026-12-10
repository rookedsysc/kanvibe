import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/l10n/app_localizations.dart';
import '../application/pane_chat_composer_controller.dart';
import '../application/pane_chat_controller.dart';
import '../domain/pane_chat.dart';
import 'pane_chat_composer.dart';
import 'pane_chat_model_settings_card.dart';
import 'pane_chat_transcript_list.dart';

class PaneChatView extends ConsumerStatefulWidget {
  const PaneChatView({
    required this.target,
    required this.onReturnToTerminal,
    this.isActive = true,
    super.key,
  });
  final PaneChatTarget target;
  final VoidCallback onReturnToTerminal;
  final bool isActive;

  @override
  ConsumerState<PaneChatView> createState() => _PaneChatViewState();
}

class _PaneChatViewState extends ConsumerState<PaneChatView> {
  bool _showCli = false;

  bool _showsModelSettings = false;

  /// 컨트롤러에 마지막으로 알린 CLI 화면 표시 여부
  bool _reportedShowScreen = false;

  @override
  void initState() {
    super.initState();
    _synchronizeActivity();
  }

  @override
  void didUpdateWidget(PaneChatView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.isActive != widget.isActive) _synchronizeActivity();
  }

  void _synchronizeActivity() {
    final active = widget.isActive;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && widget.isActive == active) {
        ref.read(paneChatProvider(widget.target).notifier).setActive(active);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final provider = paneChatProvider(widget.target);
    final chat = ref.watch(provider);
    return chat.when(
      loading: () => const Center(child: CircularProgressIndicator()),
      error: (_, _) => Center(
        child: Padding(
          padding: const EdgeInsets.all(AppSizes.p24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('현재 pane의 CLI를 확인하지 못했습니다.'),
              TextButton(
                onPressed: () => ref.invalidate(provider),
                child: const Text('다시 확인'),
              ),
              TextButton(
                onPressed: widget.onReturnToTerminal,
                child: const Text('터미널로 돌아가기'),
              ),
            ],
          ),
        ),
      ),
      data: (state) {
        final snapshot = state.snapshot;
        final notifier = ref.read(provider.notifier);
        final showScreen = _showCli || !snapshot.transcript.available;
        final conversationKey =
            snapshot.conversationKey ?? snapshot.targetToken;
        final draftKey = '${state.connectionId}:$conversationKey';
        final importedInputDraft = conversationKey == null
            ? null
            : ref.watch(
                paneChatComposerProvider((
                  connectionId: state.connectionId,
                  taskId: widget.target.taskId,
                  paneId: widget.target.paneId,
                  conversationKey: conversationKey,
                )).select((composer) => composer.importedInputDraft),
              );
        final hasImportedInputDraft = snapshot.hasImportedInputDraft(
          importedInputDraft,
        );
        // 현재 모델을 알아야 고를 수 있는 옵션이 정해진다. 모르면 CLI의 선택기를 여는 예전 방식으로 둔다
        final modelSettings = snapshot.modelSettings?.currentModel == null
            ? null
            : snapshot.modelSettings;
        if (showScreen != _reportedShowScreen) {
          _reportedShowScreen = showScreen;
          // 빌드 중에는 구독을 바꿀 수 없어 프레임이 끝난 뒤에 알린다
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (mounted) notifier.setWantsScreen(showScreen);
          });
        }
        return LayoutBuilder(
          builder: (context, constraints) {
            final compact =
                constraints.maxHeight < 360 &&
                (showScreen ||
                    !snapshot.canSend ||
                    state.actionError != null ||
                    state.readError != null ||
                    snapshot.inputState != PaneChatInputState.ready);
            final body = Column(
              mainAxisSize: compact ? MainAxisSize.min : MainAxisSize.max,
              children: [
                if (state.readError != null)
                  _PaneChatNotice(
                    text: state.readError!,
                    action: '다시 확인',
                    onAction: state.isRefreshing ? null : notifier.refresh,
                  ),
                if (state.actionError != null)
                  _PaneChatNotice(
                    text: state.actionError!,
                    action: state.canRetryAction ? '다시 시도' : null,
                    onAction: state.canControl ? notifier.retryAction : null,
                  ),
                if (!snapshot.canSend)
                  _PaneChatNotice(
                    text: switch (snapshot.reason) {
                      'no-foreground-ai-cli' => '이 pane에서 실행 중인 AI CLI가 없습니다. 터미널에서 Claude 또는 Codex를 실행하세요.',
                      'process-inspection-unavailable' =>
                        '실행 중인 CLI를 확인할 수 없습니다. 다시 확인해 주세요.',
                      'codex-thread-unconfirmed' => 'Codex가 공유 백그라운드 서버(데몬)로 실행되어 이 터미널의 대화를 확인할 수 없습니다. 데스크톱 채팅 화면에서 \'대화 ID 표시\'를 누르거나, 터미널에서 codex --no-daemon으로 다시 실행한 뒤 첫 메시지를 보내 주세요.',
                      'codex-thread-input-busy' => 'Codex가 작업 중이거나 입력란이 비어 있지 않아 아직 연결하지 못했습니다. 작업이나 입력을 마치면 다시 확인합니다.',
                      'transcript-read-failed' =>
                        '대화 기록을 읽지 못했습니다. 다시 시도하거나 같은 터미널에서 계속해 주세요.',
                      _ => '현재 pane에 연결할 수 없습니다. 터미널 상태를 확인해 주세요.',
                    },
                    action: '터미널로 돌아가기',
                    onAction: widget.onReturnToTerminal,
                  )
                else if (hasImportedInputDraft)
                  _PaneChatNotice(
                    text: context.tr(
                      '터미널 입력줄의 초안을 가져왔습니다. 보내면 터미널의 초안은 지워집니다.',
                    ),
                  )
                else if (snapshot.inputState != PaneChatInputState.ready &&
                    !snapshot.composer.canSendWhileBusy)
                  _PaneChatNotice(
                    text: snapshot.inputState == PaneChatInputState.occupied
                        ? 'CLI에서 응답을 기다리고 있습니다. CLI 버튼으로 현재 화면을 확인하세요.'
                        : 'CLI 입력 상태를 확인하고 있습니다. CLI 버튼으로 현재 화면을 확인하세요.',
                  ),
                if (!compact)
                  Expanded(
                    child: !snapshot.transcript.available
                        ? const Center(
                            child: _PaneChatNotice(
                              text: '현재 CLI의 대화 기록을 아직 연결하지 못했습니다. 현재 CLI 화면을 표시합니다.',
                            ),
                          )
                        : PaneChatTranscriptList(
                            target: widget.target,
                            snapshot: snapshot,
                            storageKey: draftKey,
                          ),
                  ),
                if (snapshot.provider != null && snapshot.targetToken != null)
                  ConstrainedBox(
                    constraints: BoxConstraints(
                      maxHeight: compact
                          ? double.infinity
                          : constraints.maxHeight * 0.8,
                    ),
                    child: SingleChildScrollView(
                      reverse: true,
                      child: PaneChatComposer(
                        key: ValueKey(draftKey),
                        target: (
                          connectionId: state.connectionId,
                          taskId: widget.target.taskId,
                          paneId: widget.target.paneId,
                          conversationKey: conversationKey!,
                        ),
                        isActive: widget.isActive,
                        toolbar: Wrap(
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            Semantics(
                              identifier: 'pane-chat-model',
                              // 파일 참조 버튼과 한 줄에 놓이도록 아이콘 없이 글자만 둔다
                              child: TextButton(
                                style: TextButton.styleFrom(
                                  minimumSize: const Size(
                                    AppSizes.minTouchTarget,
                                    AppSizes.minTouchTarget,
                                  ),
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: AppSizes.p8,
                                  ),
                                ),
                                onPressed: modelSettings != null
                                    ? () => setState(
                                        () => _showsModelSettings =
                                            !_showsModelSettings,
                                      )
                                    : state.canPrompt &&
                                          snapshot.modelPickerSupported
                                    ? () async {
                                        if (await notifier.openModelPicker() &&
                                            mounted) {
                                          setState(() => _showCli = true);
                                        }
                                      }
                                    : null,
                                child: const Text('모델'),
                              ),
                            ),
                            TextButton(
                              style: TextButton.styleFrom(
                                minimumSize: const Size(
                                  AppSizes.minTouchTarget,
                                  AppSizes.minTouchTarget,
                                ),
                                padding: const EdgeInsets.symmetric(
                                  horizontal: AppSizes.p8,
                                ),
                              ),
                              onPressed: snapshot.transcript.available
                                  ? () => setState(() => _showCli = !_showCli)
                                  : null,
                              child: Text(
                                !snapshot.transcript.available
                                    ? '현재 CLI 화면'
                                    : showScreen
                                    ? '대화 보기'
                                    : 'CLI',
                              ),
                            ),
                            Semantics(
                              identifier: 'pane-chat-interrupt',
                              child: IconButton(
                                tooltip: '중단',
                                onPressed: state.canControl
                                    ? notifier.interrupt
                                    : null,
                                icon: const Icon(
                                  Icons.stop_circle_outlined,
                                  size: AppSizes.p24,
                                ),
                                constraints: const BoxConstraints(
                                  minWidth: AppSizes.minTouchTarget,
                                  minHeight: AppSizes.minTouchTarget,
                                ),
                              ),
                            ),
                          ],
                        ),
                        cliScreen: _stackAboveInput(
                          modelSettings != null && _showsModelSettings
                              ? PaneChatModelSettingsCard(
                                  settings: modelSettings,
                                  isEnabled: state.canPrompt,
                                  onChange: notifier.changeModelSetting,
                                )
                              : null,
                          showScreen
                              ? Column(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Container(
                                      width: double.infinity,
                                      padding: const EdgeInsets.all(
                                        AppSizes.p12,
                                      ),
                                      decoration: BoxDecoration(
                                        color: AppColors.terminalBg,
                                        borderRadius: BorderRadius.circular(
                                          AppSizes.radiusLg,
                                        ),
                                      ),
                                      child: ConstrainedBox(
                                        constraints: BoxConstraints(
                                          maxHeight:
                                              constraints.maxHeight * 0.2,
                                        ),
                                        child: SingleChildScrollView(
                                          child: Semantics(
                                            identifier: 'pane-chat-screen',
                                            child: SelectableText(
                                              snapshot.screen.isEmpty
                                                  ? '현재 CLI 화면이 비어 있습니다.'
                                                  : snapshot.screen,
                                              style: monoStyle(),
                                            ),
                                          ),
                                        ),
                                      ),
                                    ),
                                    Wrap(
                                      alignment: WrapAlignment.center,
                                      children: [
                                        for (final control in const [
                                          (
                                            PaneChatKey.up,
                                            Icons.arrow_upward,
                                            '위',
                                          ),
                                          (
                                            PaneChatKey.down,
                                            Icons.arrow_downward,
                                            '아래',
                                          ),
                                          (
                                            PaneChatKey.left,
                                            Icons.arrow_back,
                                            '왼쪽',
                                          ),
                                          (
                                            PaneChatKey.right,
                                            Icons.arrow_forward,
                                            '오른쪽',
                                          ),
                                          (
                                            PaneChatKey.enter,
                                            Icons.keyboard_return,
                                            '확인',
                                          ),
                                          (
                                            PaneChatKey.escape,
                                            Icons.close,
                                            '취소',
                                          ),
                                        ])
                                          Semantics(
                                            identifier:
                                                'pane-chat-${control.$1.name}',
                                            child: IconButton(
                                              tooltip: control.$3,
                                              onPressed: state.canControl
                                                  ? () => notifier.sendKey(
                                                      control.$1,
                                                    )
                                                  : null,
                                              icon: Icon(
                                                control.$2,
                                                size: AppSizes.p24,
                                              ),
                                              constraints: const BoxConstraints(
                                                minWidth:
                                                    AppSizes.minTouchTarget,
                                                minHeight:
                                                    AppSizes.minTouchTarget,
                                              ),
                                            ),
                                          ),
                                      ],
                                    ),
                                  ],
                                )
                              : null,
                        ),
                      ),
                    ),
                  ),
              ],
            );
            return SingleChildScrollView(
              reverse: true,
              child: SizedBox(
                height: compact ? null : constraints.maxHeight,
                child: body,
              ),
            );
          },
        );
      },
    );
  }
}

/// 모델 설정과 CLI 화면을 입력창 위에 차례로 놓는다. 둘 다 없으면 자리를 만들지 않는다
Widget? _stackAboveInput(Widget? modelSettings, Widget? cliScreen) {
  if (modelSettings == null) return cliScreen;
  if (cliScreen == null) return modelSettings;
  return Column(
    mainAxisSize: MainAxisSize.min,
    children: [modelSettings, cliScreen],
  );
}

class _PaneChatNotice extends StatelessWidget {
  const _PaneChatNotice({required this.text, this.action, this.onAction});
  final String text;
  final String? action;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(
      horizontal: AppSizes.p16,
      vertical: AppSizes.p8,
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(text, style: Theme.of(context).textTheme.bodySmall),
        if (action != null)
          TextButton(onPressed: onAction, child: Text(action!)),
      ],
    ),
  );
}
