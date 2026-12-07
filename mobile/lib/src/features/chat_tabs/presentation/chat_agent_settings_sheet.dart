import 'package:flutter/cupertino.dart' show CupertinoSwitch;
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/network/desktop_client.dart';
import '../../../common/network/desktop_command.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/providers.dart';
import '../application/chat_tabs_controller.dart';
import '../domain/chat_agent_settings.dart';
import '../domain/chat_tab.dart';

/// Paseo의 에이전트 설정 시트. 제목 줄 아래에 모델·사고·Fast·Ultracode·모드 카드가 이어지고,
/// 모델 카드를 누르면 CLI별 모델 페이지로 넘어간다. 대화 중에 바꾼 값은 다음 메시지부터 적용된다
Future<void> showChatAgentSettingsSheet(BuildContext context, ChatTab tab) =>
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      showDragHandle: true,
      backgroundColor: context.colors.bgSurface,
      builder: (_) => ChatAgentSettingsSheet(tab: tab),
    );

class ChatAgentSettingsSheet extends ConsumerStatefulWidget {
  const ChatAgentSettingsSheet({required this.tab, super.key});
  final ChatTab tab;

  @override
  ConsumerState<ChatAgentSettingsSheet> createState() =>
      _ChatAgentSettingsSheetState();
}

class _ChatAgentSettingsSheetState
    extends ConsumerState<ChatAgentSettingsSheet> {
  ChatAgentSettingsState? _state;
  bool _isBusy = false;
  String? _error;
  bool _showsModels = false;

  ChatTabTarget get _target =>
      (taskId: widget.tab.taskId, tabId: widget.tab.id);

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _error = null);
    try {
      final connection = await _activeConnection();
      final state = await ref
          .read(chatTabsRepositoryProvider)
          .fetchAgentSettings(connection, _target);
      if (mounted) setState(() => _state = state);
    } catch (_) {
      if (mounted) setState(() => _error = '에이전트 설정을 불러오지 못했습니다.');
    }
  }

  Future<DesktopConnection> _activeConnection() async {
    final connection = (await ref.read(connectionControllerProvider.future))
        .activeConnection;
    if (connection == null) throw const DesktopDisconnectedException();
    return connection;
  }

  /// 바꾼 설정을 보낸다. `provider`를 주면 첫 메시지 전의 탭을 그 CLI로 먼저 바꾼다
  Future<void> _apply(
    ChatAgentSettings settings, {
    ChatTabProvider? provider,
  }) async {
    if (_isBusy) return;
    setState(() {
      _isBusy = true;
      _error = null;
    });
    try {
      final connection = await _activeConnection();
      final repository = ref.read(chatTabsRepositoryProvider);
      if (provider != null) {
        await repository.setProvider(connection, _target, provider);
      }
      final state = await repository.updateAgentSettings(
        connection,
        _target,
        settings,
      );
      if (mounted) setState(() => _state = state);
      // 탭 줄과 입력창의 설정 버튼 글도 새 값으로 다시 읽는다
      await ref.read(chatTabsProvider(widget.tab.taskId).notifier).refresh();
    } on DesktopRequestException catch (failure) {
      if (mounted) {
        setState(() => _error = failure.message ?? '에이전트 설정을 바꾸지 못했습니다.');
      }
    } catch (_) {
      if (mounted) setState(() => _error = '에이전트 설정을 바꾸지 못했습니다.');
    } finally {
      if (mounted) setState(() => _isBusy = false);
    }
  }

  void _update(ChatAgentSettings Function(ChatAgentSettings) change) {
    final state = _state;
    if (state != null) _apply(change(state.settings));
  }

  void _chooseModel(ChatTabProvider provider, String? model) {
    final state = _state;
    if (state == null) return;
    setState(() => _showsModels = false);
    // 다른 CLI로 바꾸면 그 CLI의 사고 강도·모드가 달라 고른 모델만 남긴다
    if (provider != state.provider) {
      _apply(ChatAgentSettings(model: model), provider: provider);
      return;
    }
    _apply(state.settings.copyWith(model: () => model, effort: () => null));
  }

  @override
  Widget build(BuildContext context) {
    final state = _state;
    final height = MediaQuery.sizeOf(context).height * 0.85;
    return Semantics(
      identifier: 'chat-agent-settings',
      container: true,
      child: SizedBox(
        height: height,
        child: Column(
          children: [
            _SheetHeader(
              title: context.tr(
                state != null && _showsModels ? '모델' : '에이전트 설정',
              ),
              onBack: state != null && _showsModels
                  ? () => setState(() => _showsModels = false)
                  : null,
            ),
            Divider(height: 1, color: context.colors.borderDefault),
            Expanded(
              child: switch (state) {
                null when _error != null => _SheetError(
                  message: context.tr(_error!),
                  onRetry: _load,
                ),
                null => const Center(child: CircularProgressIndicator()),
                final state when _showsModels => _ModelPage(
                  state: state,
                  isEnabled: !_isBusy,
                  onChoose: _chooseModel,
                ),
                final state => _HomePage(
                  state: state,
                  isBusy: _isBusy,
                  error: _error,
                  onOpenModels: () => setState(() => _showsModels = true),
                  onUpdate: _update,
                ),
              },
            ),
          ],
        ),
      ),
    );
  }
}

