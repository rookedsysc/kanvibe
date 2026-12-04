import '../../../common/widgets/management_colors.dart';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_sizes.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/providers.dart';
import '../application/project_registry_controller.dart';
import '../application/registered_projects_controller.dart';
import '../../../common/l10n/app_localizations.dart';
import 'registered_projects_screen.dart';
import '../data/project_scan_result.dart';

Future<void> showProjectRegistrationDialog(
  BuildContext context,
  DesktopConnection connection,
) => showDialog<void>(
  context: context,
  builder: (_) => Dialog(
    insetPadding: const EdgeInsets.symmetric(horizontal: 17, vertical: 16),
    clipBehavior: Clip.antiAlias,
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(9)),
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 470, maxHeight: 674),
      child: ProjectRegistryScreen(connection: connection, dialog: true),
    ),
  ),
);

class ProjectRegistryScreen extends ConsumerStatefulWidget {
  const ProjectRegistryScreen({
    required this.connection,
    this.dialog = false,
    super.key,
  });

  final DesktopConnection connection;
  final bool dialog;

  @override
  ConsumerState<ProjectRegistryScreen> createState() =>
      _ProjectRegistryScreenState();
}

class _ProjectRegistryScreenState extends ConsumerState<ProjectRegistryScreen> {
  late DesktopConnection _selected = widget.connection;
  bool _switching = false;
  bool _scanning = false;

