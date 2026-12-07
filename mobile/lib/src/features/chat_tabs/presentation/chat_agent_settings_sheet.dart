import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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
import 'chat_tab_view.dart' show chatTabProviderColor;

/// Paseo의 에이전트 설정 시트. 모델 줄을 누르면 CLI별 모델 페이지로 넘어가고,
/// 홈에는 사고 강도·Fast·Ultracode·권한 모드가 이어진다. 대화 중에 바꾼 값은 다음 메시지부터 적용된다
Future<void> showChatAgentSettingsSheet(BuildContext context, ChatTab tab) =>
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      showDragHandle: true,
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
        child: switch (state) {
          null when _error != null => _SheetError(
            message: context.tr(_error!),
            onRetry: _load,
          ),
          null => const Center(child: CircularProgressIndicator()),
          final state when _showsModels => _ModelPage(
            state: state,
            isEnabled: !_isBusy,
            onBack: () => setState(() => _showsModels = false),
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
    );
  }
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
    final showsFast = state.supports((model) => model.supportsFast);
    final showsUltracode = state.supports((model) => model.supportsUltracode);
    final modelLabel =
        state.currentModel?.label ?? settings.model ?? context.tr('기본 모델');
    return ListView(
      padding: const EdgeInsets.fromLTRB(
        AppSizes.p16,
        0,
        AppSizes.p16,
        AppSizes.p24,
      ),
      children: [
        Text(
          context.tr('에이전트 설정'),
          style: Theme.of(context).textTheme.titleMedium,
        ),
        const SizedBox(height: AppSizes.p12),
        _SettingsCard(
          child: Semantics(
            identifier: 'chat-agent-model-row',
            button: true,
            child: ListTile(
              enabled: !isBusy,
              title: Text(context.tr('모델')),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  CircleAvatar(
                    radius: 4,
                    backgroundColor: chatTabProviderColor(state.provider),
                  ),
                  const SizedBox(width: AppSizes.p8),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 160),
                    child: Text(modelLabel, overflow: TextOverflow.ellipsis),
                  ),
                  const Icon(Icons.chevron_right),
                ],
              ),
              onTap: onOpenModels,
            ),
          ),
        ),
        if (levels.isNotEmpty) ...[
          const SizedBox(height: AppSizes.p16),
          _ThinkingSlider(
            levels: levels,
            effort: settings.effort,
            defaultEffort: state.currentModel?.defaultEffort,
            isEnabled: !isBusy,
            onChanged: (effort) =>
                onUpdate((settings) => settings.copyWith(effort: () => effort)),
          ),
        ],
        if (showsFast || showsUltracode) ...[
          const SizedBox(height: AppSizes.p16),
          _SettingsCard(
            child: Column(
              children: [
                if (showsFast)
                  Semantics(
                    identifier: 'chat-agent-fast',
                    child: SwitchListTile(
                      secondary: const Icon(Icons.bolt_outlined),
                      title: const Text('Fast'),
                      subtitle: Text(context.tr('더 빠른 속도로 응답합니다')),
                      value: settings.isFast,
                      onChanged: isBusy
                          ? null
                          : (isOn) => onUpdate(
                              (settings) => settings.copyWith(isFast: isOn),
                            ),
                    ),
                  ),
                if (showsUltracode)
                  Semantics(
                    identifier: 'chat-agent-ultracode',
                    child: SwitchListTile(
                      secondary: const Icon(Icons.auto_awesome_outlined),
                      title: const Text('Ultracode'),
                      subtitle: Text(context.tr('큰 작업은 워크플로를 계획해 나눠 맡깁니다')),
                      value: settings.isUltracode,
                      onChanged: isBusy
                          ? null
                          : (isOn) => onUpdate(
                              (settings) =>
                                  settings.copyWith(isUltracode: isOn),
                            ),
                    ),
                  ),
              ],
            ),
          ),
        ],
        if (modes.isNotEmpty) ...[
          const SizedBox(height: AppSizes.p16),
          _SectionTitle(text: context.tr('모드')),
          _SettingsCard(
            child: Column(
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
          ),
        ],
        const SizedBox(height: AppSizes.p12),
        if (error case final error?)
          Text(
            context.tr(error),
            style: Theme.of(context).textTheme.bodySmall
                ?.copyWith(color: AppColors.statusError),
          ),
        Text(
          context.tr(isBusy ? '설정 적용 중…' : '바꾼 설정은 다음 메시지부터 적용됩니다.'),
          style: Theme.of(context).textTheme.bodySmall
              ?.copyWith(color: context.colors.textSecondary),
        ),
      ],
    );
  }
}

