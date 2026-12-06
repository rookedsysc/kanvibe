import 'package:flutter/material.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../ai_accounts/presentation/ai_accounts_screen.dart';
import '../../ai_accounts/presentation/widgets/usage_provider_card.dart';
import '../../board/presentation/board_screen.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../../board/presentation/widgets/header_usage_indicators.dart';
import '../../board/presentation/widgets/mobile_project_drawer.dart';
import '../../board/presentation/widgets/mobile_shell_theme.dart';
import '../../notifications/presentation/notification_center_screen.dart';
import '../../connection/presentation/desktop_connections_screen.dart';
import '../../notifications/presentation/notification_settings_screen.dart';
import '../../pane_layouts/presentation/pane_layouts_screen.dart';
import '../../task_create/domain/session_type.dart';
import '../../task_detail/presentation/widgets/terminal_shortcut_settings_page.dart';
import 'pc_preferences_page.dart';

enum _Category {
  general('일반', Icons.tune),
  notifications('알림', Icons.notifications_outlined),
  sync('동기화', Icons.sync),
  connections('모바일 연결', Icons.devices),
  accounts('AI 계정', Icons.account_circle_outlined),
  shortcuts('터미널 콤보', Icons.keyboard_outlined),
  layout('Pane 레이아웃', Icons.space_dashboard_outlined);

  const _Category(this.label, this.icon);
  final String label;
  final IconData icon;

  Widget page({VoidCallback? onBackToSettings}) => switch (this) {
    _Category.general => PcPreferencesPage(onBackToSettings: onBackToSettings),
    _Category.notifications => const NotificationSettingsScreen(),
    _Category.sync => PcPreferencesPage(
      sync: true,
      onBackToSettings: onBackToSettings,
    ),
    _Category.connections => const DesktopConnectionsScreen(embedded: true),
    _Category.accounts => const AiAccountsScreen(embedded: true),
    _Category.shortcuts => const TerminalShortcutSettingsPage(
      sessionType: SessionType.tmux,
      fromSettings: true,
    ),
    _Category.layout => const PaneLayoutsScreen(),
  };
}

class PcSettingsScreen extends StatefulWidget {
  const PcSettingsScreen({super.key}) : _initial = _Category.general;
  const PcSettingsScreen.accounts({super.key}) : _initial = _Category.accounts;

  final _Category _initial;
  @override
  State<PcSettingsScreen> createState() => _PcSettingsScreenState();
}

class _PcSettingsScreenState extends State<PcSettingsScreen> {
  late _Category selected = widget._initial;
  final phoneNavigator = GlobalKey<NavigatorState>();
  final navigators = {
    for (final category in _Category.values)
      category: GlobalKey<NavigatorState>(),
  };

  Future<void> _commands() async {
    final category = await showSearch<_Category?>(
      context: context,
      delegate: _SettingsCommands(context.tr('커맨드 팔레트')),
    );
    if (!mounted || category == null) return;
    if (phoneNavigator.currentState != null) {
      _openPhoneCategory(category);
    } else {
      setState(() => selected = category);
    }
  }

  void _leave() {
    final navigator = Navigator.of(context);
    if (navigator.canPop()) {
      navigator.pop();
    } else {
      navigator.pushReplacement(
        MaterialPageRoute<void>(builder: (_) => const BoardScreen()),
      );
    }
  }

  Widget _navigation() {
    final colors = Theme.of(context).colorScheme;
    final buttons = [
      for (final category in _Category.values)
        Semantics(
          selected: selected == category,
          child: TextButton.icon(
            key: ValueKey('settings-category-${category.name}'),
            style: TextButton.styleFrom(
              minimumSize: const Size(0, 38),
              padding: const EdgeInsets.symmetric(horizontal: 12),
              backgroundColor: selected == category
                  ? colors.primaryContainer.withValues(alpha: .36)
                  : null,
              foregroundColor: selected == category
                  ? colors.onSurface
                  : colors.onSurfaceVariant,
              alignment: Alignment.centerLeft,
              shape: const RoundedRectangleBorder(),
            ),
            onPressed: () => setState(() => selected = category),
            icon: Icon(category.icon, size: 16),
            label: Text(context.tr(category.label)),
          ),
        ),
    ];
    return SizedBox(width: 200, child: ListView(children: buttons));
  }

