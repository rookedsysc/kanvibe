import '../../settings/presentation/pc_settings_screen.dart';
import '../../ai_sessions/presentation/widgets/running_ai_badge.dart';
import '../../ai_sessions/presentation/live_ai_sessions_screen.dart';
import '../../ai_accounts/presentation/ai_accounts_screen.dart';
import '../../ai_accounts/presentation/ai_usage_screen.dart';
import '../../diff/presentation/widgets/task_diff_summary.dart';
import '../../pane_layouts/presentation/pane_layouts_screen.dart';

import 'dart:async';

import 'package:url_launcher/url_launcher.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/project_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/constants/app_theme.dart';
import '../../../common/providers.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../settings/presentation/device_preferences_screen.dart';
import '../application/board_sort_controller.dart';
import '../application/board_pagination_controller.dart';
import '../domain/board_view_options.dart';
import '../domain/task_priority.dart';
import 'task_quick_search_screen.dart';
import '../../../common/widgets/ordered_sort_editor.dart';
import 'widgets/board_sort_dialog.dart';
import 'widgets/board_status_filter.dart';
import 'widgets/board_navigation.dart';
import 'widgets/mobile_project_drawer.dart';
import 'widgets/mobile_shell_theme.dart';
import 'widgets/header_usage_indicators.dart';
import 'widgets/board_session_destination.dart';
import '../../ai_sessions/application/running_ai_panes.dart';
import 'widgets/done_pagination_control.dart';
import 'widgets/task_project_icon.dart';
import '../../task_create/presentation/create_task_screen.dart';
import '../../project_registry/presentation/project_registry_screen.dart';
import '../../task_detail/presentation/task_detail_screen.dart';
import '../../connection/presentation/desktop_connections_screen.dart';
import '../../notifications/presentation/notification_center_screen.dart';
import '../../notifications/application/notification_inbox_controller.dart';
import '../application/board_project_filter_controller.dart';
import '../application/task_deletion.dart';
import '../data/board_snapshot.dart';
import '../domain/board_task.dart';
import '../domain/task_status.dart';
import 'widgets/project_filter_button.dart';
import 'widgets/desktop_filter_button.dart';
import 'widgets/task_delete_dialogs.dart';

/// 첫 화면. 태스크를 상태별로 나눠 보여 준다.
///
/// 폰과 태블릿은 같은 데이터를 다르게 놓는다. 좁은 화면에서 칸반을 옆으로 밀어 보게 하면
/// 한 번에 한 칸밖에 못 보므로, 폰은 상태를 세로 구획으로 쌓고 태블릿만 칸반으로 편다.
/// 갈림길은 [isTabletLayout] 하나뿐이고 데이터는 한 번만 불러온다.
class BoardScreen extends ConsumerStatefulWidget {
  const BoardScreen({super.key});
  @override
  ConsumerState<BoardScreen> createState() => _BoardScreenState();
}

class _BoardScreenState extends ConsumerState<BoardScreen> {
  final _findController = TextEditingController();
  final _cardKeys = <String, GlobalKey>{};
  bool _isFinding = false;
  bool get _isWorkspace =>
      ref.read(boardDestinationProvider) == BoardDestination.list;
  String _findQuery = '';
  int _matchIndex = 0;
  String? _selectedTaskId;
  BoardTask? _selectedTask;
  String? _kanbanFocusId;

  @override
  void dispose() {
    _findController.dispose();
    super.dispose();
  }

  List<BoardTask> _matches(BoardSnapshot snapshot) => _findQuery.trim().isEmpty
      ? []
      : snapshot.allTasks
            .where(
              (task) =>
                  [
                        task.title,
                        task.projectName ?? '',
                        task.branchName ?? '',
                        task.description ?? '',
                        task.agentType ?? '',
                        task.sessionType ?? '',
                        task.sshHost ?? '',
                        task.status.label,
                      ]
                      .join(' ')
                      .toLowerCase()
                      .contains(_findQuery.trim().toLowerCase()),
            )
            .toList();