/// 시트 제목 줄. 모델 페이지에서는 왼쪽에 뒤로 버튼이 붙고, 오른쪽 닫기 버튼은 늘 있다
class _SheetHeader extends StatelessWidget {
  const _SheetHeader({required this.title, required this.onBack});
  final String title;
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(
      AppSizes.p8,
      0,
      AppSizes.p8,
      AppSizes.p8,
    ),
    child: Row(
      children: [
        if (onBack case final onBack?)
          IconButton(
            tooltip: MaterialLocalizations.of(context).backButtonTooltip,
            onPressed: onBack,
            icon: const Icon(Icons.arrow_back),
          )
        else
          const SizedBox(width: AppSizes.p8),
        const SizedBox(width: AppSizes.p4),
        Expanded(
          child: Text(
            title,
            style: Theme.of(context).textTheme.titleMedium
                ?.copyWith(fontWeight: FontWeight.w600),
          ),
        ),
        IconButton(
          tooltip: context.tr('닫기'),
          onPressed: () => Navigator.of(context).maybePop(),
          icon: const Icon(Icons.close),
        ),
      ],
    ),
  );
}

class _HomePage extends StatelessWidget {
  const _HomePage({
    required this.state,
    required this.isBusy,
    required this.error,
    required this.onOpenModels,
    required this.onUpdate,
  });
  final ChatAgentSettingsState state;
  final bool isBusy;
  final String? error;
  final VoidCallback onOpenModels;
  final void Function(ChatAgentSettings Function(ChatAgentSettings)) onUpdate;

  @override
  Widget build(BuildContext context) {
    final settings = state.settings;
    final levels = state.effortLevels;
    final modes = state.currentCatalog?.modes ?? const <ChatAgentMode>[];
    final toggles = _toggleRows(context);
    final secondary = Theme.of(context).textTheme.bodySmall
        ?.copyWith(color: context.colors.textSecondary);
    return ListView(
      padding: const EdgeInsets.all(AppSizes.p16),
      children: [
        _SettingsCard(children: [_modelRow(context)]),
        if (levels.isNotEmpty) ...[
          const SizedBox(height: AppSizes.p12),
          _SettingsCard(
            children: [
              _ThinkingSlider(
                levels: levels,
                effort: settings.effort,
                defaultEffort: state.currentModel?.defaultEffort,
                isEnabled: !isBusy,
                onChanged: (effort) => onUpdate(
                  (settings) => settings.copyWith(effort: () => effort),
                ),
              ),
            ],
          ),
        ],
        if (toggles.isNotEmpty) ...[
          const SizedBox(height: AppSizes.p12),
          _SettingsCard(children: toggles),
        ],
        if (modes.isNotEmpty) ...[
          Padding(
            padding: const EdgeInsets.fromLTRB(
              AppSizes.p4,
              AppSizes.p24,
              AppSizes.p4,
              AppSizes.p8,
            ),
            child: Text(context.tr('모드'), style: secondary),
          ),
          _SettingsCard(
            children: [
              for (final mode in modes)
                _ModeRow(
                  mode: mode,
                  isChecked: settings.mode == mode.id,
                  isEnabled: !isBusy,
                  onTap: () => onUpdate(
                    (settings) => settings.copyWith(mode: () => mode.id),
                  ),
                ),
            ],
          ),
        ],
        const SizedBox(height: AppSizes.p12),
        if (error case final error?)
          Text(
            context.tr(error),
            style: secondary?.copyWith(color: AppColors.statusError),
          ),
        Text(
          context.tr(isBusy ? '설정 적용 중…' : '바꾼 설정은 다음 메시지부터 적용됩니다.'),
          style: secondary,
        ),
      ],
    );
  }

