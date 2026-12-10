import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../chat_history/presentation/chat_provider_badge.dart';
import '../application/pane_chat_composer_controller.dart';
import '../application/pane_chat_controller.dart';
import '../domain/pane_chat.dart';
import 'pane_chat_attachment_strip.dart';
import 'pane_chat_completion_menu.dart';

class PaneChatComposer extends ConsumerStatefulWidget {
  const PaneChatComposer({
    required this.target,
    required this.toolbar,
    required this.isActive,
    this.cliScreen,
    super.key,
  });
  final PaneChatComposerTarget target;
  final Widget toolbar;
  final Widget? cliScreen;
  final bool isActive;
  @override
  ConsumerState<PaneChatComposer> createState() => _PaneChatComposerState();
}

class _PaneChatComposerState extends ConsumerState<PaneChatComposer> {
  late final _input = TextEditingController(
    text: ref.read(paneChatComposerProvider(widget.target)).text,
  );
  final _focus = FocusNode();
  int _selectedIndex = 0;
  ({int start, int end, String kind, String query})? _completion;
  bool _syncing = false;
  bool _showActions = false;

  @override
  void initState() {
    super.initState();
    _input.addListener(_edited);
    _synchronizeActivity();
    // 입력창이 열릴 때 이미 터미널에 남아 있던 초안도 가져온다. 빌드 중에는 상태를 바꿀 수 없어 첫 프레임 뒤에 넣는다
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final terminalDraft = ref
          .read(
            paneChatProvider((
              taskId: widget.target.taskId,
              paneId: widget.target.paneId,
            )),
          )
          .value
          ?.snapshot
          .inputDraft;
      ref
          .read(paneChatComposerProvider(widget.target).notifier)
          .importTerminalDraft(terminalDraft);
    });
  }

  @override
  void didUpdateWidget(PaneChatComposer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.isActive != oldWidget.isActive) _synchronizeActivity();
  }

  void _synchronizeActivity() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final pane = ref
          .read(
            paneChatProvider((
              taskId: widget.target.taskId,
              paneId: widget.target.paneId,
            )),
          )
          .value;
      unawaited(
        ref
            .read(paneChatComposerProvider(widget.target).notifier)
            .setActive(
              widget.isActive,
              attachmentsEnabled: pane?.snapshot.composer.attachments == true,
            ),
      );
    });
  }

  @override
  void dispose() {
    _input.removeListener(_edited);
    _input.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _edited() {
    if (_syncing) return;
    final notifier = ref.read(paneChatComposerProvider(widget.target).notifier);
    final textChanged =
        ref.read(paneChatComposerProvider(widget.target)).text != _input.text;
    notifier.edit(_input.text);
    final value = _input.value;
    if (value.composing.isValid && !value.composing.isCollapsed) {
      _completion = null;
      notifier.dismissSuggestions();
      return;
    }
    final caret = value.selection.baseOffset;
    if (caret < 0 || !value.selection.isCollapsed) {
      _completion = null;
      notifier.dismissSuggestions();
      return;
    }
    if (!textChanged &&
        _completion?.start == caret &&
        _completion?.end == caret &&
        _completion?.query == '') {
      return;
    }
    final match = RegExp(r'(^|\s)([$/@])([^\s]*)$')
        .firstMatch(value.text.substring(0, caret));
    if (match == null) {
      _completion = null;
      notifier.dismissSuggestions();
      return;
    }
    final prefix = match.group(2)!;
    final kind = prefix == '@'
        ? 'file'
        : prefix == '/'
        ? 'command'
        : 'skill';
    final pane = ref
        .read(
          paneChatProvider((
            taskId: widget.target.taskId,
            paneId: widget.target.paneId,
          )),
        )
        .value;
    final caps = pane?.snapshot.composer;
    if ((kind == 'file' ? caps?.fileMentions : caps?.skills) != true) {
      _completion = null;
      notifier.dismissSuggestions();
      return;
    }
    final query = match.group(3)!;
    final next = (
      start: caret - query.length - 1,
      end: caret,
      kind: kind,
      query: query,
    );
    if (_completion == next) return;
    _completion = next;
    _selectedIndex = 0;
    notifier.suggest(kind, query);
  }

  void _choose(PaneChatSuggestion item) {
    final completion = _completion;
    if (completion == null ||
        (_input.value.composing.isValid &&
            !_input.value.composing.isCollapsed)) {
      return;
    }
    final insertion = '${item.insertText} ';
    final text = _input.text.replaceRange(
      completion.start,
      completion.end,
      insertion,
    );
    _syncing = true;
    _input.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(
        offset: completion.start + insertion.length,
      ),
    );
    _syncing = false;
    final notifier = ref.read(paneChatComposerProvider(widget.target).notifier);
    notifier.edit(text);
    notifier.dismissSuggestions();
    _completion = null;
    _focus.requestFocus();
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent ||
        (_input.value.composing.isValid &&
            !_input.value.composing.isCollapsed)) {
      return KeyEventResult.ignored;
    }
    final state = ref.read(paneChatComposerProvider(widget.target));
    if (event.logicalKey == LogicalKeyboardKey.escape && _completion != null) {
      _completion = null;
      ref
          .read(paneChatComposerProvider(widget.target).notifier)
          .dismissSuggestions();
      return KeyEventResult.handled;
    }
    final isEnter =
        event.logicalKey == LogicalKeyboardKey.enter ||
        event.logicalKey == LogicalKeyboardKey.numpadEnter;
    if (isEnter &&
        widget.isActive &&
        HardwareKeyboard.instance.isShiftPressed) {
      final selection = _input.selection;
      final start = selection.isValid ? selection.start : _input.text.length;
      final end = selection.isValid ? selection.end : start;
      _input.value = TextEditingValue(
        text: _input.text.replaceRange(start, end, '\n'),
        selection: TextSelection.collapsed(offset: start + 1),
      );
      return KeyEventResult.handled;
    }
    if (state.suggestions.isEmpty) {
      if (!isEnter || !widget.isActive) return KeyEventResult.ignored;
      final pane = ref
          .read(
            paneChatProvider((
              taskId: widget.target.taskId,
              paneId: widget.target.paneId,
            )),
          )
          .value;
      final canSendPrompt = pane?.canSendPrompt(
        state.text,
        importedInputDraft: state.importedInputDraft,
      );
      if (state.canSend && canSendPrompt == true) {
        unawaited(
          ref.read(paneChatComposerProvider(widget.target).notifier).send(),
        );
      }
      return KeyEventResult.handled;
    }
    if (event.logicalKey == LogicalKeyboardKey.arrowDown ||
        event.logicalKey == LogicalKeyboardKey.arrowUp) {
      setState(
        () => _selectedIndex =
            (_selectedIndex +
                (event.logicalKey == LogicalKeyboardKey.arrowDown ? 1 : -1)) %
            state.suggestions.length,
      );
      return KeyEventResult.handled;
    }
    if (event.logicalKey == LogicalKeyboardKey.enter ||
        event.logicalKey == LogicalKeyboardKey.tab) {
      _choose(
        state.suggestions[_selectedIndex.clamp(
          0,
          state.suggestions.length - 1,
        )],
      );
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  void _startFileMention() {
    final selection = _input.selection;
    final caret = selection.isValid ? selection.baseOffset : _input.text.length;
    final needsSpace =
        caret > 0 && !_input.text[caret - 1].contains(RegExp(r'\s'));
    final mention = needsSpace ? ' @' : '@';
    // 입력 변화를 듣는 쪽이 방금 넣은 @를 보고 파일 후보를 불러온다
    _input.value = TextEditingValue(
      text: _input.text.replaceRange(caret, caret, mention),
      selection: TextSelection.collapsed(offset: caret + mention.length),
    );
    _focus.requestFocus();
  }

  void _showSkills() {
    final selection = _input.selection;
    final caret = selection.isValid ? selection.baseOffset : _input.text.length;
    _completion = (start: caret, end: caret, kind: 'skill', query: '');
    _selectedIndex = 0;
    ref
        .read(paneChatComposerProvider(widget.target).notifier)
        .suggest('skill', '');
    _focus.requestFocus();
  }

  Future<void> _showAttachments() async {
    final action = await showModalBottomSheet<String>(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final entry in const [
              ('photos', Icons.photo_outlined, '사진 선택'),
              ('files', Icons.attach_file, '파일 선택'),
              ('paste', Icons.content_paste, '이미지 붙여넣기'),
            ])
              ListTile(
                leading: Icon(entry.$2),
                title: Text(entry.$3),
                onTap: () => Navigator.pop(context, entry.$1),
              ),
          ],
        ),
      ),
    );
    if (!mounted || action == null) return;
    // The sheet temporarily makes the pane route inactive; wait for its owner to resume.
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted || !widget.isActive) return;
    final notifier = ref.read(paneChatComposerProvider(widget.target).notifier);
    if (action == 'paste') {
      await notifier.pasteImage();
    } else {
      await notifier.pick(action == 'photos');
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(
      paneChatProvider((
        taskId: widget.target.taskId,
        paneId: widget.target.paneId,
      )).select((value) => value.value?.snapshot.targetToken),
      (previous, next) {
        if (previous != next) _synchronizeActivity();
      },
    );
    final provider = paneChatComposerProvider(widget.target);
    ref.listen(
      paneChatProvider((
        taskId: widget.target.taskId,
        paneId: widget.target.paneId,
      )).select((value) => value.value?.snapshot.inputDraft),
      (_, terminalDraft) =>
          ref.read(provider.notifier).importTerminalDraft(terminalDraft),
    );
    ref.listen(provider.select((value) => value.text), (_, text) {
      if (_input.text == text) return;
      _syncing = true;
      _input.value = TextEditingValue(
        text: text,
        selection: TextSelection.collapsed(offset: text.length),
      );
      _syncing = false;
    });
    final draft = ref.watch(provider);
    final notifier = ref.read(provider.notifier);
    final pane = ref
        .watch(
          paneChatProvider((
            taskId: widget.target.taskId,
            paneId: widget.target.paneId,
          )),
        )
        .value;
    final attachmentsEnabled = pane?.snapshot.composer.attachments == true;
    // 데스크톱처럼 입력과 첨부는 대상 CLI만 정해지면 열어 두고, 전송만 CLI 입력 상태에 따라 막는다
    final canEdit = widget.isActive && pane?.snapshot.targetToken != null;
    final paneTarget = (
      taskId: widget.target.taskId,
      paneId: widget.target.paneId,
    );
    // Claude 데스크톱 앱처럼 작업 중이고 보낼 내용이 없으면 전송 자리를 중단 버튼으로 쓴다
    final isStopInPlaceOfSend =
        ref.watch(paneChatAgentWorkingProvider(paneTarget)) &&
        draft.text.trim().isEmpty &&
        draft.attachments.isEmpty;
    final agent = chatProviderName(pane?.snapshot.provider ?? 'CLI');
    return Container(
      margin: const EdgeInsets.fromLTRB(8, 4, 8, 9),
      padding: const EdgeInsets.fromLTRB(8, 8, 8, 6),
      decoration: BoxDecoration(
        color: Theme.of(context).brightness == Brightness.dark
            ? AppColors.taskDockBackground
            : context.colors.bgPage,
        border: Border.all(color: context.colors.borderStrong),
        borderRadius: BorderRadius.circular(14),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (widget.cliScreen != null) widget.cliScreen!,
          if (draft.attachments.isNotEmpty)
            PaneChatAttachmentStrip(
              attachments: draft.attachments,
              sending: draft.isSending,
              onRemove: notifier.remove,
              onRetry: notifier.upload,
            ),
          if (draft.error != null)
            Text(
              draft.error!,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          if (draft.isLoadingSuggestions) const LinearProgressIndicator(),
          if (draft.suggestionError != null) Text(draft.suggestionError!),
          if (draft.suggestions.isNotEmpty)
            PaneChatCompletionMenu(
              items: draft.suggestions,
              selectedIndex: _selectedIndex,
              onSelect: _choose,
            ),
          Focus(
            onKeyEvent: _onKey,
            child: Semantics(
              identifier: 'pane-chat-input',
              child: TextField(
                controller: _input,
                focusNode: _focus,
                minLines: 1,
                maxLines: 4,
                keyboardType: TextInputType.multiline,
                textInputAction: TextInputAction.newline,
                contentInsertionConfiguration: attachmentsEnabled
                    ? ContentInsertionConfiguration(
                        allowedMimeTypes: const ['image/*'],
                        onContentInserted: notifier.insertContent,
                      )
                    : null,
                style: Theme.of(context).textTheme.bodyMedium,
                decoration: InputDecoration(
                  hintText: context.tr('{agent}에게 메시지 보내기', {'agent': agent}),
                  filled: false,
                  isDense: true,
                  contentPadding: const EdgeInsets.symmetric(
                    horizontal: 6,
                    vertical: 5,
                  ),
                  border: InputBorder.none,
                  enabledBorder: InputBorder.none,
                  focusedBorder: InputBorder.none,
                ),
              ),
            ),
          ),
          if (_showActions)
            Row(
              children: [
                if (attachmentsEnabled)
                  Semantics(
                    identifier: 'pane-chat-attach',
                    child: IconButton(
                      tooltip: '첨부 추가',
                      onPressed: canEdit ? _showAttachments : null,
                      icon: const Icon(Icons.add),
                    ),
                  ),
                if (pane?.snapshot.composer.fileMentions == true)
                  Semantics(
                    identifier: 'pane-chat-mention',
                    child: IconButton(
                      tooltip: '파일 참조',
                      onPressed: canEdit ? _startFileMention : null,
                      icon: const Icon(Icons.alternate_email),
                    ),
                  ),
                if (pane?.snapshot.composer.skills == true)
                  Semantics(
                    identifier: 'pane-chat-skills',
                    child: IconButton(
                      tooltip: '스킬 선택',
                      onPressed: canEdit ? _showSkills : null,
                      icon: const Icon(Icons.auto_awesome_outlined),
                    ),
                  ),
                Expanded(child: widget.toolbar),
              ],
            ),
          Row(
            children: [
              Expanded(
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Flexible(
                      child: TextButton.icon(
                        key: const ValueKey('pane-chat-composer-actions'),
                        onPressed: () =>
                            setState(() => _showActions = !_showActions),
                        style: TextButton.styleFrom(
                          foregroundColor: context.colors.textSecondary,
                          padding: const EdgeInsets.symmetric(horizontal: 3),
                          minimumSize: const Size(0, 36),
                          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                        ),
                        icon: ChatProviderBadge(agent, size: 16),
                        label: Text(
                          agent,
                          style: Theme.of(context).textTheme.labelSmall,
                        ),
                      ),
                    ),
                    Flexible(
                      flex: 2,
                      child: Text(
                        context.tr('Shift + Enter 줄바꿈'),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.labelSmall
                            ?.copyWith(fontSize: 10),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 6),
              if (isStopInPlaceOfSend)
                Semantics(
                  identifier: 'pane-chat-stop-response',
                  child: IconButton.filled(
                    tooltip: '응답 중단',
                    onPressed: widget.isActive && pane?.canControl == true
                        ? ref
                              .read(paneChatProvider(paneTarget).notifier)
                              .interrupt
                        : null,
                    icon: const Icon(Icons.stop),
                    constraints: const BoxConstraints(
                      minWidth: 32,
                      minHeight: 32,
                    ),
                  ),
                )
              else
                Semantics(
                  identifier: 'pane-chat-send',
                  child: IconButton.filled(
                    tooltip: '메시지 전송',
                    style: IconButton.styleFrom(
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                      padding: const EdgeInsets.all(7),
                    ),
                    onPressed:
                        widget.isActive &&
                            pane?.canSendPrompt(
                                  draft.text,
                                  importedInputDraft: draft.importedInputDraft,
                                ) ==
                                true &&
                            draft.canSend
                        ? notifier.send
                        : null,
                    icon: draft.isSending
                        ? const SizedBox(
                            width: 20,
                            height: 20,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(Icons.arrow_upward, size: 17),
                    constraints: const BoxConstraints(
                      minWidth: 32,
                      minHeight: 32,
                    ),
                  ),
                ),
            ],
          ),
        ],
      ),
    );
  }
}