  Widget _phoneIndex(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    const groups = [
      ('환경설정', [_Category.general, _Category.notifications, _Category.sync]),
      ('연결 및 계정', [_Category.connections, _Category.accounts]),
      ('터미널', [_Category.shortcuts, _Category.layout]),
    ];
    return Scaffold(
      drawer: const MobileProjectDrawer(boardControls: []),
      backgroundColor: theme.brightness == Brightness.dark
          ? const Color(0xff151619)
          : colors.surface,
      appBar: AppBar(
        backgroundColor: theme.brightness == Brightness.dark
            ? const Color(0xff151619)
            : colors.surface,
        surfaceTintColor: Colors.transparent,
        toolbarHeight: 44,
        titleSpacing: 4,
        leadingWidth: 48,
        title: const Text('KanVibe', style: TextStyle(fontSize: 12)),
        actions: _phoneActions(context),
      ),
      body: SafeArea(
        top: false,
        child: ListView(
          padding: const EdgeInsets.fromLTRB(16, 20, 16, 32),
          children: [
            Text(
              context.tr('설정'),
              style: const TextStyle(
                fontSize: 26,
                height: 1.35,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: 26),
            for (final (heading, categories) in groups) ...[
              Padding(
                padding: const EdgeInsets.only(left: 2, bottom: 8),
                child: Text(
                  context.tr(heading),
                  style: TextStyle(
                    fontSize: 13,
                    height: 1.45,
                    color: colors.onSurfaceVariant,
                  ),
                ),
              ),
              DecoratedBox(
                decoration: BoxDecoration(
                  color: context.shellPanel,
                  border: Border.all(color: context.shellEdge),
                  borderRadius: BorderRadius.circular(9),
                ),
                child: Column(
                  children: [
                    for (final category in categories) ...[
                      if (category != categories.first)
                        const Divider(height: 1, thickness: 1),
                      InkWell(
                        key: ValueKey('settings-category-${category.name}'),
                        onTap: () => _openPhoneCategory(category),
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(minHeight: 53),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 13,
                              vertical: 8,
                            ),
                            child: Row(
                              children: [
                                SizedBox(
                                  width: 26,
                                  child: Icon(
                                    category.icon,
                                    size: 18,
                                    color: colors.onSurfaceVariant,
                                  ),
                                ),
                                const SizedBox(width: 12),
                                Expanded(
                                  child: Text(
                                    context.tr(category.label),
                                    style: const TextStyle(
                                      fontSize: 14,
                                      fontWeight: FontWeight.w500,
                                    ),
                                  ),
                                ),
                                Icon(
                                  Icons.chevron_right,
                                  size: 18,
                                  color: colors.onSurfaceVariant,
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
              const SizedBox(height: 23),
            ],
          ],
        ),
      ),
    );
  }

  List<Widget> _phoneActions(BuildContext context) => [
    IconButton(
      tooltip: context.tr('커맨드 팔레트'),
      icon: const Icon(Icons.search, size: 18),
      onPressed: _commands,
    ),
    const NotificationCenterButton(),
    const HeaderUsageIndicators(),
  ];

  void _openPhoneCategory(_Category category) {
    final navigator = phoneNavigator.currentState;
    if (navigator == null) return;
    navigator.popUntil((route) => route.isFirst);
    navigator.push(_phoneCategoryRoute(category));
  }

  MaterialPageRoute<void> _phoneCategoryRoute(_Category category) =>
      MaterialPageRoute<void>(
        builder: (routeContext) {
          void back() => Navigator.of(routeContext).pop();
          if (category == _Category.general || category == _Category.sync) {
            return category.page(onBackToSettings: back);
          }
          final showShellActions =
              category == _Category.shortcuts || category == _Category.accounts;
          return Scaffold(
            drawer: showShellActions ? const MobileProjectDrawer() : null,
            appBar: _categoryHeader(
              routeContext,
              '설정',
              key: const ValueKey('settings-index-back'),
              showShellActions: showShellActions,
              backgroundColor: category == _Category.accounts
                  ? routeContext.quotaPage
                  : null,
            ),
            body: category == _Category.shortcuts
                ? TerminalShortcutSettingsPage(
                    sessionType: SessionType.tmux,
                    fromSettings: true,
                    editorAppBar: (context) => _categoryHeader(
                      context,
                      '터미널 콤보',
                      key: const ValueKey('settings-combos-back'),
                      showShellActions: true,
                    ),
                  )
                : category.page(),
          );
        },
      );

  AppBar _categoryHeader(
    BuildContext context,
    String label, {
    required Key key,
    required bool showShellActions,
    Color? backgroundColor,
  }) => AppBar(
    backgroundColor: backgroundColor,
    automaticallyImplyLeading: showShellActions,
    toolbarHeight: 44,
    titleSpacing: 6,
    title: TextButton.icon(
      key: key,
      icon: const Icon(Icons.arrow_back_ios_new, size: 16),
      label: Text(context.tr(label), overflow: TextOverflow.ellipsis),
      onPressed: () => Navigator.of(context).pop(),
    ),
    actions: showShellActions ? _phoneActions(context) : null,
  );

  Widget _categoryNavigator(_Category category) {
    final navigator = navigators[category]!;
    return NavigatorPopHandler<void>(
      key: ValueKey(category),
      onPopWithResult: (_) => navigator.currentState?.pop(),
      child: Navigator(
        key: navigator,
        onGenerateRoute: (_) =>
            MaterialPageRoute<void>(builder: (_) => category.page()),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final wide = constraints.maxWidth > 760;
        return Scaffold(
          appBar: wide
              ? AppBar(
                  toolbarHeight: 44,
                  leading: BackButton(onPressed: _leave),
                  title: Text(context.tr('설정')),
                  actions: [
                    IconButton(
                      tooltip: context.tr('커맨드 팔레트'),
                      icon: const Icon(Icons.search),
                      onPressed: _commands,
                    ),
                  ],
                )
              : null,
          bottomNavigationBar: const BoardNavigation(settingsSelected: true),
          body: wide
              ? SafeArea(
                  child: Row(
                    children: [
                      _navigation(),
                      const VerticalDivider(width: 1),
                      Expanded(child: _categoryNavigator(selected)),
                    ],
                  ),
                )
              : NavigatorPopHandler<void>(
                  onPopWithResult: (_) => phoneNavigator.currentState?.pop(),
                  child: Navigator(
                    key: phoneNavigator,
                    onGenerateInitialRoutes: (_, _) => [
                      MaterialPageRoute<void>(builder: _phoneIndex),
                      if (widget._initial == _Category.accounts)
                        _phoneCategoryRoute(widget._initial),
                    ],
                  ),
                ),
        );
      },
    );
  }
}

class _SettingsCommands extends SearchDelegate<_Category?> {
  _SettingsCommands(String label) : super(searchFieldLabel: label);

  @override
  List<Widget> buildActions(BuildContext context) => [
    if (query.isNotEmpty)
      IconButton(
        tooltip: MaterialLocalizations.of(context).deleteButtonTooltip,
        icon: const Icon(Icons.clear),
        onPressed: () => query = '',
      ),
  ];

  @override
  Widget buildLeading(BuildContext context) =>
      BackButton(onPressed: () => close(context, null));

  @override
  Widget buildResults(BuildContext context) => buildSuggestions(context);

  @override
  Widget buildSuggestions(BuildContext context) => ListView(
    children: [
      for (final category in _Category.values)
        if (context
            .tr(category.label)
            .toLowerCase()
            .contains(query.toLowerCase()))
          ListTile(
            leading: Icon(category.icon),
            title: Text(context.tr(category.label)),
            onTap: () => close(context, category),
          ),
    ],
  );
}