  void _findNext(BoardSnapshot snapshot, int delta) {
    final matches = _matches(snapshot);
    if (matches.isEmpty) return;
    setState(() => _matchIndex = (_matchIndex + delta) % matches.length);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final target =
          _cardKeys[matches[_matchIndex % matches.length].id]?.currentContext;
      if (mounted && target != null) {
        Scrollable.ensureVisible(
          target,
          duration: const Duration(milliseconds: 250),
          alignment: 0.25,
        );
      }
    });
  }

  void _openTask(BoardTask task) {
    if (_isWorkspace &&
        MediaQuery.sizeOf(context).width >= AppSizes.tabletBreakpoint) {
      setState(() {
        _selectedTaskId = task.id;
        _selectedTask = task;
      });
      return;
    }
    Navigator.of(context).push(
      MaterialPageRoute<void>(builder: (_) => TaskDetailScreen(task: task)),
    );
  }

  Future<void> _searchTasks() async {
    final task = await showDialog<BoardTask>(
      context: context,
      requestFocus: false,
      builder: (_) => LayoutBuilder(
        builder: (context, viewport) => ShellDialog(
          maxWidth: 620,
          // Keep header and search field legible while the results use 53% of the usable viewport.
          maxHeight: 178.5 + viewport.maxHeight * .53,
          child: const TaskQuickSearchScreen(),
        ),
      ),
    );
    if (mounted && task != null) _openTask(task);
  }

  Widget _card(BoardTask task, BoardSnapshot snapshot, [FocusNode? focusNode]) {
    final matches = _matches(snapshot);
    final found =
        matches.isNotEmpty &&
        matches[_matchIndex % matches.length].id == task.id;
    final complete =
        ref.read(boardPaginationProvider).value?.snapshot ?? snapshot;
    final priority = effectivePriority(
      task,
      complete.allTasks,
      complete.projects,
    );
    return KeyedSubtree(
      key: _cardKeys.putIfAbsent(task.id, GlobalKey.new),
      child: _TaskCard(
        focusNode: focusNode,
        onFocus: focusNode == null
            ? null
            : (focused) {
                if (focused && mounted && _kanbanFocusId != task.id) {
                  setState(() => _kanbanFocusId = task.id);
                }
              },
        task: task,
        onOpen: () => _openTask(task),
        isFindMatch: found,
        isSelected: _isWorkspace && _selectedTaskId == task.id,
        displayPriority: priority,
        isPriorityInherited: task.priority == null && priority != null,
        isBaseProject: isProjectRoot(task, snapshot.projects),
      ),
    );
  }

  Widget _workspace(BoardSnapshot snapshot, String connectionId) {
    final selected =
        snapshot.allTasks
            .where((task) => task.id == _selectedTaskId)
            .firstOrNull ??
        _selectedTask;
    return Row(
      children: [
        SizedBox(
          width: 300,
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(
              AppSizes.p12,
              AppSizes.p12,
              AppSizes.p12,
              AppSizes.minTouchTarget + AppSizes.p32,
            ),
            child: Column(
              children: [
                for (final task in snapshot.allTasks)
                  Padding(
                    padding: const EdgeInsets.only(bottom: AppSizes.p8),
                    child: _card(task, snapshot),
                  ),
                const DonePaginationControl(),
              ],
            ),
          ),
        ),
        VerticalDivider(width: 1, color: context.colors.borderDefault),
        Expanded(
          child: selected == null
              ? Center(child: Text(context.tr('태스크를 선택해 주세요.')))
              : TaskDetailScreen(
                  key: ValueKey('$connectionId/${selected.id}'),
                  task: selected,
                  embedded: true,
                  onTaskDeleted: () => setState(() {
                    _selectedTaskId = null;
                    _selectedTask = null;
                  }),
                ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final board = ref.watch(boardProvider);
    final destination = ref.watch(boardDestinationProvider);
    final showBoardControls = destination != BoardDestination.sessions;
    final paneCount = ref.watch(runningAiPanesProvider).value?.length;
    final filteredBoard = ref.watch(filteredBoardProvider);
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;

    ref.listen(
      connectionControllerProvider.select((value) => value.value?.activeId),
      (previous, next) {
        if (previous != next) {
          _selectedTaskId = null;
          _selectedTask = null;
          _findQuery = '';
          _findController.clear();
          _matchIndex = 0;
          _cardKeys.clear();
        }
      },
    );
    final focusedTask = destination == BoardDestination.kanban
        ? board.value?.allTasks
              .where((task) => task.id == _kanbanFocusId)
              .firstOrNull
        : null;
    Widget sortButton(bool showLabel) => Semantics(
      identifier: 'board-sort',
      child: Tooltip(
        message: context.tr('보드 정렬'),
        child: OutlinedButton(
          style: OutlinedButton.styleFrom(
            minimumSize: Size(showLabel ? 62 : 39, showLabel ? 36 : 34),
            padding: EdgeInsets.symmetric(horizontal: showLabel ? 7 : 0),
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(5),
            ),
          ),
          onPressed: connection == null
              ? null
              : () => showOrderedSortDialog(
                  context,
                  (_) => const BoardSortDialog(),
                ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.sort, size: 17),
              if (showLabel) Text(context.tr('정렬')),
            ],
          ),
        ),
      ),
    );
    final taskKind = ref.watch(boardTaskKindProvider);
    final boardControls = <Widget>[
      ListTile(
        leading: const Icon(Icons.find_in_page_outlined),
        title: Text(context.tr('현재 보드에서 찾기')),
        onTap: () {
          Navigator.of(context).pop();
          setState(() => _isFinding = !_isFinding);
        },
      ),
      ListTile(
        title: Text(context.tr('데스크톱 필터')),
        trailing: const DesktopFilterButton(),
      ),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: DropdownButtonHideUnderline(
          child: DropdownButton<BoardTaskKind>(
            isExpanded: true,
            value: taskKind,
            items: [
              for (final kind in BoardTaskKind.values)
                DropdownMenuItem(
                  value: kind,
                  child: Text(
                    context.tr(switch (kind) {
                      BoardTaskKind.all => '전체',
                      BoardTaskKind.project => '프로젝트 본체',
                      BoardTaskKind.task => '일반 태스크',
                    }),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
            ],
            onChanged: (kind) {
              if (kind != null) {
                ref.read(boardTaskKindProvider.notifier).select(kind);
              }
            },
          ),
        ),
      ),
    ];
    return Scaffold(
      appBar: AppBar(
        toolbarHeight: 44,
        backgroundColor: context.shellSide,
        shape: Border(bottom: BorderSide(color: context.shellEdge, width: 1)),
        actionsIconTheme: const IconThemeData(size: 18),
        titleSpacing: 0,
        leadingWidth: 40,
        title: Row(
          children: [
            if (destination != BoardDestination.kanban ||
                MediaQuery.sizeOf(context).width > 760) ...[
              Icon(destination.icon, size: 16),
              const SizedBox(width: 6),
            ],
            Flexible(
              child: Text(
                [
                  context.tr(destination.label),
                  if (focusedTask != null) ...[
                    ?focusedTask.projectName,
                    focusedTask.title,
                  ],
                ].join(' · '),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.titleSmall,
              ),
            ),
          ],
        ),
        actions: [
          IconButton(
            tooltip: context.tr('전체 태스크 검색'),
            onPressed: connection == null ? null : _searchTasks,
            icon: const Icon(Icons.search, size: 18),
          ),
          const NotificationCenterButton(),
          const HeaderUsageIndicators(),
          if (destination == BoardDestination.kanban)
            TextButton.icon(
              onPressed: () => ref
                  .read(boardDestinationProvider.notifier)
                  .select(BoardDestination.sessions),
              icon: const Icon(Icons.monitor_heart_outlined, size: 15),
              label: Text(paneCount?.toString() ?? '—'),
              style: TextButton.styleFrom(
                minimumSize: const Size(40, 40),
                padding: EdgeInsets.zero,
              ),
            ),
          if (destination == BoardDestination.kanban ||
              MediaQuery.sizeOf(context).width > 760)
            IconButton(
              padding: const EdgeInsets.all(4),
              tooltip: context.tr('새 태스크'),
              onPressed: board.value == null
                  ? null
                  : () => _createTask(context, board.requireValue),
              icon: Container(
                width: 36,
                height: 36,
                decoration: BoxDecoration(
                  color: const Color(0xff4569ca),
                  borderRadius: BorderRadius.circular(6),
                ),
                alignment: Alignment.center,
                child: const Icon(Icons.add, size: 18, color: Colors.white),
              ),
            ),
        ],
      ),
      drawer: MediaQuery.sizeOf(context).width <= 760
          ? MobileProjectDrawer(boardControls: boardControls)
          : Drawer(
              child: SafeArea(
                child: ListView(
                  children: [
                    for (final mode in BoardDestination.values)
                      ListTile(
                        title: Text(context.tr(mode.label)),
                        leading: Icon(mode.icon),
                        selected: destination == mode,
                        onTap: () {
                          Navigator.of(context).pop();
                          ref
                              .read(boardDestinationProvider.notifier)
                              .select(mode);
                        },
                      ),
                    const Divider(),
                    ListTile(
                      title: Text(context.tr('프로젝트 필터')),
                      trailing: const ProjectFilterButton(),
                    ),
                    ...boardControls,
                    ListTile(
                      title: Text(context.tr('데스크톱 연결')),
                      subtitle: connection == null
                          ? null
                          : Text(connection.displayName),
                      leading: const Icon(Icons.devices),
                      onTap: () {
                        Navigator.of(context).pop();
                        Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => const DesktopConnectionsScreen(),
                          ),
                        );
                      },
                    ),
                    Semantics(
                      identifier: 'board-more',
                      child: PopupMenuButton<String>(
                        key: const ValueKey('board-more'),
                        tooltip: context.tr('보드 메뉴'),
                        onSelected: (action) {
                          Navigator.of(context).pop();
                          if (action == 'refresh') {
                            ref.invalidate(boardProvider);
                          }
                          final page = switch (action) {
                            'pc-settings' => const PcSettingsScreen(),
                            'ai-accounts' => const AiAccountsScreen(),
                            'ai-usage' => const AiUsageScreen(),
                            'pane-layouts' => const PaneLayoutsScreen(),
                            _ => null,
                          };
                          if (page != null) {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(builder: (_) => page),
                            );
                          }
                          if (action == 'preferences') {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) => const DevicePreferencesScreen(),
                              ),
                            );
                          }
                          if (action == 'register' && connection != null) {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) => ProjectRegistryScreen(
                                  connection: connection,
                                ),
                              ),
                            );
                          }
                        },
                        itemBuilder: (_) => [
                          PopupMenuItem(
                            value: 'pc-settings',
                            child: Text(context.tr('PC 설정')),
                          ),
                          PopupMenuItem(
                            value: 'ai-accounts',
                            child: Text(context.tr('AI 계정')),
                          ),
                          PopupMenuItem(
                            value: 'ai-usage',
                            child: Text(context.tr('AI 사용량')),
                          ),
                          PopupMenuItem(
                            value: 'pane-layouts',
                            child: Text(context.tr('Pane 레이아웃')),
                          ),
                          PopupMenuItem(
                            value: 'register',
                            enabled: connection != null,
                            child: Text(context.tr('프로젝트 등록')),
                          ),
                          PopupMenuItem(
                            value: 'refresh',
                            child: Text(context.tr('새로고침')),
                          ),
                          PopupMenuItem(
                            value: 'preferences',
                            child: Text(context.tr('기기 설정')),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
      bottomNavigationBar: const BoardNavigation(),
      body: SafeArea(
        child: Column(
          children: [
            if (showBoardControls)
              if (_isWorkspace)
                Padding(
                  padding: const EdgeInsets.fromLTRB(14, 10, 14, 10),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      ConstrainedBox(
                        constraints: const BoxConstraints(minHeight: 18),
                        child: Text(
                          context.tr('작업 검색'),
                          style: Theme.of(context).textTheme.labelSmall,
                        ),
                      ),
                      const SizedBox(height: 6),
                      SizedBox(
                        height: 40,
                        child: TextField(
                          controller: _findController,
                          decoration: InputDecoration(
                            isDense: true,
                            hintText: context.tr('이름, 브랜치 또는 프로젝트'),
                          ),
                          onChanged: (value) => setState(() {
                            _findQuery = value;
                            _matchIndex = 0;
                          }),
                        ),
                      ),
                      const SizedBox(height: 6),
                      Row(
                        children: [
                          const BoardStatusFilter(compact: true),
                          const Spacer(),
                          sortButton(true),
                        ],
                      ),
                    ],
                  ),
                )
              else
                Container(
                  constraints: const BoxConstraints(minHeight: 37),
                  padding: const EdgeInsets.symmetric(horizontal: 6),
                  child: Row(
                    children: [
                      const Expanded(child: BoardStatusFilter()),
                      sortButton(false),
                    ],
                  ),
                ),
            // 이전 카드를 보여 주는 동안 갱신이 실패했으면 그 사실을 숨기지 않는다
            if (board.hasError && board.hasValue)
              _BoardStaleNotice(onRetry: () => ref.invalidate(boardProvider)),
            if (showBoardControls && _isFinding && !_isWorkspace)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: AppSizes.p12),
                child: Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _findController,
                        decoration: InputDecoration(
                          labelText: context.tr('현재 보드에서 찾기'),
                        ),
                        onChanged: (query) {
                          setState(() {
                            _findQuery = query;
                            _matchIndex = 0;
                          });
                          if (filteredBoard.value != null) {
                            _findNext(filteredBoard.requireValue, 0);
                          }
                        },
                      ),
                    ),
                    Text(
                      '${_matches(filteredBoard.value ?? const BoardSnapshot(tasksByStatus: {})).isEmpty ? 0 : _matchIndex + 1}/${_matches(filteredBoard.value ?? const BoardSnapshot(tasksByStatus: {})).length}',
                    ),
                    IconButton(
                      tooltip: context.tr('이전 결과'),
                      onPressed: filteredBoard.value == null
                          ? null
                          : () => _findNext(filteredBoard.requireValue, -1),
                      icon: const Icon(Icons.keyboard_arrow_up),
                    ),
                    IconButton(
                      tooltip: context.tr('다음 결과'),
                      onPressed: filteredBoard.value == null
                          ? null
                          : () => _findNext(filteredBoard.requireValue, 1),
                      icon: const Icon(Icons.keyboard_arrow_down),
                    ),
                  ],
                ),
              ),
            Expanded(
              child: filteredBoard.when(
                loading: () => const Center(child: CircularProgressIndicator()),
                error: (_, _) => _BoardLoadFailure(
                  onRetry: () => ref.invalidate(boardProvider),
                ),
                data: (data) {
                  final matches = _isWorkspace && _findQuery.trim().isNotEmpty
                      ? _matches(data).map((task) => task.id).toSet()
                      : null;
                  final snapshot = matches == null
                      ? data
                      : data.withTasks({
                          for (final entry in data.tasksByStatus.entries)
                            entry.key: entry.value
                                .where((task) => matches.contains(task.id))
                                .toList(),
                        });
                  return destination == BoardDestination.sessions
                      ? BoardSessionDestination(snapshot: snapshot)
                      : RefreshIndicator(
                          onRefresh: () => _refreshBoard(
                            ProviderScope.containerOf(context, listen: false),
                            ScaffoldMessenger.of(context),
                          ),
                          child: LayoutBuilder(
                            builder: (context, constraints) =>
                                _isWorkspace && isTabletLayout(constraints)
                                ? _workspace(snapshot, connection?.id ?? '')
                                : !_isWorkspace
                                ? _KanbanBoard(
                                    key: PageStorageKey((
                                      'kanban',
                                      connection?.id,
                                    )),
                                    snapshot: snapshot,
                                    cardBuilder: (task, node) =>
                                        _card(task, snapshot, node),
                                  )
                                : _StatusListView(
                                    snapshot: snapshot,
                                    cardBuilder: (task) =>
                                        _card(task, snapshot),
                                  ),
                          ),
                        );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// 최신 보드를 받지 못해 이전 카드를 보여 주고 있다는 안내. 삭제·생성 뒤 갱신처럼 사용자가 직접 새로고침하지 않은 실패도 여기서 드러난다
class _BoardStaleNotice extends StatelessWidget {
  const _BoardStaleNotice({required this.onRetry});

  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final errorColor = Theme.of(context).colorScheme.error;
    return Semantics(
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: AppSizes.p16),
        child: Row(
          children: [
            Expanded(
              child: Text(
                '최신 보드를 불러오지 못해 이전 내용을 보여 줍니다.',
                style: Theme.of(context).textTheme.bodySmall
                    ?.copyWith(color: errorColor),
              ),
            ),
            TextButton(onPressed: onRetry, child: const Text('다시 시도')),
          ],
        ),
      ),
    );
  }
}