  Future<void> _select(DesktopConnection next) async {
    if (_switching || _scanning || next.id == _selected.id) return;
    setState(() => _switching = true);
    FocusScope.of(context).unfocus();
    try {
      await ref.read(connectionControllerProvider.notifier).select(next.id);
      if (!mounted) return;
      final active = ref
          .read(connectionControllerProvider)
          .value
          ?.activeConnection;
      if (active?.id == next.id) setState(() => _selected = active!);
    } finally {
      if (mounted) setState(() => _switching = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final saved = ref.watch(connectionControllerProvider).value;
    final desktops = saved?.connections ?? <DesktopConnection>[];
    return _RegistryBrowser(
      key: ValueKey((_selected.id, _selected.token)),
      connection: _selected,
      dialog: widget.dialog,
      desktopPicker: desktops.length < 2
          ? null
          : DropdownButtonFormField<String>(
              key: ValueKey(_selected.id),
              initialValue: desktops.any((pc) => pc.id == _selected.id)
                  ? _selected.id
                  : null,
              isExpanded: true,
              decoration: InputDecoration(
                isDense: true,
                labelText: context.tr('데스크톱'),
              ),
              items: [
                for (final pc in desktops)
                  DropdownMenuItem(
                    value: pc.id,
                    child: Text(
                      pc.displayName,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
              ],
              onChanged: _switching || _scanning
                  ? null
                  : (id) {
                      final next = saved?.find(id ?? '');
                      if (next != null) _select(next);
                    },
            ),
      switching: _switching,
      onScanning: (scanning) => setState(() => _scanning = scanning),
    );
  }
}

class _RegistryBrowser extends ConsumerStatefulWidget {
  const _RegistryBrowser({
    required this.connection,
    required this.desktopPicker,
    required this.dialog,
    required this.switching,
    required this.onScanning,
    super.key,
  });
  final DesktopConnection connection;
  final Widget? desktopPicker;
  final bool dialog;
  final bool switching;
  final ValueChanged<bool> onScanning;

  @override
  ConsumerState<_RegistryBrowser> createState() => _RegistryBrowserState();
}

class _RegistryBrowserState extends ConsumerState<_RegistryBrowser> {
  final _nameController = TextEditingController();
  final _pathController = TextEditingController(text: '~');

  @override
  void initState() {
    super.initState();
    Future.microtask(() {
      if (mounted) {
        ref
            .read(projectRegistryProvider(widget.connection).notifier)
            .browse('~');
      }
    });
  }

  @override
  void dispose() {
    _nameController.dispose();
    _pathController.dispose();
    super.dispose();
  }

  Future<void> _openPath(String path) {
    FocusScope.of(context).unfocus();
    return ref
        .read(projectRegistryProvider(widget.connection).notifier)
        .browse(path);
  }

  @override
  Widget build(BuildContext context) {
    final provider = projectRegistryProvider(widget.connection);
    final state = ref.watch(provider);
    ref.listen(
      provider.select((state) => state.isScanning),
      (_, scanning) => widget.onScanning(scanning),
    );
    final controller = ref.read(provider.notifier);
    final hosts = ref.watch(projectHostsProvider(widget.connection));
    final registered = ref
        .watch(registeredProjectsProvider(widget.connection))
        .value
        ?.projects;
    final registeredPaths = {
      for (final project in registered ?? [])
        if (project.sshHost == state.sshHost && project.repoPath != null)
          state.comparisonPath(project.repoPath!),
    };
    final isRegistered = registeredPaths.contains(
      state.comparisonPath(state.path),
    );
    ref.listen(provider.select((value) => (value.path, value.isLoading)), (
      _,
      selection,
    ) {
      if (_pathController.text != selection.$1 ||
          _nameController.text.isEmpty) {
        _nameController.text =
            selection.$1.startsWith('/') || selection.$1.startsWith('~/')
            ? selection.$1.split('/').last
            : '';
      }
      _pathController.text = selection.$1;
    });

    final input = _pathController.text.trim();
    final query = input.startsWith('/') || input.startsWith('~')
        ? ''
        : input.toLowerCase();
    final matches = state.directories
        .where((name) => name.toLowerCase().contains(query))
        .toList();
    return PopScope(
      canPop: !state.isScanning,
      child: Scaffold(
        backgroundColor: widget.dialog
            ? context.managementCard
            : context.managementPage,
        appBar: AppBar(
          backgroundColor: context.managementPage,
          toolbarHeight: 54,
          automaticallyImplyLeading: !widget.dialog,
          title: Text(
            context.tr('프로젝트 등록'),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          bottom: const PreferredSize(
            preferredSize: Size.fromHeight(1),
            child: Divider(height: 1),
          ),
          actions: [
            if (widget.dialog)
              IconButton(
                tooltip: context.tr('닫기'),
                icon: const Icon(Icons.close),
                onPressed: state.isScanning
                    ? null
                    : () => Navigator.of(context).pop(),
              )
            else
              IconButton(
                tooltip: context.tr('등록된 프로젝트'),
                onPressed: state.isScanning
                    ? null
                    : () => Navigator.of(context).push(
                        MaterialPageRoute<void>(
                          builder: (_) => RegisteredProjectsScreen(
                            connection: widget.connection,
                          ),
                        ),
                      ),
                icon: const Icon(Icons.list_alt),
              ),
          ],
        ),
        bottomNavigationBar: SafeArea(
          child: Padding(
            padding: const EdgeInsets.all(AppSizes.p16),
            child: Row(
              children: [
                Expanded(
                  child: Semantics(
                    identifier: 'project-scan',
                    child: TextButton(
                      key: const ValueKey('project-scan'),
                      onPressed:
                          widget.switching ||
                              state.isBusy ||
                              !state.hasDirectory ||
                              _pathController.text != state.path
                          ? null
                          : controller.scan,
                      child: Text(context.tr('이 폴더에서 프로젝트 등록')),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Semantics(
                    identifier: 'project-register',
                    child: FilledButton.icon(
                      key: const ValueKey('project-register'),
                      onPressed:
                          widget.switching ||
                              state.isBusy ||
                              _nameController.text.trim().isEmpty ||
                              isRegistered ||
                              !state.hasDirectory ||
                              _pathController.text != state.path
                          ? null
                          : () => controller.register(_nameController.text),
                      icon: state.isScanning
                          ? const SizedBox(
                              width: 20,
                              height: 20,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.create_new_folder_outlined),
                      label: Text(
                        context.tr(state.isScanning ? '프로젝트 등록 중…' : '프로젝트 등록'),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        body: SafeArea(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (MediaQuery.viewInsetsOf(context).bottom > 0)
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 4,
                  ),
                  child: Text(
                    state.sshHost == null
                        ? widget.connection.displayName
                        : '${widget.connection.displayName} · ${state.sshHost}',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              Expanded(
                child: CustomScrollView(
                  slivers: [
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: const EdgeInsets.all(AppSizes.p16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            if (widget.desktopPicker case final picker?) ...[
                              picker,
                              const SizedBox(height: 4),
                            ],
                            if (widget.desktopPicker == null ||
                                state.sshHost != null)
                              Text(
                                context.tr('{host}의 폴더', {
                                  'host':
                                      state.sshHost ??
                                      widget.connection.displayName,
                                }),
                                style: Theme.of(context).textTheme.titleMedium,
                              ),
                            const SizedBox(height: AppSizes.p8),
                            if ((hosts.value ?? []).isNotEmpty)
                              Semantics(
                                identifier: 'project-ssh-host',
                                child: DropdownButtonFormField<String>(
                                  key: ValueKey(state.sshHost),
                                  initialValue: state.sshHost ?? '',
                                  isExpanded: true,
                                  decoration: InputDecoration(
                                    labelText: context.tr('저장소 위치'),
                                  ),
                                  items: [
                                    DropdownMenuItem(
                                      value: '',
                                      child: Text(context.tr('이 PC의 로컬 폴더')),
                                    ),
                                    for (final host
                                        in hosts.value ?? <String>[])
                                      DropdownMenuItem(
                                        value: host,
                                        child: Text(host),
                                      ),
                                  ],
                                  onChanged: state.isScanning
                                      ? null
                                      : (value) => controller.selectHost(
                                          value == '' ? null : value,
                                        ),
                                ),
                              ),
                            if (hosts.hasError)
                              TextButton(
                                onPressed: () => ref.invalidate(
                                  projectHostsProvider(widget.connection),
                                ),
                                child: Text(context.tr('SSH 호스트 목록 다시 불러오기')),
                              ),
                            const SizedBox(height: AppSizes.p16),
                            Semantics(
                              identifier: 'project-path',
                              child: TextField(
                                key: const ValueKey('project-path'),
                                controller: _pathController,
                                enabled: !state.isBusy,
                                autocorrect: false,
                                textInputAction: TextInputAction.go,
                                decoration: InputDecoration(
                                  isDense: true,
                                  labelText: context.tr('저장소·폴더 검색'),
                                  hintText: context.tr('폴더 이름 또는 경로'),
                                ),
                                onSubmitted: _openPath,
                                onChanged: (_) => setState(() {}),
                              ),
                            ),
                            const SizedBox(height: AppSizes.p8),
                            if (!widget.dialog ||
                                state.canGoUp ||
                                _pathController.text != state.path)
                              Row(
                                children: [
                                  TextButton.icon(
                                    onPressed: state.isBusy || !state.canGoUp
                                        ? null
                                        : controller.goUp,
                                    icon: const Icon(Icons.arrow_upward),
                                    label: Text(context.tr('상위 폴더')),
                                  ),
                                  const Spacer(),
                                  TextButton(
                                    onPressed: state.isBusy
                                        ? null
                                        : () => _openPath(_pathController.text),
                                    child: Text(context.tr('경로 열기')),
                                  ),
                                ],
                              ),
                            if (state.failure != null) ...[
                              Text(
                                state.failure!,
                                style: TextStyle(
                                  color: Theme.of(context).colorScheme.error,
                                ),
                              ),
                              TextButton(
                                onPressed: state.isBusy
                                    ? null
                                    : () => controller.browse(state.path),
                                child: Text(context.tr('다시 시도')),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ),
                    if (state.isLoading)
                      const SliverFillRemaining(
                        hasScrollBody: false,
                        child: Center(child: CircularProgressIndicator()),
                      )
                    else ...[
                      if (state.result case final result?)
                        SliverPadding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: AppSizes.p16,
                          ),
                          sliver: SliverToBoxAdapter(
                            child: _ScanResult(result: result),
                          ),
                        ),
                      if (state.hasDirectory && state.directories.isEmpty)
                        SliverToBoxAdapter(
                          child: Padding(
                            padding: EdgeInsets.all(AppSizes.p16),
                            child: Text(
                              context.tr(
                                isRegistered
                                    ? '이미 등록됨'
                                    : '하위 폴더가 없습니다. 이 폴더에서 등록할 수 있습니다.',
                              ),
                            ),
                          ),
                        ),
                      SliverPadding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: AppSizes.p16,
                        ),
                        sliver: SliverList.builder(
                          itemCount: matches.length,
                          itemBuilder: (context, index) {
                            final name = matches[index];
                            final path = state.comparisonPath(
                              '${state.path}/$name',
                            );
                            return Semantics(
                              identifier: 'project-folder-$name',
                              child: ListTile(
                                enabled: !state.isBusy,
                                dense: true,
                                minTileHeight: 42,
                                shape: Border(
                                  bottom: BorderSide(
                                    color: context.managementBorder,
                                  ),
                                ),
                                contentPadding: const EdgeInsets.symmetric(
                                  horizontal: 10,
                                ),
                                leading: const Icon(Icons.folder_outlined),
                                title: Text(name),
                                trailing: registeredPaths.contains(path)
                                    ? Text(
                                        context.tr('이미 등록됨'),
                                        style: Theme.of(context)
                                            .textTheme
                                            .labelSmall,
                                      )
                                    : const Icon(Icons.chevron_right, size: 18),
                                onTap: () => controller.openDirectory(name),
                              ),
                            );
                          },
                        ),
                      ),
                      if (matches.isEmpty &&
                          query.isNotEmpty &&
                          state.hasDirectory)
                        SliverToBoxAdapter(
                          child: Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 16),
                            child: Text(context.tr('일치하는 폴더가 없습니다.')),
                          ),
                        ),
                    ],
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Text(
                              context.tr('선택한 저장소'),
                              style: Theme.of(context).textTheme.bodySmall,
                            ),
                            const SizedBox(height: 4),
                            Text(
                              state.hasDirectory ? state.path : '—',
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                            ),
                            const SizedBox(height: 12),
                            TextField(
                              key: const ValueKey('project-name'),
                              controller: _nameController,
                              maxLength: 48,
                              enabled: !state.isBusy && state.hasDirectory,
                              decoration: InputDecoration(
                                isDense: true,
                                counterText: '',
                                labelText: context.tr('프로젝트 이름'),
                              ),
                              onChanged: (_) => setState(() {}),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ScanResult extends StatelessWidget {
  const _ScanResult({required this.result});

  final ProjectScanResult result;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: AppSizes.p12),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          context.tr('프로젝트 {count}개 등록', {'count': result.registered.length}),
          style: Theme.of(context).textTheme.titleMedium,
        ),
        for (final name in result.registered) Text(name),
        if (result.skipped.isNotEmpty)
          Text(
            context.tr('이미 등록된 프로젝트 {count}개', {
              'count': result.skipped.length,
            }),
          ),
        if (result.worktreeTasks.isNotEmpty)
          Text(
            context.tr('Worktree 태스크 {count}개 등록', {
              'count': result.worktreeTasks.length,
            }),
          ),
        if (result.registeredWorktrees.isNotEmpty)
          Text(
            context.tr('Worktree {count}개 등록', {
              'count': result.registeredWorktrees.length,
            }),
          ),
        if (result.isEmpty) Text(context.tr('이 폴더에서 Git 저장소를 찾지 못했습니다.')),
        for (final error in result.errors)
          Text(
            error,
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
      ],
    ),
  );
}
