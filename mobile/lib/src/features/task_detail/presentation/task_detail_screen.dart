import '../../settings/application/app_shortcuts.dart';
import '../../settings/presentation/pc_settings_screen.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../../board/presentation/widgets/header_usage_indicators.dart';
import '../../notifications/presentation/notification_center_screen.dart';
import '../../board/presentation/task_quick_search_screen.dart';

import 'dart:async';

import '../../ai_sessions/presentation/session_graph.dart';
import '../../ai_accounts/presentation/ai_usage_screen.dart';
import '../../diff/presentation/diff_screen.dart';
import 'widgets/pane_terminal_view.dart';
import 'widgets/terminal_management_sheet.dart';
import '../application/task_details_controller.dart';
import 'task_editor_screen.dart';
import 'related_tasks_screen.dart';
import '../../../common/l10n/app_localizations.dart';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../../common/constants/app_colors.dart';
import '../../board/presentation/widgets/mobile_shell_theme.dart';
import '../../../common/constants/app_sizes.dart';
import 'widgets/terminal_surface_bar.dart';
import 'widgets/terminal_tab_overview_sheet.dart';
import '../../../common/network/desktop_client.dart';
import '../../../common/network/desktop_command.dart';
import '../../../common/providers.dart';
import '../../board/application/task_deletion.dart';
import '../../board/domain/board_task.dart';
import '../../board/domain/task_status.dart';
import '../../chat_history/presentation/chat_history_screen.dart';
import '../../chat_tabs/application/chat_tabs_controller.dart';
import '../../chat_tabs/domain/chat_tab.dart';
import '../../chat_tabs/presentation/chat_tab_prompts.dart';
import '../../chat_tabs/presentation/chat_tab_view.dart';
import '../application/task_mutation.dart';
import '../../notifications/application/mobile_notification_controller.dart';
import '../../pane_chat/application/pane_agent_watcher.dart';
import '../../pane_chat/domain/pane_chat.dart';
import '../../notifications/application/notification_inbox_controller.dart';
import '../../pane_chat/presentation/pane_chat_view.dart';
import '../../task_create/domain/session_type.dart';
import '../../task_create/presentation/create_task_screen.dart';
import '../domain/mirror_pane.dart';
import 'surface_unavailable_message.dart';
import 'widgets/task_info_sheet.dart';
import 'widgets/task_dock_details.dart';
import 'widgets/task_session_type_sheet.dart';
import 'widgets/task_status_sheet.dart';
import 'widgets/terminal_chrome_header.dart';
import '../../../common/constants/app_theme.dart';

enum TaskDockTab {
  overview('개요', Icons.info_outline),
  terminal('터미널', Icons.terminal),
  history('대화 기록', Icons.history),
  pullRequest('풀 리퀘스트', Icons.call_merge),
  changes('변경 사항', Icons.difference_outlined),
  sessions('에이전트 세션', Icons.account_tree_outlined),
  hooks('훅 상태', Icons.sensors),
  usage('사용량', Icons.bar_chart);

  const TaskDockTab(this.label, this.icon);
  final String label;
  final IconData icon;
}

/// 프로젝트·브랜치와 태스크 동작을 상단에 모으고 선택한 pane을 표시한다.
class TaskDetailScreen extends ConsumerStatefulWidget {
  const TaskDetailScreen({
    required this.task,
    this.embedded = false,
    this.returnToList = false,
    this.onDockTabChanged,
    this.onTaskDeleted,
    this.initialWindowId,
    this.initialPaneId,
    this.shouldOpenTaskWhenPaneMissing = false,
    this.initialTab = TaskDockTab.terminal,
    super.key,
  });

  /// 보드에서 고른 태스크. 제목뿐 아니라 정보 시트가 그리는 칸까지 이 안에 들어 있다
  final BoardTask task;
  final String? initialWindowId;
  final String? initialPaneId;

  /// 알림에서 연 pane이 사라졌으면 안내 화면에서 멈추지 않고 알림만 띄운 뒤 태스크 터미널을 연다
  final bool shouldOpenTaskWhenPaneMissing;
  final TaskDockTab initialTab;
  final bool embedded;
  final bool returnToList;
  final ValueChanged<TaskDockTab>? onDockTabChanged;
  final VoidCallback? onTaskDeleted;

  @override
  ConsumerState<TaskDetailScreen> createState() => _TaskDetailScreenState();
}

