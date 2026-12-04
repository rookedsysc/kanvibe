import '../../../../common/l10n/app_localizations.dart';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_sizes.dart';
import '../../../../common/constants/app_theme.dart';
import '../../domain/terminal_shortcut.dart';

/// 콤보 하나를 만들거나 고치는 전체 화면 편집기.
///
/// 위에서 특수 키(보조 키 포함)를 여러 개 고르고, 아래 입력란에 일반 키를 여러 글자 친다.
/// 고른 키는 모두 한 번에 누르는 조합이 되며, 저장하면 완성된 콤보를 돌려준다.
class TerminalShortcutComboEditor extends StatefulWidget {
  const TerminalShortcutComboEditor({
    this.combo,
    this.onDelete,
    this.appBar,
    super.key,
  });

  final TerminalShortcut? combo;
  final Future<bool> Function(BuildContext)? onDelete;
  final PreferredSizeWidget? appBar;

  @override
  State<TerminalShortcutComboEditor> createState() =>
      _TerminalShortcutComboEditorState();
}

class _TerminalShortcutComboEditorState
    extends State<TerminalShortcutComboEditor> {
  late final _label = TextEditingController(text: widget.combo?.label ?? '');
  late final _characters = TextEditingController(
    text: _initialChord.keys.where(TerminalShortcutChord.isCharacterKey).join(),
  );
  late bool _ctrl = _initialChord.ctrl;
  late bool _alt = _initialChord.alt;
  late bool _shift = _initialChord.shift;
  late final List<String> _specialKeys = _initialChord.keys
      .where((key) => !TerminalShortcutChord.isCharacterKey(key))
      .toList();
  String? _error;

  TerminalShortcutChord get _initialChord =>
      widget.combo?.chord ?? TerminalShortcutChord(keys: []);

  /// 같은 글자를 두 번 친 것은 한 번 누른 것으로 본다. 한 키를 동시에 두 번 누를 수는 없다
  TerminalShortcutChord get _chord {
    final typedKeys = _characters.text.characters.toSet();
    return TerminalShortcutChord(
      keys: [..._specialKeys, ...typedKeys],
      ctrl: _ctrl,
      alt: _alt,
      shift: _shift,
    );
  }

  @override
  void dispose() {
    _label.dispose();
    _characters.dispose();
    super.dispose();
  }

  void _update(VoidCallback change) => setState(() {
    change();
    _error = null;
  });

  void _toggleSpecialKey(String id) => _update(() {
    if (!_specialKeys.remove(id)) _specialKeys.add(id);
  });

  void _submit() {
    final label = _label.text.trim();
    final chord = _chord;
    if (label.isEmpty) {
      setState(() => _error = '콤보 이름을 입력해 주세요.');
      return;
    }
    if (!chord.isValid) {
      setState(
        () => _error = chord.keys.isEmpty
            ? '함께 누를 키를 하나 이상 골라 주세요.'
            : 'Ctrl과 함께 누를 글자는 영문이나 기호만 쓸 수 있어요.',
      );
      return;
    }
    Navigator.pop(
      context,
      TerminalShortcut.combo(
        widget.combo?.id ?? 'combo-${DateTime.now().microsecondsSinceEpoch}',
        label,
        chord,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Theme.of(context).brightness == Brightness.dark
        ? const Color(0xff151619)
        : Theme.of(context).colorScheme.surface,
    appBar:
        widget.appBar ??
        AppBar(
          toolbarHeight: 44,
          leading: BackButton(onPressed: () => Navigator.pop(context)),
        ),
    body: Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Expanded(
                    child: Text(
                      context.tr(widget.combo == null ? '콤보 추가' : '콤보 편집'),
                      style: Theme.of(context).textTheme.headlineSmall,
                    ),
                  ),
                  FilledButton(
                    style: FilledButton.styleFrom(
                      minimumSize: const Size(64, 36),
                    ),
                    onPressed: _submit,
                    child: Text(context.tr('적용')),
                  ),
                ],
              ),
              if (_error case final error?)
                Semantics(
                  liveRegion: true,
                  child: Text(
                    context.tr(error),
                    style: TextStyle(
                      color: Theme.of(context).colorScheme.error,
                    ),
                  ),
                ),
              const SizedBox(height: 12),
            ],
          ),
        ),
        Expanded(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
            children: [
              _ChordPreview(chord: _chord),
              const SizedBox(height: 19),
              Text(context.tr('콤보 이름')),
              const SizedBox(height: 7),
              Semantics(
                identifier: 'combo-name',
                label: context.tr('콤보 이름'),
                child: TextField(
                  key: const ValueKey('combo-name'),
                  controller: _label,
                  maxLength: maxTerminalComboLabelLength,
                  decoration: InputDecoration(
                    isDense: true,
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 12,
                    ),
                    hintText: context.tr('예: 기록 검색'),
                    counterText: '',
                  ),
                  onChanged: (_) => _update(() {}),
                ),
              ),
              const SizedBox(height: 14),
              Text(context.tr('보조 키')),
              Wrap(
                spacing: 6,
                children: [
                  _keyChip(
                    'combo-modifier-ctrl',
                    'Ctrl',
                    _ctrl,
                    (value) => _update(() => _ctrl = value),
                  ),
                  _keyChip(
                    'combo-modifier-alt',
                    'Alt',
                    _alt,
                    (value) => _update(() => _alt = value),
                  ),
                  _keyChip(
                    'combo-modifier-shift',
                    'Shift',
                    _shift,
                    (value) => _update(() => _shift = value),
                  ),
                ],
              ),
              const SizedBox(height: 14),
              Semantics(
                identifier: 'combo-key-input',
                child: TextField(
                  controller: _characters,
                  autocorrect: false,
                  enableSuggestions: false,
                  inputFormatters: [
                    LengthLimitingTextInputFormatter(maxTerminalChordKeys),
                  ],
                  decoration: InputDecoration(
                    labelText: context.tr('일반 키'),
                    hintText: context.tr('예: r'),
                  ),
                  onChanged: (_) => _update(() {}),
                ),
              ),
              const SizedBox(height: 14),
              Text(context.tr('특수 키')),
              _specialKeysFor(functionKeys: false),
              ExpansionTile(
                tilePadding: EdgeInsets.zero,
                title: Text(context.tr('기능 키 F1–F12')),
                children: [_specialKeysFor(functionKeys: true)],
              ),
              if (widget.onDelete case final onDelete?)
                TextButton(
                  onPressed: () async {
                    if (await onDelete(context) && context.mounted) {
                      Navigator.pop(context);
                    }
                  },
                  child: Text(context.tr('콤보 삭제')),
                ),
            ],
          ),
        ),
      ],
    ),
  );

  Widget _specialKeysFor({required bool functionKeys}) => Wrap(
    spacing: 6,
    children: [
      for (final key in terminalComboKeys())
        if (RegExp(r'^f\d+$').hasMatch(key.id) == functionKeys)
          _keyChip(
            'combo-special-${key.id}',
            key.label,
            _specialKeys.contains(key.id),
            (_) => _toggleSpecialKey(key.id),
          ),
    ],
  );
}