/// 사고 강도. 고르지 않았으면 "기본"으로 보이고, 손잡이는 CLI 기본 단계(모르면 가운데)에 둔다
class _ThinkingSlider extends StatelessWidget {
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

  int get _position {
    final chosen = levels.indexWhere((level) => level.id == effort);
    if (chosen >= 0) return chosen;
    final fallback = levels.indexWhere((level) => level.id == defaultEffort);
    return fallback >= 0 ? fallback : levels.length ~/ 2;
  }

  @override
  Widget build(BuildContext context) {
    final position = _position;
    final current = effort == null ? context.tr('기본') : levels[position].label;
    final secondary = Theme.of(context).textTheme.bodySmall
        ?.copyWith(color: context.colors.textSecondary);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            _SectionTitle(text: context.tr('사고')),
            const Spacer(),
            Text(current, style: Theme.of(context).textTheme.bodyMedium),
            if (effort != null)
              TextButton(
                onPressed: isEnabled ? () => onChanged(null) : null,
                child: Text(context.tr('기본값')),
              ),
          ],
        ),
        if (levels.length > 1)
          Semantics(
            identifier: 'chat-agent-effort',
            child: Slider(
              value: position.toDouble(),
              max: (levels.length - 1).toDouble(),
              divisions: levels.length - 1,
              activeColor: effort == null
                  ? context.colors.textMuted
                  : AppColors.statusDone,
              label: levels[position].label,
              onChanged: isEnabled
                  ? (value) => onChanged(levels[value.round()].id)
                  : null,
            ),
          ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: AppSizes.p16),
          child: Row(
            children: [
              Text(levels.first.label, style: secondary),
              const Spacer(),
              Text(levels.last.label, style: secondary),
            ],
          ),
        ),
      ],
    );
  }
}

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
    // 위험한 모드(Bypass·Full access)는 경고 색으로 구분한다
    final accent = mode.isDangerous ? context.colors.warningText : null;
    return Semantics(
      identifier: 'chat-agent-mode-${mode.id}',
      selected: isChecked,
      child: ListTile(
        enabled: isEnabled,
        title: Text(mode.label, style: TextStyle(color: accent)),
        subtitle: Text(mode.description),
        trailing: isChecked
            ? Icon(Icons.check, color: accent ?? AppColors.brandPrimary)
            : null,
        onTap: isChecked ? null : onTap,
      ),
    );
  }
}

/// 모델 페이지. CLI마다 접을 수 있는 묶음으로 보이고, 아래 검색창이 두 CLI의 모델을 함께 거른다.
/// 대화를 시작한 탭은 그 CLI의 모델만 보인다
class _ModelPage extends StatefulWidget {
  const _ModelPage({
    required this.state,
    required this.isEnabled,
    required this.onBack,
    required this.onChoose,
  });
  final ChatAgentSettingsState state;
  final bool isEnabled;
  final VoidCallback onBack;
  final void Function(ChatTabProvider provider, String? model) onChoose;

  @override
  State<_ModelPage> createState() => _ModelPageState();
}

