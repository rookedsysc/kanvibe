import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import 'mobile_shell_theme.dart';
import '../../../settings/presentation/pc_settings_screen.dart';

enum BoardDestination {
  kanban('칸반', Icons.view_kanban_outlined),
  list('리스트', Icons.format_list_bulleted),
  sessions('에이전트 세션', Icons.monitor_heart_outlined);

  const BoardDestination(this.label, this.icon);
  final String label;
  final IconData icon;
}

class BoardDestinationController extends Notifier<BoardDestination> {
  @override
  BoardDestination build() => BoardDestination.kanban;
  void select(BoardDestination destination) => state = destination;
}

final boardDestinationProvider =
    NotifierProvider<BoardDestinationController, BoardDestination>(
      BoardDestinationController.new,
    );

class BoardNavigation extends ConsumerWidget {
  const BoardNavigation({super.key, this.settingsSelected = false});
  final bool settingsSelected;
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final current = ref.watch(boardDestinationProvider);
    Widget item(
      String id,
      String label,
      IconData icon,
      VoidCallback onTap, {
      bool selected = false,
    }) {
      final color = selected ? context.shellAccent : context.shellMuted;
      return Expanded(
        child: Semantics(
          selected: selected,
          button: true,
          child: InkWell(
            key: ValueKey('nav-$id'),
            onTap: onTap,
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(icon, size: 17, color: color),
                const SizedBox(height: 2),
                Text(
                  context.tr(label),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(fontSize: 10, color: color),
                ),
              ],
            ),
          ),
        ),
      );
    }

    return Material(
      color: context.shellSide,
      child: DecoratedBox(
        decoration: BoxDecoration(
          border: Border(top: BorderSide(color: context.shellEdge)),
        ),
        child: SafeArea(
          top: false,
          child: SizedBox(
            height: 53,
            child: Row(
              children: [
                for (final mode in BoardDestination.values)
                  item(
                    mode.name,
                    mode == BoardDestination.sessions ? '세션' : mode.label,
                    mode.icon,
                    () {
                      ref.read(boardDestinationProvider.notifier).select(mode);
                      Navigator.of(context).popUntil((route) => route.isFirst);
                    },
                    selected: !settingsSelected && mode == current,
                  ),
                item('settings', '설정', Icons.settings_outlined, () {
                  if (!settingsSelected) {
                    Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => const PcSettingsScreen(),
                      ),
                    );
                  }
                }, selected: settingsSelected),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