  /// 모델 카드. 오른쪽에 지금 CLI 아이콘과 모델 이름을 보인다
  Widget _modelRow(BuildContext context) {
    final settings = state.settings;
    final modelLabel =
        state.currentModel?.label ?? settings.model ?? context.tr('기본 모델');
    return Semantics(
      identifier: 'chat-agent-model-row',
      button: true,
      child: _CardRow(
        onTap: isBusy ? null : onOpenModels,
        children: [
          Expanded(child: Text(context.tr('모델'))),
          _ProviderIcon(provider: state.provider),
          const SizedBox(width: AppSizes.p8),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 180),
            child: Text(
              modelLabel,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(color: context.colors.textSecondary),
            ),
          ),
          const SizedBox(width: AppSizes.p4),
          Icon(
            Icons.chevron_right,
            size: 20,
            color: context.colors.textSecondary,
          ),
        ],
      ),
    );
  }

  /// Fast·Ultracode 줄. 지금 모델이 받지 않는 스위치는 감춘다
  List<Widget> _toggleRows(BuildContext context) {
    final settings = state.settings;
    return [
      if (state.supports((model) => model.supportsFast))
        _ToggleRow(
          id: 'chat-agent-fast',
          icon: 'zap',
          label: 'Fast',
          value: settings.isFast,
          onChanged: isBusy
              ? null
              : (isOn) =>
                    onUpdate((settings) => settings.copyWith(isFast: isOn)),
        ),
      if (state.supports((model) => model.supportsUltracode))
        _ToggleRow(
          id: 'chat-agent-ultracode',
          icon: 'workflow',
          label: 'Ultracode',
          value: settings.isUltracode,
          onChanged: isBusy
              ? null
              : (isOn) => onUpdate(
                  (settings) => settings.copyWith(isUltracode: isOn),
                ),
        ),
    ];
  }
}

class _ToggleRow extends StatelessWidget {
  const _ToggleRow({
    required this.id,
    required this.icon,
    required this.label,
    required this.value,
    required this.onChanged,
  });
  final String id;
  final String icon;
  final String label;
  final bool value;
  final ValueChanged<bool>? onChanged;

  @override
  Widget build(BuildContext context) {
    final onChanged = this.onChanged;
    return Semantics(
      identifier: id,
      toggled: value,
      child: _CardRow(
        onTap: onChanged == null ? null : () => onChanged(!value),
        children: [
          _LucideIcon(name: icon, color: context.colors.textSecondary),
          const SizedBox(width: AppSizes.p12),
          Expanded(child: Text(label)),
          CupertinoSwitch(
            value: value,
            activeTrackColor: AppColors.brandPrimary,
            inactiveTrackColor: context.colors.borderDefault,
            onChanged: onChanged,
          ),
        ],
      ),
    );
  }
}