class _TaskDetailScreenState extends ConsumerState<TaskDetailScreen>
    with WidgetsBindingObserver {
  String? _selectedPaneId;

  /// 고른 데스크탑 New chat 탭. 있으면 터미널 대신 그 대화를 보인다
  String? _selectedChatTabId;
  final _lastPaneByWindow = <(SessionType, String), String>{};
  final _commandDrafts =
      <(SessionType, String, String), TextEditingController>{};
  final _activeDockKey = GlobalKey();
  TaskDockTab? _visibleDockTab;
  late TaskDockTab _tab = widget.initialTab;
  late bool _visitedTerminal = widget.initialTab == TaskDockTab.terminal;
  final _chatModePaneIds = <String>{};
  final _chatPaneIds = <String>{};

  /// 이 화면에서 사용자가 이미 모드를 바꾼 pane. 저장된 모드를 읽는 동안 바꾼 선택을 조회 결과로 덮지 않는다
  final _userChosenPaneIds = <String>{};
  bool _didSelectInitialWindow = false;
  bool _initialPaneUnavailable = false;
  ({String tabId, TaskSurfaces surfaces, Future<TaskSurfaces?> future})?
  _pendingTabGeometry;

  /// 화면이 들고 있는 태스크. 상태를 옮기면 보드를 다시 받기 전에 여기부터 갈아 끼운다
  late BoardTask _task = widget.task;

  bool _isPreparingCreateTask = false;

  /// 닫고 있는 탭과 지금 단계의 문구. 확인 창으로 답을 기다리는 동안은 문구가 없다.
  /// 이 값이 있는 동안 다른 닫기와 추가는 받지 않는다
  ({String paneId, String? progressLabel})? _closingTab;
  bool _closingWindow = false;

  bool _isAppResumed =
      (WidgetsBinding.instance.lifecycleState ?? AppLifecycleState.resumed) ==
      AppLifecycleState.resumed;
  bool _wasViewingTask = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_restorePaneChatModes());
  }

  @override
  void dispose() {
    for (final draft in _commandDrafts.values) {
      draft.dispose();
    }
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _markTaskNotificationsReadWhenViewing();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _isAppResumed = state == AppLifecycleState.resumed;
    _markTaskNotificationsReadWhenViewing();
  }

  /// 데스크탑 상세 화면처럼 사용자가 이 태스크를 실제로 보게 된 순간에만 알림을 읽음 처리한다.
  /// 다른 화면이 위에 덮였거나 앱이 백그라운드인 동안 도착한 알림은 다시 볼 때까지 안읽음으로 남긴다.
  void _markTaskNotificationsReadWhenViewing({
    bool refreshVisibleNotifications = false,
  }) {
    final isViewingTask =
        _isAppResumed && (ModalRoute.isCurrentOf(context) ?? true);
    if (isViewingTask && (!_wasViewingTask || refreshVisibleNotifications)) {
      // 실패해도 다음에 화면을 다시 볼 때 같은 요청을 보내므로 화면 동작은 막지 않는다.
      unawaited(
        ref
            .read(notificationInboxProvider.notifier)
            .markTaskRead(_task.id)
            .catchError((Object _) {}),
      );
    }
    _wasViewingTask = isViewingTask;
  }

  /// 데스크탑 앱 설정에 저장된 pane별 채팅 모드로 화면을 연다
  Future<void> _restorePaneChatModes() async {
    final Map<String, bool> savedModes;
    try {
      savedModes = await ref
          .read(surfacesProvider(_task.id).notifier)
          .fetchPaneChatModes();
    } catch (_) {
      // 명령을 모르는 구버전 데스크탑이거나 조회에 실패하면 기록이 없는 것처럼 터미널로 열고, 전환은 이 화면 안에서만 동작한다.
      return;
    }
    if (!mounted) return;
    setState(() {
      for (final entry in savedModes.entries) {
        if (entry.value && !_userChosenPaneIds.contains(entry.key)) {
          _chatModePaneIds.add(entry.key);
          _chatPaneIds.add(entry.key);
        }
      }
    });
  }

  void _setPaneChatMode(String paneId, bool enabled) {
    _userChosenPaneIds.add(paneId);
    setState(() {
      if (enabled) {
        _chatModePaneIds.add(paneId);
        _chatPaneIds.add(paneId);
      } else {
        _chatModePaneIds.remove(paneId);
      }
    });
    // 저장하지 못해도 화면 전환은 이미 반영됐으므로 막지 않는다. 다음에 들어올 때만 복원되지 않는다.
    unawaited(
      ref
          .read(surfacesProvider(_task.id).notifier)
          .updatePaneChatMode(paneId, enabled)
          .catchError((Object _) {}),
    );
  }

  void _toggleSelectedPaneChat() {
    if (_tab != TaskDockTab.terminal ||
        _initialPaneUnavailable ||
        (!_didSelectInitialWindow &&
            (widget.initialWindowId != null || widget.initialPaneId != null))) {
      return;
    }
    if (!(ModalRoute.isCurrentOf(context) ?? true)) return;
    final panes = ref.read(surfacesProvider(_task.id)).value?.surfaces.allPanes;
    if (panes == null || panes.isEmpty) return;
    final pane =
        panes.where((pane) => pane.id == _selectedPaneId).firstOrNull ??
        panes.first;
    _setPaneChatMode(pane.id, !_chatModePaneIds.contains(pane.id));
  }

  Future<void> _openCreateTask() async {
    if (_isPreparingCreateTask) {
      return;
    }
    setState(() => _isPreparingCreateTask = true);
    try {
      final board = await AsyncValue.guard(
        () => ref.refresh(boardProvider.future),
      );
      if (!mounted) {
        return;
      }
      if (board.hasError) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(context.tr('프로젝트를 불러오지 못했습니다. 잠시 뒤 다시 시도해 주세요.')),
          ),
        );
        return;
      }
      final snapshot = board.requireValue;
      final project = snapshot.creatableProjects
          .where((project) => project.id == _task.projectId)
          .firstOrNull;
      if (project == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              context.tr('이 태스크의 원본 프로젝트를 찾을 수 없습니다. 데스크탑에서 프로젝트를 확인해 주세요.'),
            ),
          ),
        );
        return;
      }
      final navigator = Navigator.of(context);
      final created = await navigator.push<BoardTask>(
        MaterialPageRoute(
          builder: (_) => CreateTaskScreen(
            projects: snapshot.creatableProjects,
            defaultProjectId: project.id,
            defaultBaseBranch: _task.branchName?.isNotEmpty == true
                ? _task.branchName
                : _task.baseBranch,
          ),
        ),
      );
      if (!mounted || created == null) {
        return;
      }
      if (widget.embedded) {
        navigator.push<void>(
          MaterialPageRoute(builder: (_) => TaskDetailScreen(task: created)),
        );
      } else {
        navigator.pushReplacement<void, void>(
          MaterialPageRoute(builder: (_) => TaskDetailScreen(task: created)),
        );
      }
    } finally {
      if (mounted) {
        setState(() => _isPreparingCreateTask = false);
      }
    }
  }

  Future<void> _createTerminalTab() async {
    try {
      final paneId = await ref
          .read(surfacesProvider(_task.id).notifier)
          .createTab();
      // 채팅 탭을 보는 중에 만들어도 새 셸 탭을 고른다
      if (mounted && paneId != null) {
        setState(() {
          _selectedChatTabId = null;
          _selectedPaneId = paneId;
        });
      }
    } catch (_) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(context.tr('터미널 탭을 추가하지 못했습니다. 잠시 뒤 다시 시도해 주세요.')),
        ),
      );
    }
  }

  /// 채팅 탭을 아는 데스크탑이면 셸 탭과 새 채팅 가운데 고르게 하고, 아니면 바로 셸 탭을 만든다
  Future<void> _createTab({required bool canCreateChat}) async {
    final kind = canCreateChat
        ? await showNewTabKindSheet(context)
        : NewTabKind.shell;
    switch (kind) {
      case NewTabKind.shell:
        await _createTerminalTab();
      case NewTabKind.chat:
        await _createChatTab();
      case null:
        return;
    }
  }

  Future<void> _createChatTab() async {
    try {
      final tab = await ref.read(chatTabsProvider(_task.id).notifier).create();
      if (mounted) setState(() => _selectedChatTabId = tab.id);
    } catch (_) {
      _showNotice('새 채팅을 만들지 못했습니다. 잠시 뒤 다시 시도해 주세요.');
    }
  }

  /// 데스크탑처럼 고른 탭을 닫으면 옆 채팅 탭으로, 없으면 터미널로 돌아간다
  Future<void> _closeChatTab(List<ChatTab> tabs, ChatTab tab) async {
    if (!await confirmChatTabClose(context, tab) || !mounted) return;
    try {
      await ref.read(chatTabsProvider(_task.id).notifier).close(tab.id);
    } on DesktopRequestException catch (error) {
      _showNotice(error.message ?? '채팅 탭을 닫지 못했습니다. 잠시 뒤 다시 시도해 주세요.');
      return;
    } catch (_) {
      _showNotice('채팅 탭을 닫지 못했습니다. 잠시 뒤 다시 시도해 주세요.');
      return;
    }
    if (!mounted || _selectedChatTabId != tab.id) return;
    final remaining = tabs.where((entry) => entry.id != tab.id).toList();
    final closedIndex = tabs.indexWhere((entry) => entry.id == tab.id);
    final neighbor = remaining.isEmpty
        ? null
        : remaining[closedIndex.clamp(0, remaining.length - 1)];
    setState(() => _selectedChatTabId = neighbor?.id);
  }

  /// 닫아도 되는지 정한다. 실행 중인 프로세스가 있거나 조회가 실패하면 사용자에게 한 번 더 묻는다
  Future<bool> _confirmCloseTab(MirrorPane tab) async {
    final controller = ref.read(surfacesProvider(_task.id).notifier);
    final List<String> processNames;
    try {
      processNames = await controller.fetchCloseProcesses(tab.id);
    } on DesktopUpdateRequiredException {
      _showNotice(desktopUpdateRequiredMessage);
      return false;
    } on DesktopDisconnectedException {
      _showNotice(desktopDisconnectedMessage);
      return false;
    } catch (_) {
      return _askCloseConfirmation(
        '실행 중인 프로세스를 확인하지 못했습니다. 탭을 닫으면 그 안의 프로세스가 종료됩니다.',
      );
    }
    if (!mounted) return false;
    if (processNames.isEmpty) {
      return true;
    }
    return _askCloseConfirmation(
      context.tr('{names} 실행 중인 탭을 닫으면 종료됩니다', {
        'names': processNames.join(', '),
      }),
    );
  }

  Future<bool> _askCloseConfirmation(
    String message, {
    String title = '탭을 닫을까요?',
  }) async {
    if (!mounted) return false;
    // 프로세스 확인은 끝났고 이제 사용자의 답을 기다린다
    if (_closingTab case final closing?) {
      setState(
        () => _closingTab = (paneId: closing.paneId, progressLabel: null),
      );
    }
    final isConfirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        backgroundColor: context.colors.bgSurface,
        title: Text(context.tr(title)),
        content: Text(context.tr(message)),
        actions: [
          OutlinedButton(
            style: dialogCancelButtonStyle(context),
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(context.tr('취소')),
          ),
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            style: TextButton.styleFrom(foregroundColor: AppColors.statusError),
            child: Text(context.tr('닫기')),
          ),
        ],
      ),
    );
    return isConfirmed ?? false;
  }

  Future<void> _closeWindow(MirrorTab window) async {
    if (_closingWindow || _closingTab != null) return;
    final taskId = _task.id;
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    final controller = ref.read(surfacesProvider(taskId).notifier);
    setState(() => _closingWindow = true);
    try {
      final names = await controller.fetchWindowCloseProcesses(window.id);
      if (!mounted ||
          _task.id != taskId ||
          connection !=
              ref.read(connectionControllerProvider).value?.activeConnection) {
        return;
      }
      final message = names == null
          ? context.tr('실행 중인 프로세스를 확인하지 못했습니다. 이 창의 모든 pane을 닫습니다.')
          : names.isEmpty
          ? context.tr('이 터미널 창의 모든 pane을 닫습니다.')
          : context.tr('이 창을 닫으면 {names} 프로세스가 종료됩니다.', {
              'names': names.join(', '),
            });
      if (!await _askCloseConfirmation(message, title: '터미널 창을 닫을까요?') ||
          !mounted ||
          _task.id != taskId ||
          connection !=
              ref.read(connectionControllerProvider).value?.activeConnection) {
        return;
      }
      final surfaces = await controller.closeWindow(window.id);
      if (!mounted || surfaces == null || _task.id != taskId) return;
      final remaining = surfaces.tabs.where((tab) => tab.panes.isNotEmpty);
      if (remaining.isEmpty) return;
      setState(() {
        _lastPaneByWindow.remove((surfaces.sessionType, window.id));
        if (!surfaces.allPanes.any((pane) => pane.id == _selectedPaneId)) {
          _selectedPaneId = _paneForWindow(
            surfaces.sessionType,
            remaining.first,
          ).id;
        }
      });
    } on DesktopCommandFailure catch (error) {
      _showNotice(error.message);
    } on DesktopUpdateRequiredException {
      _showNotice(desktopUpdateRequiredMessage);
    } on DesktopDisconnectedException {
      _showNotice(desktopDisconnectedMessage);
    } catch (_) {
      _showNotice('탭을 닫지 못했습니다. 잠시 뒤 다시 시도해 주세요.');
    } finally {
      if (mounted) setState(() => _closingWindow = false);
    }
  }

  /// 누른 탭 하나만 닫는다. 확인하는 동안과 닫는 동안 대상 탭에 진행을 보이고 다른 닫기는 받지 않는다
  Future<void> _closeTab(List<MirrorPane> tabs, MirrorPane tab) async {
    if (_closingTab != null) {
      return;
    }
    setState(() => _closingTab = (paneId: tab.id, progressLabel: '닫기 확인 중…'));
    try {
      if (!await _confirmCloseTab(tab) || !mounted) {
        return;
      }
      setState(() => _closingTab = (paneId: tab.id, progressLabel: '닫는 중…'));
      await _sendCloseTab(tabs, tab);
    } finally {
      if (mounted) {
        setState(() => _closingTab = null);
      }
    }
  }

  /// 선택한 탭을 닫으면 앞 탭으로, 맨 앞이면 다음 탭으로 옮긴다
  Future<void> _sendCloseTab(List<MirrorPane> tabs, MirrorPane tab) async {
    final closedIndex = tabs.indexWhere((pane) => pane.id == tab.id);
    try {
      final surfaces = await ref
          .read(surfacesProvider(_task.id).notifier)
          .closeTab(tab.id);
      if (!mounted || surfaces == null) return;
      final isStillSelected = (_selectedPaneId ?? tabs.first.id) == tab.id;
      if (isStillSelected) {
        final neighbor = closedIndex > 0
            ? tabs[closedIndex - 1]
            : tabs[closedIndex + 1];
        setState(() => _selectedPaneId = neighbor.id);
      }
    } on DesktopCommandFailure catch (failure) {
      _showNotice(failure.message);
    } on DesktopUpdateRequiredException {
      _showNotice(desktopUpdateRequiredMessage);
    } on DesktopDisconnectedException {
      _showNotice(desktopDisconnectedMessage);
    } catch (_) {
      _showNotice('탭을 닫지 못했습니다. 잠시 뒤 다시 시도해 주세요.');
    }
  }

  void _showNotice(String message) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(context.tr(message))));
  }

  Future<void> _editTask() async {
    final updated = await Navigator.of(context).push<BoardTask>(
      MaterialPageRoute(builder: (_) => TaskEditorScreen(task: _task)),
    );
    if (mounted && updated != null) setState(() => _task = updated);
  }

  Future<void> _openRelatedTasks() async {
    final projectId = _task.projectId;
    if (projectId == null) return;
    final selected = await Navigator.of(context).push<BoardTask>(
      MaterialPageRoute(
        builder: (_) => RelatedTasksScreen(
          projectId: projectId,
          baseBranch: _task.baseBranch,
        ),
      ),
    );
    if (!mounted || selected == null) return;
    await Navigator.of(context).push(
      MaterialPageRoute<void>(builder: (_) => TaskDetailScreen(task: selected)),
    );
  }

  Future<void> _branchExistingTask() async {
    final result = await AsyncValue.guard(() => ref.read(boardProvider.future));
    if (!mounted) return;
    if (result.hasError) {
      _showNotice(context.tr('프로젝트를 불러오지 못했습니다. 잠시 뒤 다시 시도해 주세요.'));
      return;
    }
    final board = result.requireValue;
    final updated = await Navigator.of(context).push<BoardTask>(
      MaterialPageRoute(
        builder: (_) => CreateTaskScreen(
          projects: board.creatableProjects,
          defaultProjectId: _task.projectId,
          defaultBaseBranch: _task.baseBranch,
          existingTaskId: _task.id,
        ),
      ),
    );
    if (mounted && updated != null) {
      setState(() => _task = updated);
      ref.invalidate(surfacesProvider(_task.id));
    }
  }

  Future<void> _openInfoSheet() => showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: context.colors.bgSurface,
    builder: (_) => TaskInfoSheet(task: _task),
  );

  /// 옮긴 결과는 시트가 아니라 `taskMutationProvider`에서 받는다. 시트를 먼저 닫아도 반영된다
  Future<void> _openStatusSheet() => showModalBottomSheet<void>(
    context: context,
    backgroundColor: context.colors.bgSurface,
    builder: (_) => TaskStatusSheet(task: _task),
  );

  /// 삭제는 시트가 닫힌 뒤에도 controller에서 끝나므로, 시트의 결과가 아니라 삭제 상태를 보고 보드로 돌아간다
  void _leaveDeletedTask(int failedPeerCount) {
    // 앱 전체의 messenger에 띄워야 보드로 돌아간 뒤에도 경고가 보인다
    if (failedPeerCount > 0) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            context.tr(
              '다른 데스크탑 {count}곳에는 아직 남아 있습니다. 그 데스크탑이 켜지면 직접 삭제해 주세요.',
              {'count': failedPeerCount},
            ),
          ),
        ),
      );
    }
    // 시트가 아직 열려 있으면 함께 닫고, 지운 태스크의 화면에는 비출 pane이 없으니 보드로 돌아간다
    final detailRoute = ModalRoute.of(context);
    Navigator.of(context).popUntil((route) => route == detailRoute);
    if (widget.embedded) {
      widget.onTaskDeleted?.call();
    } else {
      Navigator.of(context).pop();
    }
  }

  Future<void> _openSessionTypeSheet(SessionType currentSessionType) =>
      showModalBottomSheet<SessionType>(
        context: context,
        backgroundColor: context.colors.bgSurface,
        builder: (_) => TaskSessionTypeSheet(
          taskId: _task.id,
          currentSessionType: currentSessionType,
        ),
      );

  /// PR은 앱 안에서 열지 않고 브라우저로 넘긴다. 로그인 세션이 이미 거기 있다.
  ///
  /// 열 앱이 없다는 것은 거짓으로 돌아오기도 하고 예외로 던져지기도 해서 둘 다 같은 안내로 받는다.
  /// 어느 쪽이든 사용자가 할 수 있는 일은 같고, 여기서 놓치면 버튼을 눌러도 아무 일이 없는 것처럼 보인다.
  Future<void> _openPullRequest() async {
    final messenger = ScaffoldMessenger.of(context);

    var opened = false;
    try {
      final url =
          _task.prUrl ??
          await ref
              .read(taskDetailsProvider(_task.id).notifier)
              .findPullRequest();
      if (!mounted) return;
      if (url == null) {
        messenger.showSnackBar(
          SnackBar(content: Text(context.tr('연결된 PR을 찾지 못했습니다.'))),
        );
        return;
      }
      opened = await launchUrl(
        Uri.parse(url),
        mode: LaunchMode.externalApplication,
      );
    } catch (_) {
      opened = false;
    }

    if (!opened && mounted) {
      messenger.showSnackBar(
        SnackBar(content: Text(context.tr('PR을 열 수 있는 앱이 없습니다.'))),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(taskDeletionProvider.select((progress) => progress[_task.id]), (
      _,
      next,
    ) {
      if (next is TaskDeletionDone) {
        _leaveDeletedTask(next.failedPeerCount);
      }
    });
    ref.listen(taskMutationProvider.select((progress) => progress[_task.id]), (
      _,
      next,
    ) {
      if (next is TaskStatusMoved && next.status != _task.status) {
        setState(() => _task = _task.withStatus(next.status));
      }
    });
    ref.listen(taskNotificationUpdatesProvider(_task.id), (_, next) {
      if (next.hasValue && next.value != null) {
        _markTaskNotificationsReadWhenViewing(
          refreshVisibleNotifications: true,
        );
      }
      final status = TaskStatus.fromWire(next.value?.status ?? '');
      if (status != null && status != _task.status) {
        setState(() => _task = _task.withStatus(status));
      }
    });
    final surfaces = ref.watch(surfacesProvider(_task.id));
    final headerActions =
        <({String id, String label, IconData icon, VoidCallback? onPressed})>[
          (
            id: 'settings',
            label: context.tr('설정'),
            icon: Icons.settings_outlined,
            onPressed: () => Navigator.of(context).push(
              MaterialPageRoute<void>(builder: (_) => const PcSettingsScreen()),
            ),
          ),
          (
            id: 'create-task-from-current',
            label: _isPreparingCreateTask ? '불러오는 중…' : '새 태스크',
            icon: Icons.add_task,
            onPressed: _isPreparingCreateTask ? null : _openCreateTask,
          ),
          (
            id: 'manage-terminal',
            label: context.tr('터미널 관리'),
            icon: Icons.tune,
            onPressed: surfaces.hasValue
                ? () => showModalBottomSheet<void>(
                    context: context,
                    isScrollControlled: true,
                    builder: (_) => TerminalManagementSheet(
                      taskId: _task.id,
                      selectedPaneId:
                          _selectedPaneId ??
                          surfaces
                              .requireValue
                              .surfaces
                              .allPanes
                              .firstOrNull
                              ?.id ??
                          '',
                      isRemote: _task.isRemote,
                    ),
                  )
                : null,
          ),
          (
            id: 'edit-task',
            label: context.tr('정보 수정'),
            icon: Icons.edit_outlined,
            onPressed: _editTask,
          ),
          if (_task.projectId != null)
            (
              id: 'related-tasks',
              label: context.tr('프로젝트 작업'),
              icon: Icons.account_tree_outlined,
              onPressed: _openRelatedTasks,
            ),
          if (_task.branchName == null)
            (
              id: 'branch-existing-task',
              label: context.tr('브랜치 작업으로 전환'),
              icon: Icons.fork_right,
              onPressed: _branchExistingTask,
            ),
          (
            id: 'task-info',
            label: context.tr('정보'),
            icon: Icons.info_outline,
            onPressed: _openInfoSheet,
          ),
          (
            id: 'task-status',
            label: context.tr('상태 옮기기'),
            icon: Icons.swap_horiz,
            onPressed: _openStatusSheet,
          ),
          (
            id: 'change-session-type',
            label: context.tr('세션 종류 바꾸기'),
            icon: Icons.terminal,
            onPressed: surfaces.hasValue
                ? () => _openSessionTypeSheet(
                    surfaces.requireValue.surfaces.sessionType,
                  )
                : null,
          ),
          if (_task.prUrl != null || _task.branchName != null)
            (
              id: 'task-pull-request',
              label: context.tr('PR 열기'),
              icon: Icons.call_merge,
              onPressed: _openPullRequest,
            ),
        ];

    final tabs = TaskDockTab.values
        .where(
          (tab) =>
              tab != TaskDockTab.pullRequest ||
              (_task.prUrl?.trim().isNotEmpty ?? false),
        )
        .toList();
    final active = tabs.contains(_tab) ? _tab : TaskDockTab.terminal;
    if (_visibleDockTab != active) {
      _visibleDockTab = active;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        final target = _activeDockKey.currentContext;
        if (target == null) return;
        Scrollable.ensureVisible(
          target,
          alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
        );
        Scrollable.ensureVisible(
          target,
          alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtStart,
        );
      });
    }
    final taskMenu = Semantics(
      identifier: 'task-more',
      child: PopupMenuButton<VoidCallback>(
        icon: widget.embedded ? null : const Icon(Icons.menu, size: 18),
        tooltip: context.tr('태스크 메뉴'),
        onSelected: (action) => action(),
        itemBuilder: (_) => _taskMenuItems(headerActions),
      ),
    );
    final pageColor = Theme.of(context).brightness == Brightness.dark
        ? AppColors.taskDockBackground
        : context.colors.bgPage;
    final content = Scaffold(
      backgroundColor: pageColor,
      bottomNavigationBar: widget.embedded ? null : const BoardNavigation(),
      appBar: AppBar(
        backgroundColor: pageColor,
        toolbarHeight: widget.embedded ? 44 : 42,
        automaticallyImplyLeading: !widget.embedded,
        leading: widget.embedded ? null : taskMenu,
        titleSpacing: AppSizes.p8,
        leadingWidth: AppSizes.minTouchTarget,
        title: widget.embedded ? TerminalChromeHeader(task: _task) : null,
        actions: [
          if (!widget.embedded) ...[
            IconButton(
              tooltip: context.tr('전체 태스크 검색'),
              icon: const Icon(Icons.search, size: 18),
              onPressed: () async {
                final found = await showTaskQuickSearch(context);
                if (context.mounted && found != null && found.id != _task.id) {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => TaskDetailScreen(task: found),
                    ),
                  );
                }
              },
            ),
            const NotificationCenterButton(),
            const HeaderUsageIndicators(),
          ],
          if (widget.embedded) taskMenu,
        ],
      ),
      body: SafeArea(
        child: Column(
          children: [
            if (!widget.embedded)
              SizedBox(
                height: 30,
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  child: TerminalChromeHeader(
                    task: _task,
                    boardLabel: widget.returnToList
                        ? context.tr('목록으로')
                        : ref.watch(boardDestinationProvider).label,
                    returnToList: widget.returnToList,
                  ),
                ),
              ),
            Container(
              height: 39,
              decoration: BoxDecoration(
                color: context.shellBackground,
                border: Border(bottom: BorderSide(color: context.shellDivider)),
              ),
              child: SingleChildScrollView(
                padding: const EdgeInsets.symmetric(horizontal: 2),
                scrollDirection: Axis.horizontal,
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final tab in tabs) ...[
                      if (tab != tabs.first) const SizedBox(width: 1),
                      Semantics(
                        key: tab == active ? _activeDockKey : null,
                        selected: tab == active,
                        child: InkWell(
                          key: ValueKey('task-dock-${tab.name}'),
                          onTap: () {
                            setState(() {
                              _tab = tab;
                              if (tab == TaskDockTab.terminal) {
                                _visitedTerminal = true;
                              }
                            });
                            widget.onDockTabChanged?.call(tab);
                          },
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              border: Border(
                                bottom: BorderSide(
                                  width: 2,
                                  color: tab == active
                                      ? context.shellAccent
                                      : Colors.transparent,
                                ),
                              ),
                            ),
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 8,
                              ),
                              child: Row(
                                children: [
                                  Icon(
                                    tab.icon,
                                    size: 14,
                                    color: tab == active
                                        ? context.shellHoverText
                                        : context.shellMuted,
                                  ),
                                  const SizedBox(width: 6),
                                  Text(
                                    context.tr(tab.label),
                                    style: TextStyle(
                                      fontSize: 12,
                                      color: tab == active
                                          ? context.shellHoverText
                                          : context.shellMuted,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
            Expanded(
              child: Stack(
                key: const ValueKey('task-dock-content'),
                fit: StackFit.expand,
                children: [
                  if (_visitedTerminal || active == TaskDockTab.terminal)
                    Offstage(
                      offstage: active != TaskDockTab.terminal,
                      child: ExcludeFocus(
                        excluding: active != TaskDockTab.terminal,
                        child: TickerMode(
                          enabled: active == TaskDockTab.terminal,
                          child: surfaces.when(
                            loading: () =>
                                Center(child: CircularProgressIndicator()),
                            error: (error, _) => _SurfacesUnavailable(
                              reason: error is SurfaceUnavailableException
                                  ? error.reason
                                  : SurfaceUnavailableReason.unknown,
                              message: switch (error) {
                                DesktopUpdateRequiredException() =>
                                  desktopUpdateRequiredMessage,
                                DesktopDisconnectedException() =>
                                  desktopDisconnectedMessage,
                                DesktopCommandFailure() => error.message,
                                _ => null,
                              },
                              onRetry: () => ref
                                  .read(surfacesProvider(_task.id).notifier)
                                  .startSession(),
                            ),
                            data: (value) => _buildSurfaces(
                              value.surfaces,
                              isCreating: value.isCreating,
                              isMutating: value.isMutating,
                            ),
                          ),
                        ),
                      ),
                    ),
                  if (active != TaskDockTab.terminal)
                    switch (active) {
                      TaskDockTab.overview => TaskInfoSheet(
                        task: _task,
                        isDockPanel: true,
                        onEdit: _editTask,
                      ),
                      TaskDockTab.history => ChatHistoryScreen(
                        embedded: true,
                        taskId: _task.id,
                      ),
                      TaskDockTab.pullRequest => TaskPullRequestPanel(
                        task: _task,
                        openPullRequest: _openPullRequest,
                        showChanges: () =>
                            setState(() => _tab = TaskDockTab.changes),
                      ),
                      TaskDockTab.changes => DiffScreen(
                        taskId: _task.id,
                        inTaskDock: true,
                      ),
                      TaskDockTab.sessions => AgentSessionGraph(
                        tasks: [_task],
                        onOpenPane: (_, window, paneId) {
                          final pane = surfaces.value?.surfaces.allPanes
                              .where((p) => p.tabId == window && p.id == paneId)
                              .firstOrNull;
                          if (pane == null) {
                            _showNotice(context.tr('해당 터미널 탭을 찾지 못했습니다.'));
                            return;
                          }
                          setState(() {
                            _selectedPaneId = pane.id;
                            _didSelectInitialWindow = true;
                            _initialPaneUnavailable = false;
                            _tab = TaskDockTab.terminal;
                          });
                        },
                      ),
                      TaskDockTab.hooks => TaskHookStatuses(taskId: _task.id),
                      TaskDockTab.usage => const AiUsageScreen(embedded: true),
                      TaskDockTab.terminal => const SizedBox.shrink(),
                    },
                ],
              ),
            ),
            if (!widget.embedded) const Divider(height: 1, thickness: 1),
          ],
        ),
      ),
    );
    return CallbackShortcuts(
      bindings: {
        readAppActivator(
          ref.watch(appShortcutsProvider).value,
          AppShortcut.paneChat,
          Theme.of(context).platform,
        ): _toggleSelectedPaneChat,
      },
      child: Focus(autofocus: true, child: content),
    );
  }

  List<PopupMenuEntry<VoidCallback>> _taskMenuItems(
    List<({String id, String label, IconData icon, VoidCallback? onPressed})>
    headerActions,
  ) => [
    for (final action in headerActions)
      PopupMenuItem<VoidCallback>(
        value: action.onPressed,
        enabled: action.onPressed != null,
        child: Semantics(
          identifier: action.id,
          child: Tooltip(
            message: action.label,
            child: Row(
              children: [
                Icon(
                  action.icon,
                  color: action.id == 'task-pull-request'
                      ? AppColors.brandPrimary
                      : null,
                ),
                SizedBox(width: AppSizes.p12),
                Flexible(child: Text(action.label)),
              ],
            ),
          ),
        ),
      ),
  ];

  MirrorPane _paneForWindow(SessionType sessionType, MirrorTab window) {
    final lastPaneId = _lastPaneByWindow[(sessionType, window.id)];
    return window.panes.where((pane) => pane.id == lastPaneId).firstOrNull ??
        window.panes.first;
  }

  Widget _buildSurfaces(
    TaskSurfaces surfaces, {
    required bool isCreating,
    required bool isMutating,
  }) {
    final tabs = surfaces.allPanes;

    if (tabs.isEmpty) {
      return _SurfacesUnavailable(
        reason: SurfaceUnavailableReason.sessionNotRunning,
        onRetry: () =>
            ref.read(surfacesProvider(_task.id).notifier).startSession(),
      );
    }

    if (!_didSelectInitialWindow &&
        (widget.initialWindowId != null || widget.initialPaneId != null)) {
      final target = tabs
          .where(
            (pane) =>
                (widget.initialWindowId == null ||
                    pane.tabId == widget.initialWindowId) &&
                (widget.initialPaneId == null ||
                    pane.id == widget.initialPaneId),
          )
          .firstOrNull;
      _selectedPaneId = target?.id;
      _initialPaneUnavailable =
          target == null && !widget.shouldOpenTaskWhenPaneMissing;
      _didSelectInitialWindow = true;
      if (target == null && widget.shouldOpenTaskWhenPaneMissing) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => _showNotice('알림을 보낸 pane을 찾지 못해 작업 터미널을 열었습니다.'),
        );
      }
    }
    if (_initialPaneUnavailable) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(context.tr('해당 터미널 탭을 찾지 못했습니다.')),
            TextButton(
              onPressed: () => setState(() => _initialPaneUnavailable = false),
              child: Text(context.tr('터미널 열기')),
            ),
          ],
        ),
      );
    }
    final matchingIndex = tabs.indexWhere((pane) => pane.id == _selectedPaneId);
    final selected = tabs[matchingIndex < 0 ? 0 : matchingIndex];
    _lastPaneByWindow[(surfaces.sessionType, selected.tabId)] = selected.id;
    final chatTabList =
        ref.watch(chatTabsProvider(_task.id)).value ??
        const ChatTabList.unsupported();
    // 다른 기기에서 닫힌 채팅 탭을 고르고 있었으면 터미널을 보인다
    final selectedChatTab = chatTabList.tabs
        .where((tab) => tab.id == _selectedChatTabId)
        .firstOrNull;
    if (_selectedChatTabId != null && selectedChatTab == null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) setState(() => _selectedChatTabId = null);
      });
    }

    // 다른 탭 변경이 진행 중이면 탭 줄과 탭 개요 시트 모두 추가·창 닫기를 막는다
    final canChangeTabs = !isMutating && !_closingWindow && _closingTab == null;
    return Column(
      children: [
        TerminalSurfaceBar(
          branchLabel: _task.branchName ?? _task.projectName,
          surfaces: surfaces,
          selected: selected,
          onWindowSelected: (window) => setState(() {
            _selectedChatTabId = null;
            _selectedPaneId = _paneForWindow(surfaces.sessionType, window).id;
          }),
          onSelected: (pane) => setState(() => _selectedPaneId = pane.id),
          onOverviewOpened: () => showTerminalTabOverview(
            context,
            surfaces: surfaces,
            selectedPaneId: selected.id,
            onPaneSelected: (pane) => setState(() {
              _selectedChatTabId = null;
              _selectedPaneId = pane.id;
            }),
            onCreate: canChangeTabs
                ? () => _createTab(canCreateChat: chatTabList.isSupported)
                : null,
            onWindowClose: canChangeTabs ? _closeWindow : null,
          ),
          chatTabs: chatTabList.tabs,
          selectedChatTabId: selectedChatTab?.id,
          onChatTabSelected: (tab) =>
              setState(() => _selectedChatTabId = tab.id),
          onChatTabClose: (tab) => _closeChatTab(chatTabList.tabs, tab),
          chatToggle: _PaneChatToggle(
            target: (taskId: _task.id, paneId: selected.id),
            isChatMode: _chatModePaneIds.contains(selected.id),
            onPressed: _toggleSelectedPaneChat,
          ),
          isCreating: isCreating,
          closingTab: _closingTab,
          isClosingWindow: _closingWindow,
          onWindowClose: canChangeTabs ? _closeWindow : null,
          onCreate: canChangeTabs
              ? () => _createTab(canCreateChat: chatTabList.isSupported)
              : null,
          // 탭이 하나뿐이면 세션이 끝나 버리므로 닫을 수 없다
          onClose:
              isMutating ||
                  _closingWindow ||
                  _closingTab != null ||
                  tabs.length == 1
              ? null
              : (tab) => _closeTab(tabs, tab),
        ),
        if (selectedChatTab == null)
          _CurrentPaneLabel(surfaces: surfaces, selected: selected),
        Expanded(
          // 채팅 탭을 보는 동안에도 터미널은 숨긴 채 남겨 돌아올 때 스트림을 다시 열지 않는다
          child: Stack(
            fit: StackFit.expand,
            children: [
              Offstage(
                offstage: selectedChatTab != null,
                child: _buildSelectedSurface(
                  selected,
                  surfaces,
                  isMutating: isMutating,
                ),
              ),
              if (selectedChatTab != null)
                ChatTabView(
                  key: ValueKey('chat-tab-view:${selectedChatTab.id}'),
                  tab: selectedChatTab,
                ),
            ],
          ),
        ),
      ],
    );
  }

  /// 세션 종류가 바뀌면 pane id가 같더라도 다른 세션이므로 pane 화면을 새로 만들어 스트림을 다시 연다
  Widget _buildSelectedSurface(
    MirrorPane pane,
    TaskSurfaces surfaces, {
    required bool isMutating,
  }) {
    if (surfaces.geometryTabId != null &&
        surfaces.geometryTabId != pane.tabId) {
      if (isMutating) {
        _pendingTabGeometry = null;
        return const Center(child: CircularProgressIndicator());
      }
      if (_pendingTabGeometry?.tabId != pane.tabId ||
          !identical(_pendingTabGeometry?.surfaces, surfaces)) {
        _pendingTabGeometry = (
          tabId: pane.tabId,
          surfaces: surfaces,
          future: ref
              .read(surfacesProvider(_task.id).notifier)
              .loadTabGeometry(pane.tabId),
        );
      }
      return FutureBuilder<TaskSurfaces?>(
        future: _pendingTabGeometry!.future,
        builder: (context, snapshot) => snapshot.hasError
            ? _SurfacesUnavailable(
                reason: SurfaceUnavailableReason.unknown,
                onRetry: () => setState(() => _pendingTabGeometry = null),
              )
            : const Center(child: CircularProgressIndicator()),
      );
    }
    final routeActive =
        _tab == TaskDockTab.terminal &&
        _selectedChatTabId == null &&
        (ModalRoute.isCurrentOf(context) ?? true);
    final chatMode = _chatModePaneIds.contains(pane.id);
    return KeyedSubtree(
      key: ValueKey(surfaces.sessionType),
      child: Stack(
        fit: StackFit.expand,
        children: [
          ExcludeFocus(
            excluding: chatMode || !routeActive,
            child: Offstage(
              offstage: chatMode,
              child: PaneTerminalView(
                key: ValueKey('${surfaces.sessionType.name}:${pane.id}'),
                taskId: _task.id,
                pane: pane,
                canResize: surfaces.canResize,
                canRefreshHistory: surfaces.canRefreshHistory,
                canPrepareDirectConnection: surfaces.canPrepareDirectConnection,
                sessionType: surfaces.sessionType,
                canRespondToDeviceQueries: surfaces.canRespondToDeviceQueries,
                isActive: !chatMode && routeActive,
                onToggleChat: _toggleSelectedPaneChat,
                commandDraft: _commandDrafts.putIfAbsent((
                  surfaces.sessionType,
                  pane.tabId,
                  pane.id,
                ), TextEditingController.new),
              ),
            ),
          ),
          for (final chatPane in surfaces.allPanes.where(
            (entry) => _chatPaneIds.contains(entry.id),
          ))
            Offstage(
              key: ValueKey('pane-chat:${chatPane.id}'),
              offstage: !chatMode || chatPane.id != pane.id,
              child: ExcludeFocus(
                excluding: !chatMode || chatPane.id != pane.id || !routeActive,
                child: TickerMode(
                  enabled: chatMode && chatPane.id == pane.id && routeActive,
                  child: PaneChatView(
                    target: (taskId: _task.id, paneId: chatPane.id),
                    isActive: chatMode && chatPane.id == pane.id && routeActive,
                    onReturnToTerminal: () =>
                        _setPaneChatMode(chatPane.id, false),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// 터미널 위에 떠서 선택한 pane을 채팅으로 볼지 정한다. 켜짐과 꺼짐은 테두리 색으로만 구분한다
class _PaneChatToggle extends ConsumerWidget {
  const _PaneChatToggle({
    required this.target,
    required this.isChatMode,
    required this.onPressed,
  });

  final PaneChatTarget target;
  final bool isChatMode;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // 채팅을 보는 동안에는 채팅 화면이 같은 조회를 하므로 따로 확인하지 않는다
    final hasAgent =
        !isChatMode && ref.watch(paneAgentProvider(target)) != null;
    if (!isChatMode && !hasAgent) return const SizedBox.shrink();
    return Semantics(
      identifier: 'pane-chat-toggle',
      toggled: isChatMode,
      child: OutlinedButton.icon(
        onPressed: onPressed,
        icon: Icon(
          isChatMode ? Icons.terminal : Icons.chat_bubble_outline,
          size: 14,
        ),
        label: Text(context.tr(isChatMode ? '터미널' : '채팅')),
        style: OutlinedButton.styleFrom(
          side: BorderSide(
            color: isChatMode ? AppColors.brandPrimary : AppColors.borderStrong,
          ),
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(5)),
          minimumSize: const Size(0, 30),
          padding: const EdgeInsets.symmetric(horizontal: 8),
          foregroundColor: isChatMode
              ? AppColors.textPrimary
              : AppColors.textSecondary,
          textStyle: const TextStyle(fontSize: 12),
        ),
      ),
    );
  }
}

/// 세션을 비출 수 없을 때. 빈 터미널 대신 사유와 되돌아갈 길을 준다
class _SurfacesUnavailable extends StatelessWidget {
  const _SurfacesUnavailable({
    required this.reason,
    required this.onRetry,
    this.message,
  });

  final SurfaceUnavailableReason reason;
  final VoidCallback onRetry;
  final String? message;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: EdgeInsets.all(AppSizes.p24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              message ?? surfaceUnavailableMessage(reason),
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodyMedium,
            ),
            SizedBox(height: AppSizes.p16),
            FilledButton(onPressed: onRetry, child: Text(context.tr('다시 시도'))),
          ],
        ),
      ),
    );
  }
}

/// 나뉜 탭을 볼 때 터미널 바로 위에 `탭 › pane`을 적어, 탭 줄을 밀어 지금 탭이 가려져도 어느 묶음의 pane인지 보인다.
/// 데스크톱의 선택한 pane 헤더와 같은 brand 틴트로 칠한다
class _CurrentPaneLabel extends StatelessWidget {
  const _CurrentPaneLabel({required this.surfaces, required this.selected});
  final TaskSurfaces surfaces;
  final MirrorPane selected;

  @override
  Widget build(BuildContext context) {
    final windows = surfaces.tabs.where((tab) => tab.panes.isNotEmpty).toList();
    final windowIndex = windows.indexWhere(
      (tab) => tab.panes.contains(selected),
    );
    if (windowIndex < 0 || windows[windowIndex].panes.length < 2) {
      return const SizedBox.shrink();
    }
    final window = windows[windowIndex];
    final paneNumber = window.panes.indexOf(selected) + 1;
    return Semantics(
      identifier: 'terminal-current-pane-label',
      container: true,
      child: Container(
        height: 24,
        width: double.infinity,
        padding: const EdgeInsets.symmetric(horizontal: 10),
        color: AppColors.brandSubtle,
        child: Row(
          children: [
            Flexible(
              child: Text(
                '${terminalWindowLabel(context, window, windowIndex)} ›',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(fontSize: 11, color: context.shellSecondary),
              ),
            ),
            const SizedBox(width: 5),
            Flexible(
              child: Text(
                selected.displayName(paneNumber),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 11,
                  fontWeight: FontWeight.w600,
                  color: context.shellHoverText,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