class _ModelPageState extends State<_ModelPage> {
  final _search = TextEditingController();
  final _collapsed = <ChatTabProvider>{};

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
        Row(
          children: [
            IconButton(
              tooltip: context.tr('뒤로'),
              onPressed: widget.onBack,
              icon: const Icon(Icons.arrow_back),
            ),
            Text(
              context.tr('모델'),
              style: Theme.of(context).textTheme.titleMedium,
            ),
          ],
        ),
        Expanded(
          child: ListenableBuilder(
            listenable: _search,
            builder: (context, _) {
              final query = _search.text.trim().toLowerCase();
              return ListView(
                padding: const EdgeInsets.symmetric(horizontal: AppSizes.p16),
                children: [
                  for (final catalog in catalogs)
                    _providerSection(context, catalog, query),
                ],
              );
            },
          ),
        ),
        Padding(
          padding: const EdgeInsets.all(AppSizes.p16),
          child: Semantics(
            identifier: 'chat-agent-model-search',
            child: TextField(
              controller: _search,
              decoration: InputDecoration(
                prefixIcon: const Icon(Icons.search),
                hintText: context.tr('모든 모델 검색...'),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _providerSection(
    BuildContext context,
    ChatAgentCatalog catalog,
    String query,
  ) {
    final state = widget.state;
    final isCurrentProvider = catalog.provider == state.provider;
    final isCollapsed = _collapsed.contains(catalog.provider);
    final defaultLabel = context.tr('기본 모델');
    final defaultDescription = context.tr('CLI 설정의 모델을 씁니다');
    final rows = <Widget>[
      if (_matches(query, defaultLabel, defaultDescription))
        _modelRow(
          provider: catalog.provider,
          model: null,
          label: defaultLabel,
          description: defaultDescription,
          isChecked: isCurrentProvider && state.settings.model == null,
        ),
      for (final model in catalog.models)
        if (_matches(query, model.label, model.description))
          _modelRow(
            provider: catalog.provider,
            model: model.id,
            label: model.label,
            description: model.description,
            isChecked: isCurrentProvider && state.settings.model == model.id,
          ),
    ];
    return Padding(
      padding: const EdgeInsets.only(bottom: AppSizes.p12),
      child: _SettingsCard(
        child: Column(
          children: [
            Semantics(
              identifier: 'chat-agent-provider-${catalog.provider.name}',
              button: true,
              child: ListTile(
                leading: CircleAvatar(
                  radius: 5,
                  backgroundColor: chatTabProviderColor(catalog.provider),
                ),
                title: Text(catalog.provider.label),
                trailing: Icon(
                  isCollapsed ? Icons.expand_more : Icons.expand_less,
                ),
                onTap: () => setState(() {
                  if (!_collapsed.remove(catalog.provider)) {
                    _collapsed.add(catalog.provider);
                  }
                }),
              ),
            ),
            if (!isCollapsed) ...rows,
          ],
        ),
      ),
    );
  }

  Widget _modelRow({
    required ChatTabProvider provider,
    required String? model,
    required String label,
    required String description,
    required bool isChecked,
  }) => Semantics(
    identifier: 'chat-agent-model-${provider.name}-${model ?? 'default'}',
    selected: isChecked,
    child: ListTile(
      enabled: widget.isEnabled,
      title: Text(label),
      subtitle: description.isEmpty ? null : Text(description),
      trailing: isChecked
          ? const Icon(Icons.check, color: AppColors.brandPrimary)
          : null,
      onTap: isChecked ? null : () => widget.onChoose(provider, model),
    ),
  );
}

class _SettingsCard extends StatelessWidget {
  const _SettingsCard({required this.child});
  final Widget child;

  /// 줄을 눌렀을 때 물결이 카드 배경 위에 보이도록 배경을 Material로 칠한다
  @override
  Widget build(BuildContext context) => Material(
    color: context.colors.bgSurface,
    clipBehavior: Clip.antiAlias,
    shape: RoundedRectangleBorder(
      side: BorderSide(color: context.colors.borderDefault),
      borderRadius: BorderRadius.circular(AppSizes.radiusLg),
    ),
    child: child,
  );
}

class _SectionTitle extends StatelessWidget {
  const _SectionTitle({required this.text});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: AppSizes.p8),
    child: Text(
      text,
      style: Theme.of(context).textTheme.labelLarge
          ?.copyWith(color: context.colors.textSecondary),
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