/// 사고 강도. Paseo처럼 굵은 알약 막대 위에 단계마다 점이 있고, 누르거나 끌어 단계를 고른다.
/// 고르지 않았으면 "기본"으로 보이고 손잡이는 CLI 기본 단계(모르면 가운데)에 회색으로 선다
class _ThinkingSlider extends StatefulWidget {
  const _ThinkingSlider({
    required this.levels,
    required this.effort,
    required this.defaultEffort,
    required this.isEnabled,
    required this.onChanged,
  });
  final List<ChatEffortLevel> levels;
  final String? effort;
  final String? defaultEffort;
  final bool isEnabled;
  final ValueChanged<String?> onChanged;

  @override
  State<_ThinkingSlider> createState() => _ThinkingSliderState();
}

class _ThinkingSliderState extends State<_ThinkingSlider> {
  /// 끄는 동안 손가락 밑 단계. 손을 떼야 설정을 보낸다
  int? _dragIndex;

  int get _position {
    final levels = widget.levels;
    final chosen = levels.indexWhere((level) => level.id == widget.effort);
    if (chosen >= 0) return chosen;
    final fallback = levels.indexWhere(
      (level) => level.id == widget.defaultEffort,
    );
    return fallback >= 0 ? fallback : levels.length ~/ 2;
  }

  int _indexAt(double dx, double width) {
    final steps = widget.levels.length - 1;
    if (steps <= 0) return 0;
    final usable = width - _EffortTrackPainter.knobInset * 2;
    final ratio = ((dx - _EffortTrackPainter.knobInset) / usable).clamp(0, 1);
    return (ratio * steps).round();
  }

  void _commit(int index) {
    setState(() => _dragIndex = null);
    final level = widget.levels[index];
    if (level.id != widget.effort) widget.onChanged(level.id);
  }

  @override
  Widget build(BuildContext context) {
    final levels = widget.levels;
    final position = _dragIndex ?? _position;
    final isDefault = widget.effort == null && _dragIndex == null;
    final current = isDefault ? context.tr('기본') : levels[position].label;
    final secondary = TextStyle(color: context.colors.textSecondary);
    final fill = isDefault ? context.colors.textMuted : AppColors.statusDone;
    return Padding(
      padding: const EdgeInsets.all(AppSizes.p16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              _LucideIcon(name: 'brain', color: context.colors.textSecondary),
              const SizedBox(width: AppSizes.p12),
              Expanded(child: Text(context.tr('사고'))),
              Text(current, style: secondary),
            ],
          ),
          if (levels.length > 1) ...[
            const SizedBox(height: AppSizes.p16),
            Semantics(
              identifier: 'chat-agent-effort',
              slider: true,
              value: current,
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final width = constraints.maxWidth;
                  return GestureDetector(
                    key: const ValueKey('chat-agent-effort-track'),
                    behavior: HitTestBehavior.opaque,
                    onTapUp: widget.isEnabled
                        ? (details) =>
                              _commit(_indexAt(details.localPosition.dx, width))
                        : null,
                    onHorizontalDragUpdate: widget.isEnabled
                        ? (details) => setState(
                            () => _dragIndex = _indexAt(
                              details.localPosition.dx,
                              width,
                            ),
                          )
                        : null,
                    onHorizontalDragEnd: widget.isEnabled
                        ? (_) => _commit(_dragIndex ?? position)
                        : null,
                    child: CustomPaint(
                      size: Size(width, _EffortTrackPainter.height),
                      painter: _EffortTrackPainter(
                        steps: levels.length,
                        position: position,
                        fill: fill,
                        track: context.colors.borderDefault,
                        dot: context.colors.textMuted,
                        knob: context.colors.bgSurface,
                      ),
                    ),
                  );
                },
              ),
            ),
          ],
          const SizedBox(height: AppSizes.p8),
          Row(
            children: [
              Text(levels.first.label, style: secondary),
              const Spacer(),
              Text(levels.last.label, style: secondary),
            ],
          ),
        ],
      ),
    );
  }
}

