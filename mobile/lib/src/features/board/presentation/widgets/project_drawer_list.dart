import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/network/desktop_connection.dart';
import '../../../../common/providers.dart';
import '../../../project_registry/presentation/project_registry_screen.dart';
import '../../../project_registry/presentation/registered_projects_screen.dart';
import '../../application/board_desktop_filter_controller.dart';
import '../../application/board_project_filter_controller.dart';
import 'task_project_icon.dart';
import 'project_filter_button.dart';

class ProjectDrawerList extends ConsumerStatefulWidget {
  const ProjectDrawerList({required this.connection, super.key});
  final DesktopConnection connection;

  @override
  ConsumerState<ProjectDrawerList> createState() => _ProjectDrawerListState();
}

class _ProjectDrawerListState extends ConsumerState<ProjectDrawerList> {
  String _query = '';

  void _open(Widget page) {
    final navigator = Navigator.of(context);
    navigator.pop();
    navigator.push(MaterialPageRoute<void>(builder: (_) => page));
  }

  @override
  Widget build(BuildContext context) {
    final connection = widget.connection;
    final desktops = ref.watch(boardDesktopFilterProvider(connection.id));
    final projects =
        ref.watch(boardProvider).value?.projectsOnDesktops(desktops) ??
        const [];
    final filter = boardProjectFilterProvider(connection.id);
    final selected = ref.watch(filter);
    final controller = ref.read(filter.notifier);
    final ids = projects.map((p) => p.id);
    Widget option(
      String label,
      Widget icon,
      bool checked,
      VoidCallback choose,
    ) => Padding(
      padding: const EdgeInsets.only(bottom: 2),
      child: OutlinedButton(
        style: OutlinedButton.styleFrom(
          alignment: Alignment.centerLeft,
          minimumSize: const Size.fromHeight(44),
          padding: const EdgeInsets.symmetric(horizontal: 8),
          backgroundColor: checked
              ? Theme.of(context).colorScheme.primary.withValues(alpha: .13)
              : null,
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(5)),
        ),
        onPressed: choose,
        child: Row(
          children: [
            icon,
            const SizedBox(width: 8),
            Expanded(
              child: Text(label, maxLines: 1, overflow: TextOverflow.ellipsis),
            ),
            Icon(
              checked
                  ? Icons.check_box_outlined
                  : Icons.check_box_outline_blank,
              size: 16,
            ),
          ],
        ),
      ),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(child: Text(context.tr('프로젝트'))),
              const ProjectFilterButton(),
            ],
          ),
          TextField(
            onChanged: (value) => setState(() => _query = value),
            decoration: InputDecoration(
              isDense: true,
              hintText: context.tr('프로젝트 검색'),
              prefixIcon: const Icon(Icons.search, size: 18),
            ),
          ),
          const SizedBox(height: 8),
          option(
            context.tr('전체 프로젝트'),
            const Icon(Icons.view_column_outlined, size: 16),
            controller.allProjectsSelected(ids),
            () => controller.toggleAllProjects(ids),
          ),
          for (final project in projects.where((p) => p.matchesSearch(_query)))
            option(
              project.name,
              TaskProjectIcon(dataUrl: project.iconDataUrl),
              selected == null || selected.contains(project.id),
              () => ref
                  .read(filter.notifier)
                  .toggleProject(project.id, allIds: ids),
            ),
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: 8),
            leading: const Icon(Icons.create_new_folder_outlined, size: 18),
            title: Text(context.tr('프로젝트 등록')),
            onTap: () => _open(ProjectRegistryScreen(connection: connection)),
          ),
          ListTile(
            key: const ValueKey('drawer-project-manager'),
            contentPadding: const EdgeInsets.symmetric(horizontal: 8),
            leading: const Icon(Icons.folder_outlined, size: 18),
            title: Text(context.tr('프로젝트 관리')),
            onTap: () =>
                _open(RegisteredProjectsScreen(connection: connection)),
          ),
        ],
      ),
    );
  }
}