/// 당겨서 새로고침은 보드를 실제로 다시 받을 때까지 표시를 유지한다.
///
/// 다시 받지 못하면 이전 카드를 그대로 두고, 무엇이 실패했는지와 다시 시도를 SnackBar로 알린다.
Future<void> _refreshBoard(
  ProviderContainer container,
  ScaffoldMessengerState messenger,
) async {
  container.invalidate(boardProvider);
  try {
    await container.read(boardProvider.future);
  } catch (_) {
    messenger.showSnackBar(
      SnackBar(
        content: const Text('보드를 새로 고치지 못했습니다. 이전 내용을 보여 줍니다.'),
        action: SnackBarAction(
          label: '다시 시도',
          onPressed: () => _refreshBoard(container, messenger),
        ),
      ),
    );
  }
}

/// 새 태스크를 만들고 곧바로 그 태스크로 들어간다.
///
/// 데스크탑도 생성 창을 닫은 뒤 만들어진 태스크의 화면을 연다. 만들자마자 터미널을 보려는 흐름이라
/// 보드로 돌려보내고 카드를 다시 찾게 하면 한 단계가 더 든다.
Future<void> _createTask(
  BuildContext context,
  BoardSnapshot board, [
  TaskStatus status = TaskStatus.todo,
]) async {
  final navigator = Navigator.of(context);
  final created = await showDialog<BoardTask>(
    context: context,
    useRootNavigator: false,
    requestFocus: false,
    builder: (_) => CreateTaskScreen(
      projects: board.creatableProjects,
      initialStatus: status,
      asDialog: true,
    ),
  );

  if (created == null) {
    return;
  }

  await navigator.push(
    MaterialPageRoute<void>(builder: (_) => TaskDetailScreen(task: created)),
  );
}

