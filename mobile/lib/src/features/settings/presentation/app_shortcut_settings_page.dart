import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../application/app_shortcuts.dart';
import '../../../common/constants/app_theme.dart';

const _focusedKeys = <(String, String, String)>[
  ('칸반', '열 안의 이전·다음 카드', '↑ / ↓'),
  ('칸반', '이전·다음 열의 카드', '← / →'),
  ('에이전트 세션', '이전·다음 형제 노드', '↑ / ↓'),
  ('에이전트 세션', '부모·첫 자식 노드', '← / →'),
  ('에이전트 세션', '첫·마지막 표시 노드', 'Home / End'),
  ('에이전트 세션', '하위 노드 접기 또는 펼치기', 'Space'),
  ('에이전트 세션', '세션 pane 열기 또는 노드 펼치기', 'Enter'),
  ('에이전트 세션', '그래프 확대·축소', '+ / −'),
  ('에이전트 세션', '그래프를 캔버스에 맞추기', '0'),
];

class AppShortcutSettingsPage extends ConsumerStatefulWidget {
  const AppShortcutSettingsPage({super.key, this.terminalProfilesBuilder});
  final WidgetBuilder? terminalProfilesBuilder;
  @override
  ConsumerState<AppShortcutSettingsPage> createState() =>
      _AppShortcutSettingsPageState();
}

class _AppShortcutSettingsPageState
    extends ConsumerState<AppShortcutSettingsPage> {
  String query = '';
  bool busy = false;

  Future<void> _persist(AppShortcut? command, String? chord) async {
    setState(() => busy = true);
    try {
      await ref
          .read(appShortcutsProvider.notifier)
          .save(command, chord, Theme.of(context).platform);
    } catch (_) {
      if (mounted)
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(context.tr('설정을 저장하지 못했습니다. 다시 시도해 주세요.'))),
        );
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _record(
    AppShortcut command,
    Map<AppShortcut, String> saved,
  ) async {
    final result = await showDialog<String>(
      context: context,
      builder: (_) => _ChordRecorder(command: command, saved: saved),
    );
    if (result != null && mounted) await _persist(command, result);
  }

  @override
  Widget build(BuildContext context) {
    final bindings = ref.watch(appShortcutsProvider);
    final platform = Theme.of(context).platform;
    final reset = IconButton(
      tooltip: context.tr('기본값 복원'),
      icon: const Icon(Icons.restore),
      onPressed: (busy || bindings.value?.isNotEmpty != true)
          ? null
          : () async {
              final yes = await showDialog<bool>(
                context: context,
                builder: (context) => AlertDialog(
                  title: Text(context.tr('앱 단축키를 모두 초기화할까요?')),
                  actions: [
                    OutlinedButton(
                      style: dialogCancelButtonStyle(context),
                      onPressed: () => Navigator.pop(context, false),
                      child: Text(context.tr('취소')),
                    ),
                    FilledButton(
                      style: dialogConfirmButtonStyle,
                      onPressed: () => Navigator.pop(context, true),
                      child: Text(context.tr('기본값 복원')),
                    ),
                  ],
                ),
              );
              if (yes == true && mounted) await _persist(null, null);
            },
    );
    final terminalProfiles = widget.terminalProfilesBuilder;
    return Scaffold(
      appBar: terminalProfiles == null
          ? AppBar(toolbarHeight: 44, title: Text(context.tr('앱 단축키')))
          : null,
      body: SafeArea(
        child: bindings.when(
          loading: () => const Center(child: CircularProgressIndicator()),
          error: (_, _) => Center(
            child: TextButton(
              onPressed: () => ref.invalidate(appShortcutsProvider),
              child: Text(context.tr('다시 시도')),
            ),
          ),
          data: (saved) => ListView(
            padding: const EdgeInsets.fromLTRB(14, 10, 14, 28),
            children: [
              if (terminalProfiles != null)
                SizedBox(
                  height: 38.5,
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      context.tr('앱 단축키'),
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                  ),
                ),
              Row(
                key: const ValueKey('shortcut-catalog'),
                children: [
                  Expanded(
                    child: TextField(
                      decoration: InputDecoration(
                        isDense: true,
                        prefixIcon: const Icon(Icons.search),
                        labelText: context.tr('명령 또는 단축키 검색'),
                      ),
                      onChanged: (value) =>
                          setState(() => query = value.trim().toLowerCase()),
                    ),
                  ),
                  reset,
                ],
              ),
              if (terminalProfiles != null)
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton.icon(
                    onPressed: () => Navigator.of(
                      context,
                    ).push(MaterialPageRoute<void>(builder: terminalProfiles)),
                    icon: const Icon(Icons.terminal, size: 16),
                    label: Text(context.tr('터미널 단축키')),
                  ),
                ),
              for (final cmd in AppShortcut.values)
                if ([
                  context.tr(cmd.label),
                  saved[cmd] ?? cmd.defaultChord,
                  context.tr(scopeLabel(cmd.scope)),
                ].any((v) => v.toLowerCase().contains(query)))
                  ListTile(
                    minTileHeight: 45,
                    dense: true,
                    minVerticalPadding: 4,
                    contentPadding: EdgeInsets.zero,
                    title: Text(context.tr(cmd.label)),
                    subtitle: Text(
                      '${context.tr(scopeLabel(cmd.scope))} · ${context.tr('기본값')} ${formatAppChord(cmd.defaultChord, platform)}',
                    ),
                    trailing: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        TextButton(
                          onPressed: busy ? null : () => _record(cmd, saved),
                          child: Text(
                            formatAppChord(
                              saved[cmd] ?? cmd.defaultChord,
                              platform,
                            ),
                          ),
                        ),
                        IconButton(
                          tooltip: context.tr('기본값 복원'),
                          icon: const Icon(Icons.restore, size: 18),
                          onPressed: busy || !saved.containsKey(cmd)
                              ? null
                              : () => _persist(cmd, null),
                        ),
                      ],
                    ),
                  ),
              for (final (scope, label, chord) in _focusedKeys)
                if ([
                  context.tr(scope),
                  context.tr(label),
                  chord,
                ].any((value) => value.toLowerCase().contains(query)))
                  ListTile(
                    minTileHeight: 45,
                    dense: true,
                    contentPadding: EdgeInsets.zero,
                    title: Text(context.tr(label)),
                    subtitle: Text(context.tr(scope)),
                    trailing: Text(chord),
                  ),
            ],
          ),
        ),
      ),
    );
  }
}

