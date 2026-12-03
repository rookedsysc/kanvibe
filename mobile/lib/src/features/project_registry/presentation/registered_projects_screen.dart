import '../../../common/widgets/management_colors.dart';

import 'dart:convert';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/network/desktop_connection.dart';
import '../../board/domain/board_project.dart';
import '../../board/application/board_project_filter_controller.dart';
import '../../board/application/board_desktop_filter_controller.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../../board/presentation/widgets/header_usage_indicators.dart';
import '../../notifications/presentation/notification_center_screen.dart';
import 'project_registry_screen.dart';
import '../../board/presentation/widgets/task_project_icon.dart';
import '../application/registered_projects_controller.dart';

class RegisteredProjectsScreen extends ConsumerWidget {
  const RegisteredProjectsScreen({required this.connection, super.key});
  final DesktopConnection connection;
  Future<void> _remove(
    BuildContext context,
    WidgetRef ref,
    BoardProject project,
  ) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        insetPadding: const EdgeInsets.symmetric(horizontal: 17, vertical: 18),
        constraints: const BoxConstraints(maxWidth: 470),
        backgroundColor: context.colors.bgSurface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(9),
          side: BorderSide(color: context.managementBorder),
        ),
        titlePadding: const EdgeInsets.fromLTRB(18, 18, 18, 12),
        contentPadding: const EdgeInsets.fromLTRB(18, 12, 18, 18),
        actionsPadding: const EdgeInsets.fromLTRB(18, 0, 18, 16),
        titleTextStyle: Theme.of(context).textTheme.titleMedium,
        title: Text(context.tr('프로젝트 등록을 삭제할까요?')),
        content: Text(
          '${project.name}\n${context.tr('프로젝트와 연결된 태스크 등록을 삭제합니다. Git 저장소와 폴더는 보존됩니다.')}',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(context.tr('취소')),
          ),
          FilledButton(
            style: FilledButton.styleFrom(minimumSize: const Size(48, 44)),
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(context.tr('삭제')),
          ),
        ],
      ),
    );
    if (context.mounted && confirmed == true) {
      await ref
          .read(registeredProjectsProvider(connection).notifier)
          .remove(project.id);
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final provider = registeredProjectsProvider(connection);
    final projects = ref.watch(provider);
    return Scaffold(
      backgroundColor: context.managementPage,
      appBar: AppBar(
        backgroundColor: context.managementPage,
        toolbarHeight: 44,
        titleSpacing: 0,
        title: Text(
          context.tr('프로젝트 관리'),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: Theme.of(context).textTheme.bodySmall,
        ),
        actions: [
          const NotificationCenterButton(),
          const HeaderUsageIndicators(),
          IconButton(
            tooltip: context.tr('새로고침'),
            onPressed: () => ref.invalidate(provider),
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      bottomNavigationBar: const BoardNavigation(),
      body: SafeArea(
        child: projects.when(
          loading: () => const Center(child: CircularProgressIndicator()),
          error: (_, _) => Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(context.tr('프로젝트 목록을 불러오지 못했습니다.')),
                TextButton(
                  onPressed: () => ref.invalidate(provider),
                  child: Text(context.tr('프로젝트 목록 다시 불러오기')),
                ),
              ],
            ),
          ),
          data: (value) => ListView(
            padding: const EdgeInsets.fromLTRB(14, 22, 14, 24),
            children: [
              Padding(
                padding: const EdgeInsets.only(left: 2),
                child: Text(
                  context.tr('프로젝트 관리'),
                  style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                    fontSize: 24,
                    height: 1.35,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              const SizedBox(height: 37),
              Text(
                context.tr('등록된 프로젝트'),
                style: Theme.of(context).textTheme.titleSmall
                    ?.copyWith(fontSize: 14, height: 1.5),
              ),
              const SizedBox(height: 10),
              if (value.error != null)
                Text(
                  context.tr('프로젝트 등록을 삭제하지 못했습니다. 다시 시도해 주세요.'),
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              if (value.projects.isEmpty) Text(context.tr('등록된 프로젝트가 없습니다.')),
              if (value.projects.isNotEmpty)
                DecoratedBox(
                  decoration: BoxDecoration(
                    color: context.managementCard,
                    border: Border.all(color: context.managementBorder),
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Column(
                    children: [
                      for (final project in value.projects) ...[
                        if (project != value.projects.first)
                          const Divider(height: 1),
                        Padding(
                          padding: const EdgeInsets.fromLTRB(10, 14, 10, 12),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  if (project.iconDataUrl?.isNotEmpty ==
                                      true) ...[
                                    TaskProjectIcon(
                                      dataUrl: project.iconDataUrl,
                                    ),
                                    const SizedBox(width: 6),
                                  ],
                                  Expanded(
                                    child: Text(
                                      project.name,
                                      style: Theme.of(context)
                                          .textTheme
                                          .titleSmall
                                          ?.copyWith(fontSize: 13, height: 1.4),
                                    ),
                                  ),
                                ],
                              ),
                              const SizedBox(height: 4),
                              Text(
                                '${project.sshHost ?? connection.displayName} · ${project.repoPath ?? ''}',
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                                style: Theme.of(context).textTheme.bodySmall
                                    ?.copyWith(fontSize: 12, height: 1.65),
                              ),
                              const SizedBox(height: 10),
                              OutlinedButtonTheme(
                                data: OutlinedButtonThemeData(
                                  style: OutlinedButton.styleFrom(
                                    minimumSize: const Size(46, 42),
                                    foregroundColor: context.colors.textPrimary,
                                    side: BorderSide(
                                      color: context.managementBorder,
                                    ),
                                    tapTargetSize:
                                        MaterialTapTargetSize.shrinkWrap,
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: 10,
                                    ),
                                    textStyle: Theme.of(context)
                                        .textTheme
                                        .labelMedium,
                                    shape: RoundedRectangleBorder(
                                      borderRadius: BorderRadius.circular(6),
                                    ),
                                  ),
                                ),
                                child: Wrap(
                                  spacing: 6,
                                  runSpacing: 4,
                                  children: [
                                    OutlinedButton.icon(
                                      icon: const Icon(
                                        Icons.view_kanban_outlined,
                                        size: 14,
                                      ),
                                      label: Text(context.tr('칸반 열기')),
                                      onPressed: () {
                                        ref
                                            .read(
                                              boardDesktopFilterProvider(
                                                connection.id,
                                              ).notifier,
                                            )
                                            .showAllDesktops();
                                        ref
                                            .read(
                                              boardProjectFilterProvider(
                                                connection.id,
                                              ).notifier,
                                            )
                                            .showProject(project.id);
                                        ref
                                            .read(
                                              boardDestinationProvider.notifier,
                                            )
                                            .select(BoardDestination.kanban);
                                        Navigator.of(context)
                                            .popUntil((route) => route.isFirst);
                                      },
                                    ),
                                    Tooltip(
                                      message: context.tr('프로젝트 편집'),
                                      child: OutlinedButton(
                                        onPressed: value.deletingId != null
                                            ? null
                                            : () => showDialog<void>(
                                                context: context,
                                                builder: (_) => _ProjectEditor(
                                                  project: project,
                                                  save: (name, icon) => ref
                                                      .read(provider.notifier)
                                                      .edit(
                                                        project,
                                                        name,
                                                        icon,
                                                      ),
                                                ),
                                              ),
                                        child: Text(context.tr('편집')),
                                      ),
                                    ),
                                    Semantics(
                                      identifier:
                                          'project-delete-${project.id}',
                                      child: Tooltip(
                                        message: context.tr('프로젝트 등록 삭제'),
                                        child: OutlinedButton(
                                          onPressed: value.deletingId != null
                                              ? null
                                              : () => _remove(
                                                  context,
                                                  ref,
                                                  project,
                                                ),
                                          style: OutlinedButton.styleFrom(
                                            foregroundColor: Theme.of(context)
                                                .colorScheme
                                                .error,
                                          ),
                                          child: value.deletingId == project.id
                                              ? const SizedBox.square(
                                                  dimension: 16,
                                                  child:
                                                      CircularProgressIndicator(
                                                        strokeWidth: 2,
                                                      ),
                                                )
                                              : Text(context.tr('삭제')),
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              const SizedBox(height: 23),
              Align(
                alignment: Alignment.centerLeft,
                child: FilledButton.icon(
                  style: FilledButton.styleFrom(
                    backgroundColor: context.managementAccent,
                    minimumSize: const Size(0, 44),
                  ),
                  icon: const Icon(Icons.add, size: 16),
                  label: Text(context.tr('프로젝트 등록')),
                  onPressed: () => showDialog<void>(
                    context: context,
                    builder: (_) => Dialog(
                      insetPadding: const EdgeInsets.symmetric(
                        horizontal: 17,
                        vertical: 16,
                      ),
                      clipBehavior: Clip.antiAlias,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(9),
                      ),
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(
                          maxWidth: 470,
                          maxHeight: 674,
                        ),
                        child: ProjectRegistryScreen(
                          connection: connection,
                          dialog: true,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ProjectEditor extends StatefulWidget {
  const _ProjectEditor({required this.project, required this.save});
  final BoardProject project;
  final Future<bool> Function(String name, String? icon) save;
  @override
  State<_ProjectEditor> createState() => _ProjectEditorState();
}

class _ProjectEditorState extends State<_ProjectEditor> {
  late final _name = TextEditingController(text: widget.project.name);
  String? _icon;
  String? _error;
  bool _busy = false;

  Future<void> _pickIcon() async {
    try {
      final files = await FilePicker.pickFiles(
        type: FileType.custom,
        allowedExtensions: const ['png', 'jpg', 'jpeg', 'webp', 'gif'],
      );
      if (!mounted || files.isEmpty) return;
      final file = files.single;
      if ((file.lengthSync() ?? 0) > 750000) {
        setState(() => _error = '작은 이미지 파일을 선택해 주세요.');
        return;
      }
      final bytes = <int>[];
      await for (final chunk in file.readAsByteStream()) {
        if (bytes.length + chunk.length > 750000) {
          if (mounted) setState(() => _error = '작은 이미지 파일을 선택해 주세요.');
          return;
        }
        bytes.addAll(chunk);
      }
      if (!mounted) return;
      final ext = file.name.split('.').last.toLowerCase();
      final mime = ext == 'jpg' ? 'jpeg' : ext;
      setState(() {
        _icon = 'data:image/$mime;base64,${base64Encode(bytes)}';
        _error = null;
      });
    } catch (_) {
      if (mounted) setState(() => _error = '이미지를 열 수 없습니다.');
    }
  }

  Future<void> _submit() async {
    final name = _name.text.trim();
    if (_busy || name.isEmpty) return;
    setState(() => _busy = true);
    final saved = await widget.save(name, _icon);
    if (!mounted) return;
    if (saved) {
      Navigator.of(context).pop();
    } else {
      setState(() {
        _busy = false;
        _error = '저장하지 못했어요. 다시 시도해 주세요.';
      });
    }
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    scrollable: true,
    insetPadding: const EdgeInsets.symmetric(horizontal: 17, vertical: 20),
    constraints: const BoxConstraints.tightFor(width: 470),
    backgroundColor: context.managementCard,
    titleTextStyle: Theme.of(context).textTheme.titleMedium,
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(9),
      side: BorderSide(color: context.managementBorder),
    ),
    title: Text(context.tr('프로젝트 편집')),
    content: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(widget.project.repoPath ?? ''),
        const SizedBox(height: 12),
        TextField(
          controller: _name,
          enabled: !_busy,
          maxLength: 48,
          onChanged: (_) => setState(() {}),
          decoration: InputDecoration(labelText: context.tr('프로젝트 이름')),
        ),
        Wrap(
          children: [
            TextButton(
              onPressed: _busy ? null : _pickIcon,
              child: Text(
                context.tr(_icon?.isNotEmpty == true ? '아이콘 선택됨' : '아이콘 선택'),
              ),
            ),
            if ((_icon ?? widget.project.iconDataUrl ?? '').isNotEmpty)
              TextButton(
                onPressed: _busy ? null : () => setState(() => _icon = ''),
                child: Text(context.tr('아이콘 제거')),
              ),
          ],
        ),
        if (_error case final error?) Text(context.tr(error)),
      ],
    ),
    actions: [
      TextButton(
        onPressed: _busy ? null : () => Navigator.of(context).pop(),
        child: Text(context.tr('취소')),
      ),
      FilledButton(
        style: FilledButton.styleFrom(
          backgroundColor: context.managementAccent,
          minimumSize: const Size(50, 44),
        ),
        onPressed: _busy || _name.text.trim().isEmpty ? null : _submit,
        child: Text(context.tr('저장')),
      ),
    ],
  );
}