/// 알약 막대, 채움, 단계 점, 테두리 있는 흰 손잡이를 그린다
class _EffortTrackPainter extends CustomPainter {
  _EffortTrackPainter({
    required this.steps,
    required this.position,
    required this.fill,
    required this.track,
    required this.dot,
    required this.knob,
  });
  static const height = 32.0;
  static const knobInset = height / 2;
  final int steps;
  final int position;
  final Color fill;
  final Color track;
  final Color dot;
  final Color knob;

  @override
  void paint(Canvas canvas, Size size) {
    const radius = Radius.circular(height / 2);
    final usable = size.width - knobInset * 2;
    double centerOf(int index) =>
        knobInset + (steps <= 1 ? 0 : usable * index / (steps - 1));
    final knobCenter = Offset(centerOf(position), height / 2);
    canvas.drawRRect(
      RRect.fromLTRBR(0, 0, size.width, height, radius),
      Paint()..color = track,
    );
    canvas.drawRRect(
      RRect.fromLTRBR(0, 0, knobCenter.dx + knobInset, height, radius),
      Paint()..color = fill,
    );
    for (var index = 0; index < steps; index++) {
      if (index == position) continue;
      final isFilled = index < position;
      canvas.drawCircle(
        Offset(centerOf(index), height / 2),
        3.5,
        Paint()..color = isFilled ? knob.withValues(alpha: 0.8) : dot,
      );
    }
    canvas.drawCircle(knobCenter, knobInset - 3, Paint()..color = knob);
    canvas.drawCircle(
      knobCenter,
      knobInset - 3,
      Paint()
        ..color = fill
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2,
    );
  }

  @override
  bool shouldRepaint(_EffortTrackPainter old) =>
      old.steps != steps ||
      old.position != position ||
      old.fill != fill ||
      old.track != track ||
      old.dot != dot ||
      old.knob != knob;
}

/// 권한 모드 한 줄. Paseo처럼 모드마다 방패 아이콘을 두고, 위험한 모드(Bypass·Full access)는 경고 색으로 그린다
class _ModeRow extends StatelessWidget {
  const _ModeRow({
    required this.mode,
    required this.isChecked,
    required this.isEnabled,
    required this.onTap,
  });
  final ChatAgentMode mode;
  final bool isChecked;
  final bool isEnabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final accent = mode.isDangerous ? context.colors.warningText : null;
    return Semantics(
      identifier: 'chat-agent-mode-${mode.id}',
      selected: isChecked,
      button: true,
      child: _CardRow(
        onTap: isEnabled && !isChecked ? onTap : null,
        children: [
          _LucideIcon(
            name: modeIconName(mode),
            color: accent ?? context.colors.textSecondary,
          ),
          const SizedBox(width: AppSizes.p12),
          Expanded(
            child: Text(mode.label, style: TextStyle(color: accent)),
          ),
          if (isChecked)
            Icon(
              Icons.check,
              size: 20,
              color: accent ?? context.colors.textPrimary,
            ),
        ],
      ),
    );
  }
}

/// 모드 ID별 lucide 방패 아이콘(Paseo와 같은 짝). 모르는 모드는 위험 여부로 고른다
String modeIconName(ChatAgentMode mode) => switch (mode.id) {
  'plan' => 'shield-ellipsis',
  'default' => 'shield',
  'acceptEdits' => 'shield-plus',
  'auto' => 'shield-check',
  _ when mode.isDangerous => 'shield-off',
  _ => 'shield',
};

/// 모델 페이지. CLI마다 접을 수 있는 카드로 보이고(처음에는 지금 CLI만 펼친다),
/// 아래 고정 검색창이 두 CLI의 모델을 함께 거른다. 대화를 시작한 탭은 그 CLI의 모델만 보인다
class _ModelPage extends StatefulWidget {
  const _ModelPage({
    required this.state,
    required this.isEnabled,
    required this.onChoose,
  });
  final ChatAgentSettingsState state;
  final bool isEnabled;
  final void Function(ChatTabProvider provider, String? model) onChoose;

