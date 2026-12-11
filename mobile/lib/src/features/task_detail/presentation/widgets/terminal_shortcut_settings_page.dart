import '../../../../common/l10n/app_localizations.dart';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/constants/app_sizes.dart';
import '../../../../common/constants/app_theme.dart';
import '../../../task_create/domain/session_type.dart';
import '../../application/terminal_shortcut_controller.dart';
import '../../domain/terminal_shortcut.dart';
import 'terminal_shortcut_combo_editor.dart';
import 'terminal_shortcut_settings_layout.dart';

/// 세션 종류 하나의 단축키 바를 고치는 전체 화면 설정 페이지.
///
/// 기본 세팅과 내 콤보를 바에 보이는 순서대로 한 목록에 보여 준다. 고친 내용은 초안으로만 들고 있다가
/// "적용"을 눌러야 저장한다. 닫으면 초안은 버려진다.
class TerminalShortcutSettingsPage extends ConsumerStatefulWidget {
  const TerminalShortcutSettingsPage({
    required this.sessionType,
    this.fromSettings = false,
    this.editorAppBar,
    super.key,
  });

  final SessionType sessionType;
  final bool fromSettings;
  final PreferredSizeWidget Function(BuildContext)? editorAppBar;

  @override
  ConsumerState<TerminalShortcutSettingsPage> createState() =>
      _TerminalShortcutSettingsPageState();
}

enum _ImportMode { merge, overwrite }

