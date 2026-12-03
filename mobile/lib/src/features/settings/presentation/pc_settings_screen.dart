import 'package:flutter/material.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../ai_accounts/presentation/ai_accounts_screen.dart';
import '../../board/presentation/board_screen.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../../connection/presentation/desktop_connections_screen.dart';
import '../../notifications/presentation/notification_settings_screen.dart';
import '../../pane_layouts/presentation/pane_layouts_screen.dart';
import '../../task_create/domain/session_type.dart';
import '../../task_detail/presentation/widgets/terminal_shortcut_settings_page.dart';
import 'device_preferences_screen.dart';
import 'pc_preferences_page.dart';

enum _Category {
  general('일반', Icons.tune),
  notifications('알림', Icons.notifications_outlined),
  sync('동기화', Icons.sync),
  connections('데스크톱 연결', Icons.devices),
  accounts('AI 계정', Icons.account_circle_outlined),
  shortcuts('단축키', Icons.keyboard_outlined),
  layout('Pane 레이아웃', Icons.space_dashboard_outlined),
  device('기기 설정', Icons.phone_android);

  const _Category(this.label, this.icon);
  final String label;
  final IconData icon;

  Widget page() => switch (this) {
    _Category.general => const PcPreferencesPage(embedded: true),
    _Category.notifications => const NotificationSettingsScreen(),
    _Category.sync => const PcPreferencesPage(sync: true, embedded: true),
    _Category.connections => const DesktopConnectionsScreen(),
    _Category.accounts => const AiAccountsScreen(embedded: true),
    _Category.shortcuts => const _ShortcutProfiles(),
    _Category.layout => const PaneLayoutsScreen(),
    _Category.device => const DevicePreferencesScreen(),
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
  final navigators = {
    for (final category in _Category.values)
      category: GlobalKey<NavigatorState>(),
  };

  Future<void> _commands() async {
    final category = await showSearch<_Category?>(
      context: context,
      delegate: _SettingsCommands(context.tr('커맨드 팔레트')),
    );
    if (mounted && category != null) {
      _select(category, MediaQuery.sizeOf(context).width >= 762);
    }
  }

  void _select(_Category category, bool wide) {
    if (category == _Category.accounts &&
        !wide &&
        selected != _Category.accounts) {
      Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => const PcSettingsScreen.accounts(),
        ),
      );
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

  Widget _navigation(bool wide) {
    final colors = Theme.of(context).colorScheme;
    final buttons = [
      for (final category in _Category.values)
        Semantics(
          selected: selected == category,
          child: TextButton.icon(
            key: ValueKey('settings-category-${category.name}'),
            style: TextButton.styleFrom(
              minimumSize: Size(0, wide ? 38 : 42),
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
            onPressed: () => _select(category, wide),
            icon: Icon(category.icon, size: 16),
            label: Text(context.tr(category.label)),
          ),
        ),
    ];
    return wide
        ? SizedBox(width: 200, child: ListView(children: buttons))
        : SizedBox(
            height: 42,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 8),
              children: buttons,
            ),
          );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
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
      ),
      bottomNavigationBar: const BoardNavigation(settingsSelected: true),
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, constraints) {
            final navigator = navigators[selected]!;
            final body = Expanded(
              child: NavigatorPopHandler<void>(
                key: ValueKey(selected),
                onPopWithResult: (_) => navigator.currentState?.pop(),
                child: Navigator(
                  key: navigator,
                  onGenerateRoute: (_) =>
                      MaterialPageRoute<void>(builder: (_) => selected.page()),
                ),
              ),
            );
            return constraints.maxWidth >= 762
                ? Row(
                    children: [
                      _navigation(true),
                      const VerticalDivider(width: 1),
                      body,
                    ],
                  )
                : Column(
                    children: [
                      if (selected != _Category.accounts) ...[
                        _navigation(false),
                        const Divider(height: 1),
                      ],
                      body,
                    ],
                  );
          },
        ),
      ),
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

class _ShortcutProfiles extends StatelessWidget {
  const _ShortcutProfiles();

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(toolbarHeight: 44, title: Text(context.tr('단축키'))),
    body: SafeArea(
      child: ListView(
        children: [
          for (final type in SessionType.values)
            ListTile(
              title: Text(type.wireValue),
              trailing: const Icon(Icons.chevron_right),
              onTap: () => Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) =>
                      TerminalShortcutSettingsPage(sessionType: type),
                ),
              ),
            ),
        ],
      ),
    ),
  );
}
