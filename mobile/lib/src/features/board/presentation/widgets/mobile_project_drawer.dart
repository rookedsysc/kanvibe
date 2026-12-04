import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/providers.dart';
import '../../../project_registry/presentation/project_registry_screen.dart';
import '../../../project_registry/presentation/registered_projects_screen.dart';
import '../../application/board_desktop_filter_controller.dart';
import '../../application/board_project_filter_controller.dart';
import 'mobile_shell_theme.dart';
import 'task_project_icon.dart';

class MobileProjectDrawer extends ConsumerStatefulWidget {
  const MobileProjectDrawer({super.key, this.boardControls = const []});

  final List<Widget> boardControls;
  @override
  ConsumerState<MobileProjectDrawer> createState() =>
      _MobileProjectDrawerState();
}

class _MobileProjectDrawerState extends ConsumerState<MobileProjectDrawer> {
  String query = '';
  Timer? _debounce;
  void _search(String value) {
    _debounce?.cancel();
    _debounce = Timer(
      const Duration(milliseconds: 300),
      () => setState(() => query = value),
    );
  }

  @override
  void dispose() {
    _debounce?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    final board = ref.watch(boardProvider);
    final id = connection?.id;
    final desktops = id == null
        ? const <String>{}
        : ref.watch(boardDesktopFilterProvider(id));
    final projects = board.value?.projectsOnDesktops(desktops) ?? const [];
    final selected = id == null
        ? null
        : ref.watch(boardProjectFilterProvider(id));
    final controller = id == null
        ? null
        : ref.read(boardProjectFilterProvider(id).notifier);
    final ids = projects.map((project) => project.id);
    final matches = projects.where((project) => project.matchesSearch(query));
    void open(Widget page) {
      final navigator = Navigator.of(context);
      navigator.pop();
      navigator.push(MaterialPageRoute<void>(builder: (_) => page));
    }

    Widget row(
      String key,
      String label,
      Widget icon,
      VoidCallback? tap, {
      bool? checked,
    }) => Semantics(
      key: ValueKey(key),
      identifier: key,
      checked: checked,
      child: InkWell(
        onTap: tap,
        child: Container(
          margin: const EdgeInsets.symmetric(vertical: 2),
          decoration: checked == true
              ? BoxDecoration(
                  color: Color.alphaBlend(
                    context.shellAccent.withValues(alpha: .16),
                    context.shellSide,
                  ),
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(
                    color: context.shellAccent.withValues(alpha: .45),
                  ),
                )
              : null,
          height: MediaQuery.textScalerOf(context).scale(13) > 18 ? 56 : 44,
          child: Row(
            children: [
              const SizedBox(width: 8),
              SizedBox(width: 18, child: icon),
              const SizedBox(width: 9),
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 13,
                    color: checked == true ? context.shellAccent : null,
                  ),
                ),
              ),
              if (checked != null)
                Container(
                  width: 16,
                  height: 16,
                  decoration: BoxDecoration(
                    color: checked
                        ? context.shellAccent.withValues(alpha: .18)
                        : null,
                    border: Border.all(
                      color: checked ? context.shellAccent : context.shellEdge,
                    ),
                    borderRadius: BorderRadius.circular(4),
                  ),
                  child: checked
                      ? Icon(Icons.check, size: 12, color: context.shellAccent)
                      : null,
                ),
              const SizedBox(width: 8),
            ],
          ),
        ),
      ),
    );

    return Drawer(
      width: math.min(290, MediaQuery.sizeOf(context).width * .86),
      shape: const RoundedRectangleBorder(),
      backgroundColor: context.shellSide,
      child: SafeArea(
        child: ListView(
          padding: const EdgeInsets.symmetric(horizontal: 12),
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: IconButton(
                key: const ValueKey('project-filter-close'),
                tooltip: context.tr('닫기'),
                onPressed: () => Navigator.of(context).pop(),
                icon: const Icon(Icons.close, size: 17),
              ),
            ),
            Row(
              children: [
                Expanded(
                  child: Text(
                    context.tr('프로젝트'),
                    style: TextStyle(fontSize: 12, color: context.shellMuted),
                  ),
                ),
                IconButton(
                  tooltip: context.tr('프로젝트 등록'),
                  onPressed: connection == null
                      ? null
                      : () {
                          final navigator = Navigator.of(context);
                          navigator.pop();
                          showProjectRegistrationDialog(
                            navigator.context,
                            connection,
                          );
                        },
                  icon: const Icon(Icons.add, size: 16),
                ),
              ],
            ),
            Semantics(
              identifier: 'project-filter-search',
              child: SizedBox(
                height: 42,
                child: TextField(
                  onChanged: _search,
                  style: const TextStyle(fontSize: 13),
                  decoration: InputDecoration(
                    hintText: context.tr('프로젝트 검색'),
                    isDense: true,
                    contentPadding: const EdgeInsets.symmetric(vertical: 10),
                    prefixIconConstraints: const BoxConstraints(minWidth: 34),
                    prefixIcon: const Icon(Icons.search, size: 16),
                  ),
                ),
              ),
            ),
            row(
              'project-filter-all',
              context.tr('전체 프로젝트'),
              const Icon(Icons.view_column_outlined, size: 16),
              controller == null
                  ? null
                  : () => controller.toggleAllProjects(ids),
              checked: controller?.allProjectsSelected(ids) ?? false,
            ),
            for (final project in matches)
              row(
                'project-filter-option-${project.id}',
                project.name,
                TaskProjectIcon(dataUrl: project.iconDataUrl),
                () => controller?.toggleProject(
                  project.id,
                  allIds: board.requireValue.creatableProjects.map((p) => p.id),
                ),
                checked: selected == null || selected.contains(project.id),
              ),
            if (board.isLoading && !board.hasValue)
              const LinearProgressIndicator()
            else if (board.hasError)
              TextButton(
                onPressed: () => ref.invalidate(boardProvider),
                child: Text(context.tr('다시 시도')),
              )
            else if (matches.isEmpty)
              Padding(
                padding: const EdgeInsets.all(8),
                child: Text(
                  context.tr(
                    query.isEmpty ? '등록된 프로젝트가 없습니다.' : '검색 결과가 없습니다.',
                  ),
                ),
              ),
            row(
              'project-manage',
              context.tr('프로젝트 관리'),
              const Icon(Icons.folder_outlined, size: 16),
              connection == null
                  ? null
                  : () =>
                        open(RegisteredProjectsScreen(connection: connection)),
            ),
            ...widget.boardControls,
          ],
        ),
      ),
    );
  }
}