class _TerminalShortcutSettingsPageState
    extends ConsumerState<TerminalShortcutSettingsPage> {
  late SessionType _sessionType = widget.sessionType;
  final _drafts = <SessionType, TerminalShortcutProfile>{};
  bool _showConfiguration = false;
  List<String>? _order;
  Set<String> _selected = {};
  List<TerminalShortcut> _combos = [];
  Set<String> _removedDefaultIds = {};
  bool _enabled = true;
  bool _isSaving = false;
  String? _error;

  bool get _canAddCombo => !_isSaving && _combos.length < maxTerminalCombos;

  void _loadDraft(TerminalShortcutProfile profile) {
    final visibleIds = profile
        .visibleShortcuts(_sessionType)
        .map((shortcut) => shortcut.id)
        .toList();
    _enabled = profile.enabled;
    _combos = [...profile.combos];
    _removedDefaultIds = profile.removedDefaultIds.toSet();
    _selected = visibleIds.toSet();
    _order = [
      ...visibleIds,
      for (final shortcut in [
        ...profile.remainingDefaults(_sessionType),
        ...profile.combos,
      ])
        if (!_selected.contains(shortcut.id)) shortcut.id,
    ];
  }

  TerminalShortcutProfile _draftProfile() => TerminalShortcutProfile(
    enabled: _enabled,
    combos: _combos,
    ids: _order!.where(_selected.contains).toList(),
    removedDefaultIds: _removedDefaultIds.toList(),
  );

  Future<void> _editCombo([TerminalShortcut? existing]) async {
    final combo = await Navigator.of(context).push<TerminalShortcut>(
      MaterialPageRoute(
        builder: (context) => TerminalShortcutComboEditor(
          appBar: widget.editorAppBar?.call(context),
          combo: existing,
          onDelete: existing == null
              ? null
              : (context) => _confirmDeleteShortcut(context, existing),
        ),
      ),
    );
    if (!mounted || combo == null) return;
    setState(() {
      final index = _combos.indexWhere((entry) => entry.id == combo.id);
      if (index < 0) {
        _combos.add(combo);
        _order!.add(combo.id);
        _selected.add(combo.id);
      } else {
        _combos[index] = combo;
      }
    });
  }

  Future<bool> _confirmDeleteShortcut(
    BuildContext context,
    TerminalShortcut shortcut,
  ) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('단축키를 삭제할까요?')),
        content: Text(shortcut.label),
        actions: [
          OutlinedButton(
            style: dialogCancelButtonStyle(context),
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('취소')),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, true),
            style: TextButton.styleFrom(
              foregroundColor: Theme.of(context).colorScheme.error,
            ),
            child: Text(context.tr('삭제')),
          ),
        ],
      ),
    );
    if (!mounted || confirmed != true) return false;
    _deleteShortcut(shortcut);
    return true;
  }

  void _deleteShortcut(TerminalShortcut shortcut) => setState(() {
    if (shortcut.isCombo) {
      _combos.removeWhere((combo) => combo.id == shortcut.id);
    } else {
      _removedDefaultIds.add(shortcut.id);
    }
    _order!.remove(shortcut.id);
    _selected.remove(shortcut.id);
  });

  /// 지운 기본 세팅만 바에서 뺀 채로 목록 끝에 되살린다. 내 콤보는 건드리지 않는다
  Future<void> _restoreDefaults() async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('기본값을 복원할까요?')),
        content: Text(
          context.tr('지운 기본 세팅 {count}개가 다시 생겨요. 내 콤보는 그대로예요.', {
            'count': _removedDefaultIds.length,
          }),
        ),
        actions: [
          OutlinedButton(
            style: dialogCancelButtonStyle(context),
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.tr('취소')),
          ),
          FilledButton(
            style: dialogConfirmButtonStyle,
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.tr('복원')),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    setState(() {
      _order!.addAll(
        terminalShortcuts(_sessionType)
            .map((shortcut) => shortcut.id)
            .where(_removedDefaultIds.contains),
      );
      _removedDefaultIds.clear();
    });
  }

  /// 다른 세션 종류의 저장된 설정을 합치거나 덮어써서 초안에 넣는다
  Future<void> _importFrom(
    SessionType source,
    TerminalShortcutProfile sourceProfile,
  ) async {
    final mode = await showModalBottomSheet<_ImportMode>(
      context: context,
      builder: (_) => _ImportModeSheet(source: source),
    );
    if (mode == null || !mounted) return;
    final draft = _draftProfile();
    final newComboIdPrefix = 'combo-${DateTime.now().microsecondsSinceEpoch}';
    final imported = switch (mode) {
      _ImportMode.merge => draft.mergedWith(
        sourceProfile,
        _sessionType,
        newComboIdPrefix: newComboIdPrefix,
      ),
      _ImportMode.overwrite => draft.overwrittenBy(
        sourceProfile,
        _sessionType,
        newComboIdPrefix: newComboIdPrefix,
      ),
    };
    final addedCount = imported.ids.length - draft.ids.length;
    setState(() => _loadDraft(imported));
    final message = switch (mode) {
      _ImportMode.overwrite => context.tr('{name} 설정으로 덮어썼어요', {
        'name': source.name,
      }),
      _ when addedCount == 0 => '가져올 새 단축키가 없어요',
      _ => context.tr('{name} 설정에서 {count}개를 가져왔어요', {
        'name': source.name,
        'count': addedCount,
      }),
    };
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(context.tr(message))));
  }

  Future<void> _save() async {
    setState(() {
      _isSaving = true;
      _error = null;
    });
    try {
      await ref
          .read(terminalShortcutControllerProvider.notifier)
          .save(_sessionType, _draftProfile());
      if (!mounted) return;
      if (widget.fromSettings) {
        setState(() {
          _drafts.remove(_sessionType);
          _isSaving = false;
        });
      } else {
        Navigator.pop(context);
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _isSaving = false;
          _error = '저장하지 못했어요. 다시 시도해 주세요.';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final settings = ref.watch(terminalShortcutControllerProvider);
    final profiles = settings.asData?.value;
    if (_order == null && profiles != null) {
      _loadDraft(profiles[_sessionType]!);
    }
    return Scaffold(
      backgroundColor: Theme.of(context).brightness == Brightness.dark
          ? const Color(0xff151619)
          : Theme.of(context).colorScheme.surface,
      appBar: widget.fromSettings
          ? null
          : AppBar(
              toolbarHeight: 44,
              leading: CloseButton(
                onPressed: _isSaving ? null : () => Navigator.pop(context),
              ),
            ),
      body: _order == null
          ? _LoadingState(
              hasError: settings.hasError,
              onRetry: () => ref.invalidate(terminalShortcutControllerProvider),
            )
          : _buildDraftList(profiles ?? {}),
    );
  }

  void _switchSession(
    SessionType type,
    Map<SessionType, TerminalShortcutProfile> profiles,
  ) {
    if (type == _sessionType || _isSaving) return;
    setState(() {
      _drafts[_sessionType] = _draftProfile();
      _sessionType = type;
      _error = null;
      _showConfiguration = false;
      _loadDraft(
        _drafts[type] ?? profiles[type] ?? TerminalShortcutProfile.defaults(),
      );
    });
  }

  Future<void> _chooseImport(
    Map<SessionType, TerminalShortcutProfile> profiles,
  ) async {
    final source = await showModalBottomSheet<SessionType>(
      context: context,
      builder: (context) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final type in SessionType.values)
              if (type != _sessionType)
                ListTile(
                  title: Text(type.wireValue),
                  onTap: () => Navigator.pop(context, type),
                ),
          ],
        ),
      ),
    );
    if (!mounted || source == null) return;
    await _importFrom(
      source,
      profiles[source] ?? TerminalShortcutProfile.defaults(),
    );
  }

  Widget _buildDraftList(Map<SessionType, TerminalShortcutProfile> profiles) {
    final shortcutsById = {
      for (final shortcut in [...terminalShortcuts(_sessionType), ..._combos])
        shortcut.id: shortcut,
    };
    final visibleShortcuts = [
      for (final id in _order!.where(_selected.contains)) shortcutsById[id]!,
    ];
    final persisted =
        profiles[_sessionType] ?? TerminalShortcutProfile.defaults();
    final draft = _draftProfile();
    final changed =
        draft.enabled != persisted.enabled ||
        !listEquals(
          draft.ids,
          persisted
              .visibleShortcuts(_sessionType)
              .map((key) => key.id)
              .toList(),
        ) ||
        !listEquals(draft.combos, persisted.combos) ||
        !listEquals(draft.removedDefaultIds, persisted.removedDefaultIds);
    final colors = Theme.of(context).colorScheme;
    return Column(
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
                      context.tr('터미널 콤보'),
                      style: Theme.of(context).textTheme.headlineSmall,
                    ),
                  ),
                  FilledButton(
                    style: FilledButton.styleFrom(
                      minimumSize: const Size(64, 36),
                    ),
                    onPressed: _isSaving || !changed ? null : _save,
                    child: Text(context.tr('설정 저장')),
                  ),
                ],
              ),
              if (_error case final error?)
                Text(
                  context.tr(error),
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              const SizedBox(height: 12),
            ],
          ),
        ),
        Expanded(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
            children: [
              DecoratedBox(
                decoration: BoxDecoration(
                  color: colors.surface,
                  border: Border.all(color: colors.outlineVariant),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Padding(
                  padding: const EdgeInsets.all(3),
                  child: Row(
                    children: [
                      for (final type in SessionType.values)
                        Expanded(
                          child: Semantics(
                            selected: type == _sessionType,
                            child: TextButton(
                              key: ValueKey(
                                'shortcut-session-${type.wireValue}',
                              ),
                              style: TextButton.styleFrom(
                                padding: EdgeInsets.zero,
                                minimumSize: const Size(0, 44),
                                shape: RoundedRectangleBorder(
                                  borderRadius: BorderRadius.circular(5),
                                ),
                                backgroundColor: type == _sessionType
                                    ? colors.surfaceContainerHighest
                                    : null,
                                foregroundColor: type == _sessionType
                                    ? colors.onSurface
                                    : colors.onSurfaceVariant,
                                textStyle: monoStyle(fontSize: 13),
                              ),
                              onPressed: _isSaving
                                  ? null
                                  : () => _switchSession(type, profiles),
                              child: Text(type.wireValue),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 23),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Expanded(
                    child: Text(
                      context.tr('입력 바 미리보기'),
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                  ),
                  Semantics(
                    label: context.tr('입력 바 표시'),
                    child: Switch(
                      value: _enabled,
                      onChanged: _isSaving
                          ? null
                          : (value) => setState(() => _enabled = value),
                    ),
                  ),
                ],
              ),
              _ShortcutBarPreview(
                enabled: _enabled,
                shortcuts: visibleShortcuts,
              ),
              const SizedBox(height: 18),
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Expanded(
                    child: Text(
                      '${context.tr('내 콤보')}  ${_combos.length} / $maxTerminalCombos',
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                  ),
                  Semantics(
                    identifier: 'combo-add',
                    child: TextButton.icon(
                      onPressed: _canAddCombo ? _editCombo : null,
                      icon: const Icon(Icons.add, size: 16),
                      label: Text(context.tr('콤보 추가')),
                    ),
                  ),
                ],
              ),
              SettingsCard(
                children: [
                  if (_combos.isEmpty)
                    ListTile(
                      dense: true,
                      title: Text(context.tr('저장한 콤보가 없습니다.')),
                    ),
                  for (final combo in _combos)
                    ListTile(
                      dense: true,
                      leading: const Icon(Icons.vpn_key_outlined, size: 18),
                      title: Text(combo.label),
                      subtitle: Text(combo.chord!.label.replaceAll('+', ' + ')),
                      trailing: const Icon(Icons.chevron_right, size: 16),
                      onTap: _isSaving ? null : () => _editCombo(combo),
                    ),
                ],
              ),
              const SizedBox(height: 18),
              Text(
                context.tr('입력 바 구성'),
                style: Theme.of(context).textTheme.titleSmall,
              ),
              const SizedBox(height: 8),
              SettingsCard(
                children: [
                  Semantics(
                    identifier: 'shortcut-configuration',
                    child: ExpansionTile(
                      title: Text(context.tr('표시할 키와 순서')),
                      initiallyExpanded: _showConfiguration,
                      onExpansionChanged: (expanded) =>
                          _showConfiguration = expanded,
                      children: [
                        for (final id in _order!)
                          _configurationRow(shortcutsById[id]!),
                        if (_removedDefaultIds.isNotEmpty)
                          TextButton(
                            onPressed: _isSaving ? null : _restoreDefaults,
                            child: Text(context.tr('기본값 복원')),
                          ),
                      ],
                    ),
                  ),
                  ListTile(
                    title: Text(context.tr('다른 세션 설정 가져오기')),
                    trailing: const Icon(Icons.chevron_right, size: 16),
                    onTap: _isSaving ? null : () => _chooseImport(profiles),
                  ),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _configurationRow(TerminalShortcut shortcut) {
    final ids = _order!.where(_selected.contains).toList();
    final position = ids.indexOf(shortcut.id);
    return Row(
      key: ValueKey('input-bar-${shortcut.id}'),
      children: [
        Expanded(
          child: CheckboxListTile(
            key: ValueKey(shortcut.id),
            controlAffinity: ListTileControlAffinity.leading,
            title: Text(context.tr(shortcut.label)),
            value: position >= 0,
            onChanged: _isSaving
                ? null
                : (visible) => setState(() {
                    if (visible == true) {
                      _selected.add(shortcut.id);
                      _order!
                        ..remove(shortcut.id)
                        ..add(shortcut.id);
                    } else {
                      _selected.remove(shortcut.id);
                    }
                  }),
          ),
        ),
        for (final direction in [-1, 1])
          IconButton(
            tooltip: context.tr(direction < 0 ? '앞으로' : '뒤로'),
            icon: Icon(
              direction < 0 ? Icons.arrow_upward : Icons.arrow_downward,
            ),
            onPressed:
                _isSaving ||
                    position < 0 ||
                    position + direction < 0 ||
                    position + direction >= ids.length
                ? null
                : () => setState(() {
                    final index = _order!.indexOf(shortcut.id);
                    final other = ids[position + direction];
                    _order![_order!.indexOf(other)] = shortcut.id;
                    _order![index] = other;
                  }),
          ),
        IconButton(
          tooltip: context.tr('삭제'),
          icon: const Icon(Icons.close),
          onPressed: _isSaving
              ? null
              : () => _confirmDeleteShortcut(context, shortcut),
        ),
      ],
    );
  }
}

class _LoadingState extends StatelessWidget {
  const _LoadingState({required this.hasError, required this.onRetry});

  final bool hasError;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) => Center(
    child: hasError
        ? TextButton(
            onPressed: onRetry,
            child: Text(context.tr('설정을 불러오지 못했어요 · 다시 시도')),
          )
        : CircularProgressIndicator(),
  );
}

class _ShortcutBarPreview extends StatelessWidget {
  const _ShortcutBarPreview({required this.enabled, required this.shortcuts});

  final bool enabled;
  final List<TerminalShortcut> shortcuts;

  @override
  Widget build(BuildContext context) {
    final emptyMessage = !enabled
        ? '입력 바 숨김'
        : shortcuts.isEmpty
        ? '표시할 키를 선택하세요.'
        : null;
    final colors = Theme.of(context).colorScheme;
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            height: 48,
            padding: const EdgeInsets.symmetric(horizontal: 14),
            alignment: Alignment.centerLeft,
            child: Text('❯ ▊', style: monoStyle(color: colors.primary)),
          ),
          Container(
            constraints: const BoxConstraints(minHeight: 44),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
            alignment: Alignment.centerLeft,
            decoration: BoxDecoration(
              color: colors.surfaceContainer,
              border: Border(top: BorderSide(color: colors.outlineVariant)),
            ),
            child: emptyMessage != null
                ? Text(
                    context.tr(emptyMessage),
                    style: TextStyle(color: colors.onSurfaceVariant),
                  )
                : SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      children: [
                        for (final shortcut in shortcuts)
                          Container(
                            margin: const EdgeInsets.only(right: 6),
                            padding: const EdgeInsets.symmetric(
                              horizontal: 6,
                              vertical: 4,
                            ),
                            decoration: BoxDecoration(
                              border: Border.all(color: colors.outlineVariant),
                              borderRadius: BorderRadius.circular(4),
                            ),
                            child: Text(
                              shortcut.label,
                              style: monoStyle(color: colors.onSurface),
                            ),
                          ),
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}

class _ImportModeSheet extends StatelessWidget {
  const _ImportModeSheet({required this.source});

  final SessionType source;

  @override
  Widget build(BuildContext context) => SafeArea(
    child: Padding(
      padding: EdgeInsets.symmetric(vertical: AppSizes.p16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: EdgeInsets.symmetric(horizontal: AppSizes.p24),
            child: Text(
              context.tr('{name} 설정을 어떻게 가져올까요?', {'name': source.name}),
              style: TextStyle(fontSize: 17, fontWeight: FontWeight.w700),
            ),
          ),
          SizedBox(height: AppSizes.p8),
          ListTile(
            title: Text(context.tr('합치기')),
            subtitle: Text(context.tr('같은 콤보는 건너뛰고 지금 설정에 더해요')),
            onTap: () => Navigator.pop(context, _ImportMode.merge),
          ),
          ListTile(
            title: Text(context.tr('덮어쓰기')),
            subtitle: Text(
              context.tr('지금 설정을 {name} 설정과 똑같이 바꿔요', {'name': source.name}),
            ),
            onTap: () => Navigator.pop(context, _ImportMode.overwrite),
          ),
        ],
      ),
    ),
  );
}