String scopeLabel(AppShortcutScope scope) => switch (scope) {
  AppShortcutScope.global => '전체 화면',
  AppShortcutScope.board => '작업 보드',
  AppShortcutScope.task => '작업 상세',
};

class _ChordRecorder extends StatefulWidget {
  const _ChordRecorder({required this.command, required this.saved});
  final AppShortcut command;
  final Map<AppShortcut, String> saved;
  @override
  State<_ChordRecorder> createState() => _ChordRecorderState();
}

class _ChordRecorderState extends State<_ChordRecorder> {
  final focus = FocusNode();
  final selected = <String>{};
  final manager = ShortcutManager(modal: true);
  String? trigger;

  @override
  void dispose() {
    focus.dispose();
    manager.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final platform = Theme.of(context).platform;
    final chord = normalizeAppChord(
      [...selected, if (trigger != null) trigger!].join('+'),
    );
    final conflict = chord == null
        ? null
        : conflictingAppShortcut(widget.saved, widget.command, chord);
    final reserved = chord != null && isReservedAppChord(chord, platform);
    return Shortcuts.manager(
      manager: manager,
      child: Focus(
        autofocus: true,
        focusNode: focus,
        onKeyEvent: (_, event) {
          if (event is! KeyDownEvent) return KeyEventResult.handled;
          if (event.logicalKey == LogicalKeyboardKey.escape) {
            Navigator.pop(context);
            return KeyEventResult.handled;
          }
          final keyboard = HardwareKeyboard.instance;
          if (event.logicalKey == LogicalKeyboardKey.enter &&
              chord != null &&
              !reserved &&
              conflict == null &&
              !keyboard.isControlPressed &&
              !keyboard.isAltPressed &&
              !keyboard.isMetaPressed &&
              !keyboard.isShiftPressed) {
            Navigator.pop(context, chord);
            return KeyEventResult.handled;
          }
          final captured = captureAppChord(event, platform);
          if (captured != null) {
            final parts = captured.split('+');
            setState(() {
              trigger = parts.removeLast();
              selected
                ..clear()
                ..addAll(parts);
            });
          }
          return KeyEventResult.handled;
        },
        child: AlertDialog(
          title: Text(context.tr(widget.command.label)),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(context.tr('키보드로 누르거나 아래에서 조합을 선택하세요.')),
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 12),
                  child: Text(
                    chord == null ? '—' : formatAppChord(chord, platform),
                    style: Theme.of(context).textTheme.titleLarge,
                  ),
                ),
                Wrap(
                  spacing: 4,
                  children: [
                    for (final mod in ['Mod', 'Alt', 'Shift'])
                      FilterChip(
                        label: Text(formatAppChord(mod, platform)),
                        selected: selected.contains(mod),
                        onSelected: (on) => setState(() {
                          if (on) {
                            selected.add(mod);
                          } else {
                            selected.remove(mod);
                          }
                        }),
                      ),
                  ],
                ),
                DropdownButton<String>(
                  isExpanded: true,
                  hint: Text(context.tr('키 선택')),
                  value: trigger,
                  items: [
                    for (final key in shortcutTriggerKeys.keys)
                      DropdownMenuItem(value: key, child: Text(key)),
                  ],
                  onChanged: (key) => setState(() => trigger = key),
                ),
                if (reserved) Text(context.tr('시스템이 사용하는 조합입니다.')),
                if (conflict != null)
                  Text(
                    '${context.tr('이미 사용 중')} · ${context.tr(conflict.label)} · ${context.tr(scopeLabel(conflict.scope))}',
                  ),
              ],
            ),
          ),
          actions: [
            OutlinedButton(
              style: dialogCancelButtonStyle(context),
              onPressed: () => Navigator.pop(context),
              child: Text(context.tr('취소')),
            ),
            FilledButton(
              style: dialogConfirmButtonStyle,
              onPressed: chord == null || reserved || conflict != null
                  ? null
                  : () => Navigator.pop(context, chord),
              child: Text(context.tr('적용')),
            ),
          ],
        ),
      ),
    );
  }
}