  @override
  State<_ModelPage> createState() => _ModelPageState();
}

class _ModelPageState extends State<_ModelPage> {
  final _search = TextEditingController();
  late final Set<ChatTabProvider> _collapsed = {
    for (final catalog in widget.state.catalogs)
      if (catalog.provider != widget.state.provider) catalog.provider,
  };

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  bool _matches(String query, String label, String description) =>
      query.isEmpty ||
      label.toLowerCase().contains(query) ||
      description.toLowerCase().contains(query);

  @override
  Widget build(BuildContext context) {
    final state = widget.state;
    final catalogs = state.catalogs.where(
      (catalog) =>
          state.canChangeProvider || catalog.provider == state.provider,
    );
    return Column(
      children: [
        Expanded(
          child: ListenableBuilder(
            listenable: _search,
            builder: (context, _) {
              final query = _search.text.trim().toLowerCase();
              return ListView(
                padding: const EdgeInsets.all(AppSizes.p16),
                children: [
                  for (final catalog in catalogs)
                    ?_providerCard(context, catalog, query),
                ],
              );
            },
          ),
        ),
        Divider(height: 1, color: context.colors.borderDefault),
        Padding(
          padding: const EdgeInsets.all(AppSizes.p16),
          child: Semantics(
            identifier: 'chat-agent-model-search',
            child: TextField(
              controller: _search,
              decoration: InputDecoration(
                prefixIcon: Icon(
                  Icons.search,
                  color: context.colors.textSecondary,
                ),
                hintText: context.tr('모든 모델 검색...'),
                filled: true,
                fillColor: context.colors.bgPage,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(AppSizes.radiusDialog),
                  borderSide: BorderSide(color: context.colors.borderDefault),
                ),
                enabledBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(AppSizes.radiusDialog),
                  borderSide: BorderSide(color: context.colors.borderDefault),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  /// CLI 카드 하나. 검색 중에는 맞는 모델이 없는 CLI를 숨기고, 맞는 CLI는 접혀 있어도 펼친다
  Widget? _providerCard(
    BuildContext context,
    ChatAgentCatalog catalog,
    String query,
  ) {
    final state = widget.state;
    final isCurrentProvider = catalog.provider == state.provider;
    final defaultLabel = context.tr('기본 모델');
    final defaultDescription = context.tr('CLI 설정의 모델을 씁니다');
    final rows = <Widget>[
      for (final model in catalog.models)
        if (_matches(query, model.label, model.description))
          _modelRow(
            provider: catalog.provider,
            model: model.id,
            label: model.label,
            description: model.description,
            isChecked: isCurrentProvider && state.settings.model == model.id,
          ),
      if (_matches(query, defaultLabel, defaultDescription))
        _modelRow(
          provider: catalog.provider,
          model: null,
          label: defaultLabel,
          description: defaultDescription,
          isChecked: isCurrentProvider && state.settings.model == null,
        ),
    ];
    if (query.isNotEmpty && rows.isEmpty) return null;
    final isCollapsed = query.isEmpty && _collapsed.contains(catalog.provider);
    return Padding(
      padding: const EdgeInsets.only(bottom: AppSizes.p12),
      child: _SettingsCard(
        children: [
          Semantics(
            identifier: 'chat-agent-provider-${catalog.provider.name}',
            button: true,
            expanded: !isCollapsed,
            child: _CardRow(
              onTap: () => setState(() {
                if (!_collapsed.remove(catalog.provider)) {
                  _collapsed.add(catalog.provider);
                }
              }),
              children: [
                _ProviderIcon(provider: catalog.provider),
                const SizedBox(width: AppSizes.p12),
                Expanded(child: Text(catalog.provider.label)),
                Icon(
                  isCollapsed ? Icons.expand_more : Icons.expand_less,
                  size: 20,
                  color: context.colors.textSecondary,
                ),
              ],
            ),
          ),
          if (!isCollapsed) ...rows,
        ],
      ),
    );
  }

  /// 모델 한 줄. Paseo처럼 이름 뒤에 설명을 한 줄로 이어 붙이고 넘치면 말줄임한다
  Widget _modelRow({
    required ChatTabProvider provider,
    required String? model,
    required String label,
    required String description,
    required bool isChecked,
  }) => Semantics(
    identifier: 'chat-agent-model-${provider.name}-${model ?? 'default'}',
    selected: isChecked,
    button: true,
    child: _CardRow(
      onTap: widget.isEnabled && !isChecked
          ? () => widget.onChoose(provider, model)
          : null,
      children: [
        _ProviderIcon(provider: provider),
        const SizedBox(width: AppSizes.p12),
        Text(label, style: const TextStyle(fontWeight: FontWeight.w500)),
        const SizedBox(width: AppSizes.p8),
        Expanded(
          child: Text(
            description,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(color: context.colors.textSecondary),
          ),
        ),
        if (isChecked)
          Padding(
            padding: const EdgeInsets.only(left: AppSizes.p8),
            child: Icon(
              Icons.check,
              size: 20,
              color: context.colors.textPrimary,
            ),
          ),
      ],
    ),
  );
}

/// Paseo 시트의 회색 카드. 줄 사이에 얇은 구분선을 긋고, 줄을 누르면 물결이 카드 위에 보이도록 Material로 칠한다
class _SettingsCard extends StatelessWidget {
  const _SettingsCard({required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Material(
    color: context.colors.bgPage,
    clipBehavior: Clip.antiAlias,
    shape: RoundedRectangleBorder(
      side: BorderSide(color: context.colors.borderDefault),
      borderRadius: BorderRadius.circular(AppSizes.radiusDialog),
    ),
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final (index, child) in children.indexed) ...[
          if (index > 0)
            Divider(height: 1, color: context.colors.borderDefault),
          child,
        ],
      ],
    ),
  );
}

/// 카드 안 한 줄(높이 52 이상). `onTap`이 없으면 누를 수 없다
class _CardRow extends StatelessWidget {
  const _CardRow({required this.children, this.onTap});
  final List<Widget> children;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    child: ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 52),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: AppSizes.p16,
          vertical: AppSizes.p8,
        ),
        child: DefaultTextStyle.merge(
          style: TextStyle(fontSize: 16, color: context.colors.textPrimary),
          child: Row(children: children),
        ),
      ),
    ),
  );
}