class _ChordPreview extends StatelessWidget {
  const _ChordPreview({required this.chord});

  final TerminalShortcutChord chord;

  @override
  Widget build(BuildContext context) {
    final keyLabels = [
      if (chord.ctrl) 'Ctrl',
      if (chord.alt) 'Alt',
      if (chord.shift) 'Shift',
      for (final key in chord.keys) TerminalShortcutChord.keyLabel(key),
    ];
    return Semantics(
      identifier: 'combo-preview',
      label: chord.keys.isEmpty ? context.tr('함께 누를 키를 골라 주세요') : chord.label,
      excludeSemantics: true,
      liveRegion: true,
      child: Container(
        constraints: const BoxConstraints(minHeight: 56),
        alignment: Alignment.center,
        padding: EdgeInsets.all(AppSizes.p16),
        decoration: BoxDecoration(
          color: AppColors.brandSubtle,
          borderRadius: BorderRadius.circular(AppSizes.radiusCard),
        ),
        child: Row(
          children: [
            Text(
              context.tr('키 조합'),
              style: TextStyle(color: AppColors.textMuted),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: chord.keys.isEmpty
                  ? Text(
                      context.tr('함께 누를 키를 골라 주세요'),
                      style: TextStyle(color: AppColors.textMuted),
                    )
                  : ExcludeSemantics(
                      child: Wrap(
                        alignment: WrapAlignment.end,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        spacing: AppSizes.p4,
                        runSpacing: AppSizes.p8,
                        children: [
                          for (final (index, label) in keyLabels.indexed) ...[
                            if (index > 0)
                              Text(
                                '+',
                                style: TextStyle(color: AppColors.textMuted),
                              ),
                            _Keycap(label),
                          ],
                        ],
                      ),
                    ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Keycap extends StatelessWidget {
  const _Keycap(this.label);

  final String label;

  @override
  Widget build(BuildContext context) => Container(
    padding: EdgeInsets.symmetric(
      horizontal: AppSizes.p12,
      vertical: AppSizes.p8,
    ),
    decoration: BoxDecoration(
      color: AppColors.buttonNeutral,
      borderRadius: BorderRadius.circular(AppSizes.radiusLg),
      border: Border(
        bottom: BorderSide(color: AppColors.borderStrong, width: 3),
      ),
    ),
    child: Text(
      label,
      style: monoStyle(
        color: AppColors.textPrimary,
        fontSize: 16,
        fontWeight: FontWeight.w600,
      ),
    ),
  );
}

Widget _keyChip(
  String id,
  String label,
  bool selected,
  ValueChanged<bool> onSelected,
) => Semantics(
  identifier: id,
  child: FilterChip(
    key: ValueKey(id),
    label: Text(label),
    selected: selected,
    showCheckmark: false,
    selectedColor: AppColors.brandSubtle,
    backgroundColor: AppColors.buttonNeutral,
    side: BorderSide(
      color: selected ? AppColors.brandPrimary : Colors.transparent,
    ),
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(AppSizes.radiusLg),
    ),
    labelStyle: monoStyle(
      color: AppColors.textPrimary,
      fontSize: 14,
      fontWeight: selected ? FontWeight.w600 : null,
    ),
    onSelected: onSelected,
  ),
);