/// 태블릿 배치. 상태별 칸을 옆으로 늘어놓는다
class _KanbanBoard extends StatefulWidget {
  const _KanbanBoard({
    super.key,
    required this.snapshot,
    required this.cardBuilder,
  });
  final BoardSnapshot snapshot;
  final Widget Function(BoardTask, FocusNode) cardBuilder;
  @override
  State<_KanbanBoard> createState() => _KanbanBoardState();
}

class _KanbanBoardState extends State<_KanbanBoard> {
  final _collapsed = <TaskStatus>{};
  final _nodes = <String, FocusNode>{};

  List<List<BoardTask>> _columns(BoardSnapshot snapshot) => [
    for (final entry in snapshot.tasksByStatus.entries)
      if (!_collapsed.contains(entry.key)) entry.value,
  ];

  void _focus(String id) {
    final node = _nodes[id];
    if (node == null || node.context == null) return;
    node.requestFocus();
    Scrollable.ensureVisible(
      node.context!,
      alignment: 0.5,
      duration: const Duration(milliseconds: 120),
    );
  }

  @override
  void didUpdateWidget(_KanbanBoard oldWidget) {
    super.didUpdateWidget(oldWidget);
    final ids = {for (final task in widget.snapshot.allTasks) task.id};
    final removed = _nodes.keys.where((id) => !ids.contains(id)).toList();
    final last = removed.where((id) => _nodes[id]!.hasFocus).firstOrNull;
    if (last != null) {
      final previous = _columns(oldWidget.snapshot)
          .expand((tasks) => tasks)
          .toList();
      final at = previous.indexWhere((task) => task.id == last);
      final remaining = _columns(widget.snapshot)
          .expand((tasks) => tasks)
          .toList();
      if (remaining.isNotEmpty) {
        final next = remaining[at.clamp(0, remaining.length - 1)].id;
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) _focus(next);
        });
      }
    }
    for (final id in removed) {
      _nodes.remove(id)!.dispose();
    }
  }

  KeyEventResult _move(KeyEvent event, String id) {
    if (event is! KeyDownEvent && event is! KeyRepeatEvent) {
      return KeyEventResult.ignored;
    }
    final columns = _columns(widget.snapshot);
    final col = columns.indexWhere((c) => c.any((t) => t.id == id));
    if (col < 0) return KeyEventResult.ignored;
    final row = columns[col].indexWhere((t) => t.id == id);
    final key = event.logicalKey;
    int nextColumn = col, nextRow = row;
    if (key == LogicalKeyboardKey.arrowUp ||
        key == LogicalKeyboardKey.arrowDown) {
      nextRow += key == LogicalKeyboardKey.arrowUp ? -1 : 1;
    } else if (key == LogicalKeyboardKey.arrowLeft ||
        key == LogicalKeyboardKey.arrowRight) {
      final delta = key == LogicalKeyboardKey.arrowLeft ? -1 : 1;
      do {
        nextColumn += delta;
      } while (nextColumn >= 0 &&
          nextColumn < columns.length &&
          columns[nextColumn].isEmpty);
      if (nextColumn < 0 || nextColumn >= columns.length) {
        return KeyEventResult.handled;
      }
    } else {
      return KeyEventResult.ignored;
    }
    final tasks = columns[nextColumn];
    _focus(tasks[nextRow.clamp(0, tasks.length - 1)].id);
    return KeyEventResult.handled;
  }

  @override
  void dispose() {
    for (final node in _nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final snapshot = widget.snapshot;
    final cardBuilder = widget.cardBuilder;
    final width = MediaQuery.sizeOf(context).width;
    final columnWidth = ((width - 20) / (width < 600 ? 2 : 5))
        .clamp(178.0, 334.0)
        .toDouble();
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.fromLTRB(6, 7, 6, 0),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final status in snapshot.tasksByStatus.keys)
            Padding(
              padding: const EdgeInsets.only(right: 9),
              child: Container(
                width: columnWidth,
                padding: const EdgeInsets.symmetric(horizontal: 6),
                decoration: BoxDecoration(
                  color: context.shellPanel,
                  border: Border.all(color: context.colors.borderDefault),
                  borderRadius: const BorderRadius.vertical(
                    top: Radius.circular(7),
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    SizedBox(
                      height: 44,
                      child: Row(
                        children: [
                          Expanded(
                            child: InkWell(
                              onTap: () => setState(() {
                                if (!_collapsed.remove(status)) {
                                  _collapsed.add(status);
                                }
                              }),
                              child: _StatusHeading(
                                status: status,
                                count: snapshot.tasksIn(status).length,
                              ),
                            ),
                          ),
                          IconButton(
                            tooltip:
                                '${context.tr(status.labelKey)} · ${context.tr('새 태스크')}',
                            onPressed: () =>
                                _createTask(context, snapshot, status),
                            icon: const Icon(Icons.add, size: 16),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(height: 6),
                    if (!_collapsed.contains(status))
                      Expanded(
                        child: SingleChildScrollView(
                          key: PageStorageKey(status),
                          child: Column(
                            children: [
                              if (snapshot.tasksIn(status).isEmpty)
                                const _EmptyStatus(),
                              for (final task in snapshot.tasksIn(status))
                                Padding(
                                  padding: const EdgeInsets.only(bottom: 6),
                                  child: Focus(
                                    canRequestFocus: false,
                                    onKeyEvent: (_, event) =>
                                        _move(event, task.id),
                                    child: cardBuilder(
                                      task,
                                      _nodes.putIfAbsent(
                                        task.id,
                                        () => FocusNode(debugLabel: task.id),
                                      ),
                                    ),
                                  ),
                                ),
                              if (status == TaskStatus.done)
                                const DonePaginationControl(),
                            ],
                          ),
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

/// 폰 배치. 상태를 세로로 쌓고 머리글을 화면 위에 붙여 둔다
class _StatusListView extends StatelessWidget {
  const _StatusListView({required this.snapshot, required this.cardBuilder});
  final BoardSnapshot snapshot;
  final Widget Function(BoardTask) cardBuilder;
  @override
  Widget build(BuildContext context) => CustomScrollView(
    slivers: [
      if (snapshot.isEmpty)
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.all(AppSizes.p16),
            child: Text(context.tr('아직 태스크가 없습니다.')),
          ),
        ),
      for (final status in snapshot.tasksByStatus.keys) ...[
        SliverPersistentHeader(
          pinned: true,
          delegate: _StatusHeaderDelegate(
            status: status,
            count: snapshot.tasksIn(status).length,
          ),
        ),
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(
            AppSizes.p16,
            AppSizes.p8,
            AppSizes.p16,
            AppSizes.p16,
          ),
          sliver: SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (snapshot.tasksIn(status).isEmpty) const _EmptyStatus(),
                for (final task in snapshot.tasksIn(status))
                  Padding(
                    padding: const EdgeInsets.only(bottom: AppSizes.p8),
                    child: cardBuilder(task),
                  ),
                if (status == TaskStatus.done) const DonePaginationControl(),
              ],
            ),
          ),
        ),
      ],
    ],
  );
}

/// 폰에서 스크롤해도 지금 보고 있는 구획이 무엇인지 남게 한다
class _StatusHeaderDelegate extends SliverPersistentHeaderDelegate {
  const _StatusHeaderDelegate({required this.status, required this.count});

  final TaskStatus status;
  final int count;

  static const _height = 40.0;

  @override
  double get minExtent => _height;

  @override
  double get maxExtent => _height;

  @override
  Widget build(
    BuildContext context,
    double shrinkOffset,
    bool overlapsContent,
  ) {
    return Container(
      height: _height,
      color: context.colors.bgPage,
      padding: const EdgeInsets.symmetric(horizontal: AppSizes.p16),
      alignment: Alignment.centerLeft,
      child: _StatusHeading(status: status, count: count),
    );
  }

  @override
  bool shouldRebuild(_StatusHeaderDelegate oldDelegate) =>
      oldDelegate.status != status || oldDelegate.count != count;
}

/// 상태 이름과 개수. 색은 상태를 나타내는 유일한 수단이 아니라 이름 옆의 보조 표시다
class _StatusHeading extends StatelessWidget {
  const _StatusHeading({required this.status, required this.count});

  final TaskStatus status;
  final int count;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Container(
          width: AppSizes.p8,
          height: AppSizes.p8,
          decoration: BoxDecoration(
            color: status.color,
            shape: BoxShape.circle,
          ),
        ),
        const SizedBox(width: AppSizes.p8),
        Flexible(
          child: Text(
            context.tr(status.labelKey),
            key: ValueKey('board-heading-${status.wireValue}'),
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.labelMedium,
          ),
        ),
        const SizedBox(width: AppSizes.p8),
        Text('$count', style: Theme.of(context).textTheme.labelSmall),
      ],
    );
  }
}

class _TaskCard extends ConsumerWidget {
  final FocusNode? focusNode;
  final ValueChanged<bool>? onFocus;
  const _TaskCard({
    this.focusNode,
    this.onFocus,
    required this.task,
    required this.onOpen,
    this.isFindMatch = false,
    this.isSelected = false,
    this.displayPriority,
    this.isPriorityInherited = false,
    this.isBaseProject = false,
  });
  final VoidCallback onOpen;
  final bool isFindMatch;
  final bool isSelected;
  final TaskPriority? displayPriority;
  final bool isPriorityInherited;
  final bool isBaseProject;

  Future<void> _openPr(BuildContext context) async {
    final url = task.prUrl;
    if (url == null) return;
    var opened = false;
    try {
      opened = await launchUrl(
        Uri.parse(url),
        mode: LaunchMode.externalApplication,
      );
    } catch (_) {
      opened = false;
    }
    if (!opened && context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(context.tr('PR을 열 수 있는 앱이 없습니다.'))),
      );
    }
  }

  final BoardTask task;

  /// 길게 눌러 지운다. 커밋하지 않은 변경이 있으면 상세 화면의 삭제처럼 강제 삭제를 한 번 더 묻는다
  Future<void> _deleteTask(BuildContext context, WidgetRef ref) async {
    final deletion = ref.read(taskDeletionProvider.notifier);
    final messenger = ScaffoldMessenger.of(context);
    if (!await confirmTaskDeletion(context) || !context.mounted) {
      return;
    }

    var outcome = await deletion.delete(task.id, isForced: false);
    if (outcome is TaskDeletionNeedsForce) {
      if (context.mounted &&
          await confirmForcedTaskDeletion(context) &&
          context.mounted) {
        outcome = await deletion.delete(task.id, isForced: true);
      } else {
        return;
      }
    }

    if (outcome is TaskDeletionNeedsRegistrationRemoval) {
      if (!context.mounted ||
          !await confirmTaskRegistrationRemoval(context) ||
          !context.mounted) {
        return;
      }
      outcome = await deletion.delete(
        task.id,
        isForced: false,
        isRegistrationOnly: true,
      );
    }

    // 보드 갱신은 controller가 맡는다. 새로고침으로 카드가 사라져도 결과 안내는 앱 범위의 messenger로 끝낸다.
    if (outcome == null || !messenger.mounted) {
      return;
    }
    _announceDeletion(messenger, outcome);
  }

  void _announceDeletion(
    ScaffoldMessengerState messenger,
    TaskDeletionOutcome outcome,
  ) {
    final message = switch (outcome) {
      TaskDeletionSucceeded(:final failedPeerCount) when failedPeerCount > 0 =>
        '다른 데스크탑 $failedPeerCount곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.',
      TaskDeletionFailed(:final message) => message,
      TaskDeletionSucceeded() || TaskDeletionNeedsForce() => null,
      TaskDeletionNeedsRegistrationRemoval() => 'Git 저장소를 찾을 수 없습니다.',
    };
    if (message != null) {
      messenger.showSnackBar(SnackBar(content: Text(message)));
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final unreadCount = ref.watch(
      notificationInboxProvider.select(
        (value) => value.value?.unreadCountForTask(task.id) ?? 0,
      ),
    );
    final isDeleting = ref.watch(
      taskDeletionProvider.select(
        (progress) => progress[task.id] is TaskDeletionRunning,
      ),
    );
    final hasFooter = task.branchName != null || task.prUrl != null;
    return Semantics(
      identifier: 'kanban-card-${task.id}',
      child: Material(
        color: Theme.of(context).brightness == Brightness.dark
            ? const Color(0xff1b1c20)
            : context.colors.bgSurface,
        borderRadius: BorderRadius.circular(AppSizes.radiusLg),
        child: InkWell(
          focusNode: focusNode,
          onFocusChange: onFocus,
          borderRadius: BorderRadius.circular(AppSizes.radiusLg),
          // 지우는 중인 카드는 들어가거나 다시 지울 대상이 아니다
          onTap: isDeleting ? null : onOpen,
          onLongPress: isDeleting ? null : () => _deleteTask(context, ref),
          child: Container(
            constraints: const BoxConstraints(
              minHeight: AppSizes.minTouchTarget,
            ),
            padding: EdgeInsets.fromLTRB(
              11,
              11,
              11,
              task.prUrl == null ? 11 : 8,
            ),
            decoration: BoxDecoration(
              border: Border.all(
                width: isFindMatch || isSelected ? 2 : 1,
                color: isFindMatch || isSelected
                    ? AppColors.brandPrimary
                    : context.colors.borderDefault,
              ),
              borderRadius: BorderRadius.circular(AppSizes.radiusLg),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        task.title,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          fontSize: 13,
                          letterSpacing: 0,
                          fontWeight: FontWeight.w600,
                          height: 1.55,
                        ),
                      ),
                    ),
                    if (unreadCount > 0) ...[
                      const SizedBox(width: AppSizes.p12),
                      Semantics(
                        key: ValueKey('task-unread-${task.id}'),
                        identifier: 'task-unread-${task.id}',
                        label: '읽지 않은 알림 $unreadCount개',
                        excludeSemantics: true,
                        child: Badge.count(
                          count: unreadCount,
                          child: const Icon(
                            Icons.notifications_outlined,
                            size: 20,
                            color: AppColors.statusProgress,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
                if (task.description?.isNotEmpty ?? false)
                  Padding(
                    padding: const EdgeInsets.only(top: AppSizes.p8),
                    child: Text(
                      task.description!,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall
                          ?.copyWith(fontSize: 11, height: 1.55),
                    ),
                  ),
                const SizedBox(height: AppSizes.p8),
                Row(
                  children: [
                    Icon(
                      Icons.circle_outlined,
                      size: 12,
                      color: task.status.color,
                    ),
                    const SizedBox(width: 4),
                    Expanded(
                      child: Text(
                        context.tr(task.status.labelKey),
                        style: Theme.of(context).textTheme.labelSmall,
                      ),
                    ),
                    if (displayPriority case final priority?) ...[
                      Text(
                        '${switch (priority) {
                          TaskPriority.high => 'P1',
                          TaskPriority.medium => 'P2',
                          TaskPriority.low => 'P3',
                        }}${isPriorityInherited ? ' ↓' : ''}',
                        style: monoStyle(
                          fontSize: 10,
                          color: priority == TaskPriority.high
                              ? const Color(0xffd2a26d)
                              : context.colors.textSecondary,
                        ),
                      ),
                      Flexible(
                        child: Text(
                          ' · ${context.tr(priority.label)}',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: monoStyle(
                            fontSize: 10,
                            color: priority == TaskPriority.high
                                ? const Color(0xffd2a26d)
                                : context.colors.textSecondary,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
                const SizedBox(height: 7),
                if (task.projectName case final name?)
                  Row(
                    children: [
                      if (task.projectIconDataUrl != null)
                        TaskProjectIcon(dataUrl: task.projectIconDataUrl)
                      else
                        Icon(
                          Icons.folder_outlined,
                          size: 15,
                          color: projectColor(name, task.projectColor),
                        ),
                      const SizedBox(width: 6),
                      Expanded(
                        child: Text(
                          name,
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ),
                    ],
                  ),
                if (task.branchName case final branch?
                    when branch.trim().isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Row(
                      children: [
                        const Icon(Icons.account_tree_outlined, size: 13),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(
                            branch,
                            overflow: TextOverflow.ellipsis,
                            style: monoStyle(
                              fontSize: 11,
                              color: context.colors.textSecondary,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                const SizedBox(height: 4),
                Wrap(
                  spacing: AppSizes.p4,
                  runSpacing: AppSizes.p4,
                  children: [
                    if (isBaseProject)
                      const _TaskBadge(
                        label: 'Base',
                        color: AppColors.brandPrimary,
                      ),
                    if (task.agentType != null)
                      _TaskBadge(
                        label: task.agentType!,
                        color: context.colors.textSecondary,
                        plain: true,
                        provider: task.agentType,
                      ),
                    if (task.agentType != null && task.sessionType != null)
                      Text(
                        '·',
                        style: TextStyle(
                          fontSize: 11,
                          color: context.colors.textSecondary,
                        ),
                      ),
                    if (task.sessionType != null)
                      _TaskBadge(
                        label: task.sessionType!,
                        isMono: true,
                        plain: true,
                        color: context.colors.textSecondary,
                      ),
                    if (task.isRemote)
                      _TaskBadge(
                        label: task.sshHost!,
                        isMono: true,
                        color: const Color(0xFF9BE6B4),
                        background: const Color(0x2965D08A),
                      ),
                  ],
                ),
                RunningAiBadge(
                  worktreePath: task.worktreePath,
                  onPressed: () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => LiveAiSessionsScreen(
                        taskId: task.id,
                        onSelectWindow: (windowId) {
                          Navigator.of(context).pushReplacement(
                            MaterialPageRoute<void>(
                              builder: (_) => TaskDetailScreen(
                                task: task,
                                initialWindowId: windowId,
                              ),
                            ),
                          );
                        },
                      ),
                    ),
                  ),
                ),
                if (task.updatedAt case final updated?) ...[
                  const Divider(height: 12),
                  Text(
                    '${MaterialLocalizations.of(context).formatCompactDate(updated.toLocal())} '
                    '${MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(updated.toLocal()), alwaysUse24HourFormat: true)}',
                    style: Theme.of(context).textTheme.labelSmall,
                  ),
                ],
                if (hasFooter)
                  Row(
                    children: [
                      if (task.branchName != null)
                        Expanded(
                          child: TaskDiffSummary(
                            taskId: task.id,
                            compact: true,
                          ),
                        )
                      else
                        const Spacer(),
                      if (task.prUrl != null)
                        Semantics(
                          identifier: 'task-pr-${task.id}',
                          child: TextButton(
                            onPressed: () => _openPr(context),
                            style: TextButton.styleFrom(
                              minimumSize: const Size(
                                AppSizes.minTouchTarget,
                                AppSizes.p32,
                              ),
                              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                              padding: const EdgeInsets.symmetric(
                                horizontal: AppSizes.p8,
                              ),
                            ),
                            child: const Text('PR'),
                          ),
                        ),
                    ],
                  ),
                if (isDeleting) const _TaskDeletingIndicator(),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _TaskDeletingIndicator extends StatelessWidget {
  const _TaskDeletingIndicator();

  @override
  Widget build(BuildContext context) {
    return Semantics(
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsets.only(top: AppSizes.p8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const LinearProgressIndicator(color: AppColors.statusError),
            const SizedBox(height: AppSizes.p4),
            Text(
              '삭제하는 중…',
              style: Theme.of(context).textTheme.labelSmall
                  ?.copyWith(color: AppColors.statusError),
            ),
          ],
        ),
      ),
    );
  }
}

class _TaskBadge extends StatelessWidget {
  const _TaskBadge({
    required this.label,
    this.isMono = false,
    this.plain = false,
    this.provider,
    this.color,
    this.background,
  });

  final String label;
  final String? provider;
  final bool isMono;
  final bool plain;
  final Color? color;
  final Color? background;

  @override
  Widget build(BuildContext context) {
    final providerAsset = switch (provider?.toLowerCase()) {
      'claude' => 'claude-color',
      'codex' => 'codex-color',
      'gemini' => 'gemini-color',
      'opencode' => 'opencode',
      _ => null,
    };
    final foreground = Theme.of(context).brightness == Brightness.light
        ? context.colors.textPrimary
        : color ?? context.colors.textSecondary;
    return Container(
      padding: plain
          ? EdgeInsets.zero
          : const EdgeInsets.symmetric(horizontal: AppSizes.p8, vertical: 2),
      decoration: BoxDecoration(
        color: plain
            ? Colors.transparent
            : background ??
                  (color == null
                      ? context.colors.buttonNeutral
                      : AppColors.brandSubtle),
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (providerAsset != null) ...[
            SvgPicture.asset(
              'assets/providers/$providerAsset.svg',
              width: 13,
              height: 13,
            ),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: Text(
              label,
              overflow: TextOverflow.ellipsis,
              style: isMono
                  ? monoStyle(fontSize: 11, color: foreground)
                  : Theme.of(context).textTheme.labelSmall
                        ?.copyWith(color: foreground),
            ),
          ),
        ],
      ),
    );
  }
}

class _EmptyStatus extends StatelessWidget {
  const _EmptyStatus();

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: AppSizes.p16),
      child: Center(
        child: Text(
          context.tr('이 상태에는 태스크가 없습니다.'),
          style: Theme.of(context).textTheme.bodySmall,
        ),
      ),
    );
  }
}

class _BoardLoadFailure extends StatelessWidget {
  const _BoardLoadFailure({required this.onRetry});

  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(AppSizes.p24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              context.tr(
                '데스크탑에 연결하지 못했습니다.\n같은 네트워크에 있는지, KanVibe가 켜져 있는지 확인해 주세요.',
              ),
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodyMedium,
            ),
            const SizedBox(height: AppSizes.p16),
            FilledButton(onPressed: onRetry, child: Text(context.tr('다시 시도'))),
          ],
        ),
      ),
    );
  }
}