/// lucide 선 아이콘(`assets/icons/lucide/`). Paseo가 쓰는 아이콘과 같은 그림이다
class _LucideIcon extends StatelessWidget {
  const _LucideIcon({required this.name, required this.color});
  final String name;
  final Color color;

  @override
  Widget build(BuildContext context) => SvgPicture.asset(
    'assets/icons/lucide/$name.svg',
    width: 20,
    height: 20,
    colorFilter: ColorFilter.mode(color, BlendMode.srcIn),
  );
}

/// CLI 로고를 보조 글자색 한 가지로 그린다(Paseo처럼 회색 아이콘)
class _ProviderIcon extends StatelessWidget {
  const _ProviderIcon({required this.provider});
  final ChatTabProvider provider;

  @override
  Widget build(BuildContext context) => SvgPicture.asset(
    switch (provider) {
      ChatTabProvider.claude => 'assets/providers/claude-color.svg',
      // 색 로고는 흰 바탕 사각형까지 칠해져 한 색으로 칠하면 네모가 된다
      ChatTabProvider.codex => 'assets/providers/codex-mono.svg',
    },
    width: 18,
    height: 18,
    semanticsLabel: provider.label,
    colorFilter: ColorFilter.mode(
      context.colors.textSecondary,
      BlendMode.srcIn,
    ),
  );
}

class _SheetError extends StatelessWidget {
  const _SheetError({required this.message, required this.onRetry});
  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) => Center(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(message),
        TextButton(onPressed: onRetry, child: Text(context.tr('다시 확인'))),
      ],
    ),
  );
}
