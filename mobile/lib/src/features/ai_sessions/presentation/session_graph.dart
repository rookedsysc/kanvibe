import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals, setEquals;
import 'package:flutter/gestures.dart' show DragStartBehavior;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../common/constants/project_colors.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/constants/app_colors.dart';
import '../../../common/providers.dart';
import '../../../common/network/desktop_client.dart';
import '../../../common/network/desktop_connection.dart';
import '../../board/domain/board_task.dart';
import '../../board/presentation/widgets/task_project_icon.dart';
import '../../chat_history/domain/chat_history.dart';
import '../../pane_chat/application/pane_chat_controller.dart';
import '../../pane_chat/domain/pane_chat.dart';
import '../application/ai_sessions_controller.dart';
import '../domain/agent_call_graph.dart';
import '../domain/session_graph.dart';
import '../domain/session_sort.dart';
import 'session_sort_picker.dart';
import 'widgets/ai_polling.dart';
import 'widgets/graph_transcript_preview.dart';
import 'widgets/session_grid.dart';
import 'widgets/session_graph_chrome.dart';

typedef OpenSessionPane = void Function(
  BoardTask task,
  String windowId,
  String paneId,
);

/// Both the global destination and task dock render this canvas. Callers provide
/// the current task/project selection; discovery resolves pane ownership once.
class AgentSessionGraph extends ConsumerStatefulWidget {
  const AgentSessionGraph({
    required this.tasks,
    required this.onOpenPane,
    this.showSummary = false,
    this.onKeyboardNavigation,
    super.key,
  });
  final List<BoardTask> tasks;
  final OpenSessionPane onOpenPane;
  final bool showSummary;

  /// Records navigation at dispatch for the graph profile target.
  final void Function(Key card, bool changed, bool deferred)?
  onKeyboardNavigation;

  @override
  ConsumerState<AgentSessionGraph> createState() => _AgentSessionGraphState();
}

int _countChildren(List<AgentCallNode> nodes) =>
    nodes.fold(0, (n, child) => n + 1 + _countChildren(child.children));

typedef _BindingKey = (String, String, String);
typedef _PaneState = ({PaneChatAgentActivity activity, DateTime? lastActivity});
typedef _ChildTree = ({
  String? launch,
  String? session,
  List<AgentCallNode> nodes,
});
typedef _NodeId = (String, String, String, String);

class _GraphNode {
  _GraphNode(
    this.id,
    this.title,
    this.icon, {
    this.pane,
    this.projectIcon,
    this.projectColor,
    this.child,
    this.childProvider,
    this.parent,
  });
  final _NodeId id;
  final String title;
  final IconData icon;
  final String? projectIcon;

  /// 프로젝트 노드에 데스크탑에서 지정한 색. 없으면 이름 해시 팔레트를 쓴다
  final String? projectColor;
  final SessionPaneBinding? pane;
  final AgentCallNode? child;
  final String? childProvider;
  final _GraphNode? parent;
  final List<_GraphNode> children = [];
  Rect box = Rect.zero;
  DateTime? lastActivity;
  String sortProject = '', sortAgent = '', sortStatus = 'unknown';
  double heightFor(double width) {
    if (pane != null) return width <= 244 ? 420 : 366;
    final preview = child?.preview;
    if (preview == null) return 68;
    if (width > 218) return 184;
    if (preview.length == 1 &&
        (preview.first.role == 'tool' || preview.first.toolName != null)) {
      return 108;
    }
    return 134;
  }

  SessionSortValues get sortValues => (
    id: id.toString(),
    title: title,
    project: sortProject,
    agent: sortAgent,
    status: sortStatus,
    lastActivityAt: lastActivity,
  );
}

/// Records are sorted by start height. Prefix maxima also cover connectors that cross the viewport.
class _VerticalIndex {
  _VerticalIndex(Iterable<(_GraphNode, double, double)> intervals) {
    final ordered = intervals.toList()..sort((a, b) => a.$2.compareTo(b.$2));
    double end = double.negativeInfinity;
    for (final row in ordered) {
      end = math.max(end, row.$3);
      rows.add((row.$1, row.$2, end));
    }
  }
  final rows = <(_GraphNode, double, double)>[];
  Iterable<_GraphNode> candidates(Rect view) sync* {
    int low = 0, high = rows.length;
    while (low < high) {
      final mid = (low + high) ~/ 2;
      if (rows[mid].$3 < view.top) {
        low = mid + 1;
      } else {
        high = mid;
      }
    }
    for (int i = low; i < rows.length && rows[i].$2 <= view.bottom; i++) {
      yield rows[i].$1;
    }
  }
}

class _AgentSessionGraphState extends ConsumerState<AgentSessionGraph> {
  static const _overviewScale = .12;
  final _camera = TransformationController();
  bool _initialCameraSet = false;
  final _graphFocus = FocusNode(debugLabel: 'Session graph');
  final _selected = ValueNotifier<_NodeId?>(null);
  final _lineage = <_NodeId>[];
  List<_GraphNode> _visible = const [];
  Map<_NodeId, int> _order = const {};
  int _ordinal = 0;
  bool _centered = false;

  _GraphNode? _resolve() {
    for (final ancestor in _lineage) {
      final idx = _order[ancestor];
      if (idx != null) return _visible[idx];
    }
    return _visible.isEmpty
        ? null
        : _visible[_ordinal.clamp(0, _visible.length - 1)];
  }

  void _select(_GraphNode node) {
    _ordinal = _order[node.id]!;
    _lineage.clear();
    for (
      _GraphNode? ancestor = node;
      ancestor != null;
      ancestor = ancestor.parent
    ) {
      _lineage.add(ancestor.id);
    }
    _selected.value = node.id;
    if (_centered) {
      _moveCamera(node.box.center, _camera.value.planarScale);
    }
  }

  void _moveCamera(Offset world, double scale) {
    final center = _view.center(Offset.zero);
    final value = Matrix4.translationValues(
      center.dx - world.dx * scale,
      center.dy - world.dy * scale,
      0,
    )..scaleByDouble(scale, scale, scale, 1);
    if (value != _camera.value) _camera.value = value;
  }

  KeyEventResult _key(FocusNode focus, KeyEvent event) {
    if (!focus.hasPrimaryFocus ||
        event is KeyUpEvent ||
        HardwareKeyboard.instance.isControlPressed ||
        HardwareKeyboard.instance.isMetaPressed ||
        HardwareKeyboard.instance.isAltPressed) {
      return KeyEventResult.ignored;
    }
    final current = _resolve();
    if (current == null) return KeyEventResult.ignored;
    final key = event.logicalKey;
    var target = current;
    if (key == LogicalKeyboardKey.arrowRight) {
      if (_collapsed.contains(current.id) && current.children.isNotEmpty) {
        setState(() => _collapsed.remove(current.id));
        _centered = true;
        final id = current.children.first.id;
        if (event is KeyDownEvent) {
          widget.onKeyboardNavigation?.call(ValueKey(id), true, true);
        }
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (!mounted) return;
          final i = _order[id];
          if (i != null) _select(_visible[i]);
        });
        return KeyEventResult.handled;
      }
      target = current.children.firstOrNull ?? current;
    } else if (key == LogicalKeyboardKey.arrowLeft) {
      target = current.parent ?? current;
    } else if (key == LogicalKeyboardKey.arrowDown ||
        key == LogicalKeyboardKey.arrowUp) {
      if (_selected.value != null) {
        final siblings =
            current.parent?.children ??
            _visible.where((n) => n.parent == null).toList();
        final offset = key == LogicalKeyboardKey.arrowDown ? 1 : -1;
        target =
            siblings[(siblings.indexOf(current) + offset).clamp(
              0,
              siblings.length - 1,
            )];
      }
    } else if (key == LogicalKeyboardKey.home) {
      target = _visible.first;
    } else if (key == LogicalKeyboardKey.end) {
      target = _visible.last;
    } else if (key == LogicalKeyboardKey.space ||
        key == LogicalKeyboardKey.enter) {
      final binding = current.pane;
      if (key == LogicalKeyboardKey.enter && binding != null) {
        final target = (taskId: binding.task.id, paneId: binding.paneId);
        final launch = ref
            .read(paneChatProvider(target))
            .value
            ?.snapshot
            .targetToken;
        if (launch != null) {
          _openGraphPane(context, ref, binding, launch, widget.onOpenPane);
        }
      } else if (current.children.isNotEmpty) {
        setState(() {
          if (!_collapsed.remove(current.id)) _collapsed.add(current.id);
        });
      }
    } else if ([
      LogicalKeyboardKey(0x2b),
      LogicalKeyboardKey.equal,
      LogicalKeyboardKey.minus,
      LogicalKeyboardKey.numpadAdd,
      LogicalKeyboardKey.numpadSubtract,
    ].contains(key)) {
      _centered = true;
      _zoom(
        key == LogicalKeyboardKey.minus ||
                key == LogicalKeyboardKey.numpadSubtract
            ? .8
            : 1.25,
      );
    } else if (key == LogicalKeyboardKey.digit0) {
      _centered = false;
      _zoom(null);
      return KeyEventResult.handled;
    } else {
      return KeyEventResult.ignored;
    }
    if (widget.onKeyboardNavigation != null &&
        event is KeyDownEvent &&
        (key == LogicalKeyboardKey.home ||
            key == LogicalKeyboardKey.end ||
            key == LogicalKeyboardKey.arrowLeft ||
            key == LogicalKeyboardKey.arrowRight ||
            key == LogicalKeyboardKey.arrowUp ||
            key == LogicalKeyboardKey.arrowDown)) {
      widget.onKeyboardNavigation!(
        ValueKey(target.id),
        !_centered || _selected.value != target.id,
        false,
      );
    }
    _centered = true;
    _select(target);
    return KeyEventResult.handled;
  }

  PaneChatAgentActivity? _filter;
  Size _view = Size.zero;
  Size _extent = Size.zero;

  void _toolbarZoom(double? factor) {
    _centered = false;
    _zoom(factor);
    _graphFocus.requestFocus();
  }

  double get _fitScale => math.min(
    1.0,
    math.min(
      math.max(1.0, _view.width - 24) / _extent.width,
      math.max(1.0, _view.height - 24) / _extent.height,
    ),
  );

  double get _minimumScale =>
      math.min(math.min(_overviewScale, _fitScale), _camera.value.planarScale);

  void _zoom(double? factor) {
    if (_view.isEmpty || _extent.isEmpty) return;
    final previous = _camera.value;
    final current = previous.planarScale;
    final scale = factor == null
        ? _fitScale
        : (current * factor).clamp(_minimumScale, 2.5);
    final center = _view.center(Offset.zero);
    final world = factor == null
        ? _extent.center(Offset.zero)
        : _camera.toScene(center);
    _camera.value = Matrix4.translationValues(
      center.dx - world.dx * scale,
      center.dy - world.dy * scale,
      0,
    )..scaleByDouble(scale, scale, scale, 1);
  }

  final _collapsed = <_NodeId>{};

  /// 사용자가 아래 모서리를 끌어 바꾼 에이전트 카드 높이
  final _cardHeights = <_NodeId, double>{};

  /// 사용자가 에이전트 카드 오른쪽 모서리를 끌어 바꾼 에이전트 열 폭. 열의 카드가 모두 같은 폭을 쓴다
  double? _agentColumnWidth;
  final _trees = <_BindingKey, _ChildTree>{};
  final _statusRevision = ValueNotifier<int>(0);
  bool _treeDirty = true, _recentTimeChanged = false;
  int? _sourceSignature;
  Set<String> _cachedScope = {};
  List<SessionSortKey> _cachedSort = const [];
  PaneChatAgentActivity? _cachedFilter;
  List<_GraphNode> _roots = const [];
  List<_GraphNode>? _geometryRoots;
  double? _geometryWidth;
  int? _collapseSignature;
  int? _cardHeightSignature;
  double? _geometryAgentColumnWidth;
  late _VerticalIndex _cardIndex, _edgeIndex;
  Offset _graphExtent = Offset.zero;
  static const _statusBatchSize = 4;

  final _paneStates = <_BindingKey, _PaneState?>{};
  Set<_BindingKey> _statusKeys = {};
  Set<_BindingKey> _visibleKeys = {};
  DesktopConnection? _statusConnection;
  Object? _statusRequest;

  Future<void> _readPaneStates(
    DesktopConnection? connection,
    List<SessionPaneBinding> bindings,
  ) async {
    if (!mounted || connection == null || _statusRequest != null) return;
    final request = Object();
    _statusRequest = request;
    final client = ref.read(desktopClientProvider);
    final states = <_BindingKey, _PaneState?>{};
    final panesToCheck = bindings
        .where(
          (binding) =>
              !_visibleKeys.contains(binding.key) ||
              !_paneStates.containsKey(binding.key),
        )
        .toList();
    try {
      for (var i = 0; i < panesToCheck.length; i += _statusBatchSize) {
        if (!mounted || _statusRequest != request) return;
        await Future.wait(
          panesToCheck.skip(i).take(_statusBatchSize).map((binding) async {
            try {
              final snapshot = await client.fetchPaneChat(connection, (
                taskId: binding.task.id,
                paneId: binding.paneId,
              ), includeScreen: false);
              states[binding.key] = _stateFor(binding, snapshot);
            } on Exception {
              // Keep the last observed status until the next successful read.
            }
          }),
        );
      }
      if (!mounted || _statusRequest != request) return;
      states.removeWhere(
        (key, _) => _visibleKeys.contains(key) && _paneStates.containsKey(key),
      );
      if (states.entries.any(
        (entry) => _paneStates[entry.key] != entry.value,
      )) {
        setState(() {
          _paneStates.addAll(states);
          _treeDirty = true;
        });
      }
    } finally {
      if (_statusRequest == request) _statusRequest = null;
    }
  }

  _PaneState? _stateFor(SessionPaneBinding binding, PaneChatSnapshot snapshot) {
    if (snapshot.provider != binding.provider ||
        snapshot.paneId != binding.paneId) {
      return null;
    }
    return (
      activity: snapshot.agentActivity,
      lastActivity: snapshot.transcript.messages.firstOrNull?.timestamp,
    );
  }

  @override
  void dispose() {
    _graphFocus.dispose();
    _statusRevision.dispose();
    _selected.dispose();
    _camera.dispose();
    super.dispose();
  }

  List<_GraphNode> _buildForest(
    List<SessionPaneBinding> panes,
    List<SessionSortKey> sort,
    Map<_BindingKey, _PaneState?> paneStates,
  ) {
    final projects = <String, _GraphNode>{};
    final tasks = <String, _GraphNode>{};
    for (final pane in panes) {
      final task = pane.task;
      final projectId = task.projectId!;
      final project = projects.putIfAbsent(
        projectId,
        () => _GraphNode(
          ('project', projectId, '', ''),
          task.projectName ?? projectId,
          Icons.folder_outlined,
          projectIcon: task.projectIconDataUrl,
          projectColor: task.projectColor,
        ),
      );
      final taskNode = tasks.putIfAbsent(task.id, () {
        final node = _GraphNode(
          ('task', task.id, '', ''),
          task.title,
          Icons.task_alt,
          parent: project,
        );
        project.children.add(node);
        return node;
      });
      final tree = _trees[pane.key];
      final paneNode = _GraphNode(
        ('pane', task.id, pane.paneId, pane.provider),
        pane.provider,
        Icons.terminal,
        pane: pane,
        parent: taskNode,
      );
      project.sortProject = project.title;
      taskNode.sortProject = project.title;
      paneNode.sortProject = project.title;
      paneNode.sortAgent = pane.provider;
      paneNode.sortStatus = switch (paneStates[pane.key]?.activity) {
        PaneChatAgentActivity.working => 'running',
        PaneChatAgentActivity.idle => 'waiting',
        _ => 'unknown',
      };
      paneNode.lastActivity = paneStates[pane.key]?.lastActivity;
      taskNode.children.add(paneNode);
      final seen = <String>{};
      void append(_GraphNode parent, List<AgentCallNode> children) {
        for (final child in children) {
          if (!seen.add(child.id)) continue;
          final id = (
            'child',
            task.id,
            pane.paneId,
            '${tree?.launch}/${tree?.session}/${child.id}',
          );
          final node = _GraphNode(
            id,
            child.task ?? child.agentType ?? child.id,
            Icons.subdirectory_arrow_right,
            child: child,
            childProvider: pane.provider,
            parent: parent,
          );
          node.sortProject = project.title;
          node.sortAgent = child.agentType ?? pane.provider;
          node.sortStatus = child.endedAt != null ? 'completed' : 'running';
          node.lastActivity = child.endedAt ?? child.startedAt;
          parent.children.add(node);
          append(node, child.children);
        }
      }

      append(paneNode, tree?.nodes ?? const []);
    }
    int compare(_GraphNode a, _GraphNode b) =>
        compareSessions(a.sortValues, b.sortValues, sort);
    void order(_GraphNode node) {
      for (final child in node.children) {
        order(child);
        final time = child.lastActivity;
        if (time != null &&
            (node.lastActivity == null || time.isAfter(node.lastActivity!))) {
          node.lastActivity = time;
        }
      }
      node.children.sort(compare);
    }

    final roots = projects.values.toList();
    for (final node in roots) {
      order(node);
    }
    return roots..sort(compare);
  }

  void _receiveTree(
    SessionPaneBinding binding,
    _ChildTree tree,
    PaneChatSnapshot snapshot,
  ) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final key = binding.key;
      if (!mounted || !_visibleKeys.contains(key)) return;
      final status = _stateFor(binding, snapshot);
      final old = _trees[key];
      final previous = _paneStates[key];
      if (old == tree && previous == status) return;
      _trees[key] = tree;
      _paneStates[key] = status;
      if (previous?.lastActivity != status?.lastActivity) {
        _recentTimeChanged = true;
      }
      final childrenChanged =
          !listEquals(old?.nodes ?? const [], tree.nodes) ||
          tree.nodes.isNotEmpty &&
              (old?.session != tree.session || old?.launch != tree.launch);
      final statusChanged = previous?.activity != status?.activity;
      final membershipChanged =
          _filter != null &&
          ((previous?.activity == _filter) != (status?.activity == _filter));
      if (childrenChanged ||
          membershipChanged ||
          statusChanged &&
              _cachedSort.any((k) => k.field == SessionSortField.status)) {
        setState(() => _treeDirty = true);
      }
      if (statusChanged) _statusRevision.value++;
    });
  }

  // Keyboard selection changes only the semantics and focus paint. The pane
  // preview keeps its subtree, and no Material border tween delays the cue.
  /// 손잡이를 끈 거리만큼 에이전트 카드 높이를 바꾼다. 처음 끌 때는 지금 그려진 높이에서 시작한다
  void _resizeCard(_GraphNode node, double distance) => setState(() {
    final height = _cardHeights[node.id] ?? node.box.height;
    _cardHeights[node.id] = (height + distance).clamp(
      _minCardHeight,
      _maxCardHeight,
    );
  });

  /// 손잡이를 끈 가로 거리만큼 에이전트 열 폭을 바꾼다. 처음 끌 때는 지금 그려진 카드 폭에서 시작한다
  void _resizeAgentColumn(_GraphNode node, double distance) => setState(() {
    final width = _agentColumnWidth ?? node.box.width;
    _agentColumnWidth = (width + distance).clamp(
      _minAgentColumnWidth,
      _maxAgentColumnWidth,
    );
  });

  Widget _focusFrame(_GraphNode node, Widget child) =>
      ValueListenableBuilder<_NodeId?>(
        valueListenable: _selected,
        child: child,
        builder: (context, id, card) {
          final selected = id == node.id;
          final theme = Theme.of(context);
          return Semantics(
            container: true,
            focusable: true,
            focused: selected,
            label: node.title,
            expanded: node.children.isEmpty
                ? null
                : !_collapsed.contains(node.id),
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: selected
                  ? BoxDecoration(
                      borderRadius: BorderRadius.circular(6),
                      border: Border.all(
                        color: theme.brightness == Brightness.dark
                            ? const Color(0xff88a9ff)
                            : theme.colorScheme.primary,
                        width: 2,
                      ),
                    )
                  : const BoxDecoration(),
              child: card,
            ),
          );
        },
      );

  @override
  Widget build(BuildContext context) {
    final graph = ref.watch(sessionGraphProvider);
    final ids = widget.tasks.map((t) => t.id).toSet();
    final all = graph.value?.bindings ?? const <SessionPaneBinding>[];
    final bindings = all.where((b) => ids.contains(b.task.id)).toList();
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    final statusKeys = bindings.map((binding) => binding.key).toSet();
    if (_statusConnection != connection ||
        !setEquals(_statusKeys, statusKeys)) {
      if (_statusConnection != connection) {
        _paneStates.clear();
        _trees.clear();
        _treeDirty = true;
      } else {
        _paneStates.removeWhere((key, _) => !statusKeys.contains(key));
      }
      _statusConnection = connection;
      _statusKeys = statusKeys;
      _statusRequest = null;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_statusConnection == connection &&
            identical(_statusKeys, statusKeys)) {
          unawaited(_readPaneStates(connection, bindings));
        }
      });
    }
    _trees.removeWhere((key, _) => !statusKeys.contains(key));
    List<SessionPaneBinding> matching(PaneChatAgentActivity? status) =>
        status == null
        ? bindings
        : bindings
              .where((b) => _paneStates[b.key]?.activity == status)
              .toList();
    final sort =
        ref.watch(sessionSortProvider).value ?? const <SessionSortKey>[];
    final signature = Object.hashAll(
      all.map(
        (b) => Object.hash(
          b.key,
          b.windowId,
          b.task.title,
          b.task.projectName,
          b.task.projectIconDataUrl,
        ),
      ),
    );
    if (_treeDirty ||
        signature != _sourceSignature ||
        !setEquals(ids, _cachedScope) ||
        !listEquals(sort, _cachedSort) ||
        _cachedFilter != _filter) {
      _roots = _buildForest(matching(_filter), sort, _paneStates);
      _treeDirty = false;
      _sourceSignature = signature;
      _cachedScope = ids;
      _cachedSort = sort;
      _cachedFilter = _filter;
    }
    final roots = _roots;
    if (roots.isEmpty) _visibleKeys = {};
    final content = AiPolling(
      interval: const Duration(seconds: 5),
      onRefresh: () {
        unawaited(_readPaneStates(connection, bindings));
        if (!ref.read(sessionGraphProvider).isLoading) {
          if (_recentTimeChanged) {
            _treeDirty = true;
            _recentTimeChanged = false;
          }
          ref.invalidate(sessionGraphProvider);
        }
      },
      child: Column(
        children: [
          SizedBox(
            height: 42,
            child: Row(
              children: [
                Expanded(
                  child: ValueListenableBuilder<int>(
                    valueListenable: _statusRevision,
                    builder: (_, _, _) => ListView(
                      scrollDirection: Axis.horizontal,
                      children: [
                        for (final (state, label) in [
                          (null, '전체'),
                          (PaneChatAgentActivity.working, '실행 중'),
                          (PaneChatAgentActivity.idle, '대기 중'),
                        ])
                          GraphFilterButton(
                            label:
                                '${context.tr(label)} ${matching(state).length}',
                            selected: _filter == state,
                            onPressed: () => setState(() => _filter = state),
                          ),
                      ],
                    ),
                  ),
                ),
                const SessionSortPicker(showLabel: true),
              ],
            ),
          ),
          if (widget.showSummary)
            SizedBox(
              height: 31.5,
              child: Align(
                alignment: Alignment.centerLeft,
                child: Text(
                  context.tr('에이전트 세션 {sessions}개 · 서브에이전트 {children}개', {
                    'sessions': matching(_filter).length,
                    'children': matching(_filter).fold<int>(
                      0,
                      (n, pane) =>
                          n +
                          _countChildren(_trees[pane.key]?.nodes ?? const []),
                    ),
                  }),
                  style: Theme.of(context).textTheme.labelSmall,
                ),
              ),
            ),
          Expanded(
            child: roots.isEmpty
                ? Center(
                    child: graph.isLoading && !graph.hasValue
                        ? const CircularProgressIndicator()
                        : Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Text(
                                graph.hasError
                                    ? context.tr('불러오지 못했습니다.')
                                    : context.tr('실행 중인 AI 세션이 없습니다.'),
                              ),
                              if (_filter != null)
                                TextButton(
                                  autofocus: _selected.value != null,
                                  onPressed: () {
                                    setState(() => _filter = null);
                                    WidgetsBinding.instance
                                        .addPostFrameCallback((_) {
                                          if (mounted) {
                                            _graphFocus.requestFocus();
                                          }
                                        });
                                  },
                                  child: Text(context.tr('전체')),
                                ),
                            ],
                          ),
                  )
                : LayoutBuilder(
                    builder: (context, constraints) {
                      final widths = [
                        (.14 * constraints.maxWidth).clamp(130.0, 180.0),
                        (.2 * constraints.maxWidth).clamp(168.0, 240.0),
                        _agentColumnWidth ??
                            (.29 * constraints.maxWidth).clamp(244.0, 350.0),
                        (.24 * constraints.maxWidth).clamp(218.0, 300.0),
                      ];
                      final gap = (.026 * constraints.maxWidth).clamp(
                        20.0,
                        34.0,
                      );
                      final collapsed = Object.hashAllUnordered(_collapsed);
                      final cardHeights = Object.hashAllUnordered(
                        _cardHeights.entries.map(
                          (entry) => Object.hash(entry.key, entry.value),
                        ),
                      );
                      final geometryChanged =
                          !identical(roots, _geometryRoots) ||
                          _geometryWidth != constraints.maxWidth ||
                          _collapseSignature != collapsed ||
                          _cardHeightSignature != cardHeights ||
                          _geometryAgentColumnWidth != _agentColumnWidth;
                      if (geometryChanged) {
                        _geometryRoots = roots;
                        _geometryWidth = constraints.maxWidth;
                        _collapseSignature = collapsed;
                        _cardHeightSignature = cardHeights;
                        _geometryAgentColumnWidth = _agentColumnWidth;
                        final nodes = <_GraphNode>[];
                        var extent = Offset.zero;
                        double layout(
                          _GraphNode node,
                          double x,
                          double y,
                          int depth,
                        ) {
                          final width = widths[math.min(3, depth)];
                          final height =
                              _cardHeights[node.id] ?? node.heightFor(width);
                          node.box = Rect.fromLTWH(x, y, width, height);
                          nodes.add(node);
                          extent = Offset(
                            math.max(extent.dx, node.box.right),
                            math.max(extent.dy, node.box.bottom),
                          );
                          var bottom = y;
                          if (!_collapsed.contains(node.id)) {
                            for (final child in node.children) {
                              bottom =
                                  layout(
                                    child,
                                    x + width + gap,
                                    bottom,
                                    depth + 1,
                                  ) +
                                  10;
                            }
                          }
                          return math.max(y + height, bottom - 10);
                        }

                        var y = 40.5;
                        for (final root in roots) {
                          y = layout(root, 12, y, 0) + 18;
                        }
                        if (!_initialCameraSet && nodes.isNotEmpty) {
                          _initialCameraSet = true;
                          if (constraints.maxWidth <= 640) {
                            final pane = nodes
                                .where((n) => n.pane != null)
                                .firstOrNull;
                            if (pane != null) {
                              WidgetsBinding.instance.addPostFrameCallback((_) {
                                if (mounted &&
                                    _selected.value == null &&
                                    _camera.value.isIdentity()) {
                                  _camera.value = Matrix4.translationValues(
                                    12 - pane.box.left,
                                    0,
                                    0,
                                  );
                                }
                              });
                            }
                          }
                        }
                        _cardIndex = _VerticalIndex(
                          nodes.map((n) => (n, n.box.top, n.box.bottom)),
                        );
                        _edgeIndex = _VerticalIndex(
                          nodes.where((n) => n.parent != null).map((n) {
                            final py = n.parent!.box.top + 22,
                                cy = n.box.top + 22;
                            return (
                              n,
                              math.min(py, cy) - 1,
                              math.max(py, cy) + 1,
                            );
                          }),
                        );
                        _visible = nodes;
                        _order = {
                          for (var i = 0; i < nodes.length; i++) nodes[i].id: i,
                        };
                        _graphExtent = extent;
                      }
                      final cardIndex = _cardIndex, edgeIndex = _edgeIndex;
                      final extent = _graphExtent;
                      final resized = _view != constraints.biggest;
                      _view = constraints.biggest;
                      if ((geometryChanged || resized) &&
                          _selected.value != null) {
                        WidgetsBinding.instance.addPostFrameCallback((_) {
                          if (!mounted) return;
                          final resolved = _resolve();
                          if (resolved != null) _select(resolved);
                        });
                      }
                      _extent = Size(extent.dx + 12, extent.dy + 12);
                      return Focus(
                        focusNode: _graphFocus,
                        onKeyEvent: _key,
                        child: SessionGrid(
                          camera: _camera,
                          child: InteractiveViewer.builder(
                            key: const ValueKey("session-graph-viewport"),
                            onInteractionStart: (_) {
                              _centered = false;
                            },
                            transformationController: _camera,
                            minScale: _minimumScale,
                            maxScale: 2.5,
                            boundaryMargin: const EdgeInsets.all(
                              double.infinity,
                            ),
                            builder: (context, viewport) {
                              final overview =
                                  _camera.value.planarScale < _overviewScale;
                              final dividerColor = Theme.of(context)
                                  .dividerColor;
                              final seen = Rect.fromLTRB(
                                viewport.point0.x,
                                viewport.point0.y,
                                viewport.point2.x,
                                viewport.point2.y,
                              ).inflate(60);
                              final cards = cardIndex
                                  .candidates(seen)
                                  .where((node) => node.box.overlaps(seen))
                                  .toList();
                              _visibleKeys = {
                                for (final node in cards)
                                  if (node.pane case final pane?
                                      when !overview ||
                                          _selected.value == node.id)
                                    pane.key,
                              };
                              return SizedBox(
                                width: math.max(
                                  extent.dx + 12,
                                  constraints.maxWidth,
                                ),
                                height: math.max(
                                  extent.dy + 12,
                                  constraints.maxHeight,
                                ),
                                child: Stack(
                                  children: [
                                    Positioned.fromRect(
                                      rect: seen,
                                      child: RepaintBoundary(
                                        child: CustomPaint(
                                          painter: _Wires(
                                            edgeIndex,
                                            seen,
                                            dividerColor,
                                          ),
                                        ),
                                      ),
                                    ),
                                    Positioned(
                                      left: 12,
                                      top: 14,
                                      child: GraphColumnLabels(
                                        widths: widths,
                                        gap: gap,
                                      ),
                                    ),
                                    for (final node in cards)
                                      if (overview &&
                                          _selected.value != node.id)
                                        Positioned.fromRect(
                                          key: ValueKey(node.id),
                                          rect: node.box,
                                          child: ColoredBox(
                                            color: dividerColor,
                                          ),
                                        )
                                      else
                                        Positioned.fromRect(
                                          key: ValueKey(node.id),
                                          rect: node.box,
                                          child: RepaintBoundary(
                                            child: _focusFrame(
                                              node,
                                              Material(
                                                color: Theme.of(context)
                                                    .colorScheme
                                                    .surface,
                                                shape: RoundedRectangleBorder(
                                                  borderRadius:
                                                      BorderRadius.circular(6),
                                                  side: BorderSide(
                                                    color: Theme.of(context)
                                                        .dividerColor,
                                                  ),
                                                ),
                                                clipBehavior: Clip.antiAlias,
                                                child: Column(
                                                  crossAxisAlignment:
                                                      CrossAxisAlignment
                                                          .stretch,
                                                  children: [
                                                    if (node.pane == null)
                                                      InkWell(
                                                        onTap:
                                                            node
                                                                .children
                                                                .isEmpty
                                                            ? null
                                                            : () => setState(() {
                                                                if (!_collapsed
                                                                    .remove(
                                                                      node.id,
                                                                    )) {
                                                                  _collapsed
                                                                      .add(
                                                                        node.id,
                                                                      );
                                                                }
                                                              }),
                                                        child: Padding(
                                                          padding:
                                                              const EdgeInsets.all(
                                                                8,
                                                              ),
                                                          child: Row(
                                                            children: [
                                                              if (node.id.$1 ==
                                                                  'project')
                                                                TaskProjectIcon(
                                                                  dataUrl: node
                                                                      .projectIcon,
                                                                )
                                                              else if (node
                                                                      .childProvider
                                                                  case final provider?)
                                                                _ProviderIcon(
                                                                  provider:
                                                                      provider,
                                                                )
                                                              else
                                                                Icon(
                                                                  node.icon,
                                                                  size: 16,
                                                                ),
                                                              const SizedBox(
                                                                width: 5,
                                                              ),
                                                              Expanded(
                                                                child: Text(
                                                                  node.title,
                                                                  maxLines: 2,
                                                                  overflow:
                                                                      TextOverflow
                                                                          .ellipsis,
                                                                  style:
                                                                      node.id.$1 == 'project'
                                                                      ? TextStyle(
                                                                          color: projectNameColor(
                                                                            node.title,
                                                                            node.projectColor,
                                                                            Theme.of(
                                                                              context,
                                                                            ).colorScheme.surface,
                                                                          ),
                                                                        )
                                                                      : null,
                                                                ),
                                                              ),
                                                              if (node.child
                                                                  case final child?)
                                                                _GraphStatusBadge(
                                                                  label: context.tr(
                                                                    child.endedAt ==
                                                                            null
                                                                        ? '실행 중'
                                                                        : '완료',
                                                                  ),
                                                                  color:
                                                                      child.endedAt ==
                                                                          null
                                                                      ? AppColors
                                                                            .statusDone
                                                                      : Theme.of(
                                                                          context,
                                                                        ).colorScheme.onSurfaceVariant,
                                                                ),
                                                              if (node
                                                                  .children
                                                                  .isNotEmpty)
                                                                Text(
                                                                  '${_collapsed.contains(node.id) ? "▸" : "▾"} ${node.children.length}',
                                                                ),
                                                            ],
                                                          ),
                                                        ),
                                                      ),
                                                    if (node.pane
                                                        case final pane?)
                                                      Expanded(
                                                        child: _PanePreview(
                                                          binding: pane,
                                                          childrenCount: node
                                                              .children
                                                              .length,
                                                          collapsed: _collapsed
                                                              .contains(
                                                                node.id,
                                                              ),
                                                          onToggle: () =>
                                                              setState(() {
                                                                if (!_collapsed
                                                                    .remove(
                                                                      node.id,
                                                                    )) {
                                                                  _collapsed
                                                                      .add(
                                                                        node.id,
                                                                      );
                                                                }
                                                              }),
                                                          onOpen:
                                                              widget.onOpenPane,
                                                          onTree:
                                                              (
                                                                tree,
                                                                snapshot,
                                                              ) => _receiveTree(
                                                                pane,
                                                                tree,
                                                                snapshot,
                                                              ),
                                                        ),
                                                      ),
                                                    if (node.pane != null)
                                                      _CardResizeHandle(
                                                        onDrag: (distance) =>
                                                            _resizeCard(
                                                              node,
                                                              distance,
                                                            ),
                                                      ),
                                                    if (node.child
                                                        case final child?)
                                                      Expanded(
                                                        child: Padding(
                                                          padding:
                                                              const EdgeInsets.fromLTRB(
                                                                8,
                                                                4,
                                                                8,
                                                                6,
                                                              ),
                                                          child: GraphTranscriptPreview(
                                                            messages: child
                                                                .preview
                                                                .reversed
                                                                .toList(),
                                                            provider:
                                                                node.childProvider ??
                                                                '',
                                                            taskId: node.id.$2,
                                                          ),
                                                        ),
                                                      ),
                                                    if (node.child
                                                        case final child?)
                                                      Padding(
                                                        padding:
                                                            const EdgeInsets.fromLTRB(
                                                              8,
                                                              0,
                                                              8,
                                                              6,
                                                            ),
                                                        child: Text(
                                                          [
                                                            child.agentType,
                                                            child.skill,
                                                            if ((child.endedAt ??
                                                                        child
                                                                            .startedAt)
                                                                    ?.toLocal()
                                                                case final time?)
                                                              '${MaterialLocalizations.of(context).formatShortMonthDay(time)}  ${MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(time))}',
                                                          ].nonNulls.join(
                                                            ' · ',
                                                          ),
                                                          maxLines: 1,
                                                          overflow: TextOverflow
                                                              .ellipsis,
                                                          style:
                                                              Theme.of(context)
                                                                  .textTheme
                                                                  .labelSmall
                                                                  ?.copyWith(
                                                                    color: Theme.of(
                                                                      context,
                                                                    ).colorScheme.onSurfaceVariant,
                                                                  ),
                                                        ),
                                                      ),
                                                  ],
                                                ),
                                              ),
                                            ),
                                          ),
                                        ),
                                    // 카드 오른쪽 모서리에 걸쳐 둔다. 카드 안 내용(머리줄의 열기 버튼, 미리보기)을 가리지 않도록 아래 손잡이 줄은 비운다
                                    for (final node in cards)
                                      if (node.pane != null && !overview)
                                        Positioned(
                                          key: ValueKey((
                                            'column-resize',
                                            node.id,
                                          )),
                                          left: node.box.right - 10,
                                          top: node.box.top,
                                          width: 20,
                                          height: node.box.height - 16,
                                          child: _ColumnResizeHandle(
                                            onDrag: (distance) =>
                                                _resizeAgentColumn(
                                                  node,
                                                  distance,
                                                ),
                                          ),
                                        ),
                                  ],
                                ),
                              );
                            },
                          ),
                        ),
                      );
                    },
                  ),
          ),
          SizedBox(
            height: 42,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                const SizedBox(width: 9),
                Expanded(
                  child: Text(
                    context.tr('드래그로 이동'),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.labelSmall,
                  ),
                ),
                IconButton(
                  tooltip: context.tr('축소'),
                  icon: const Icon(Icons.remove, size: 18),
                  onPressed: () => _toolbarZoom(.8),
                ),
                ListenableBuilder(
                  listenable: _camera,
                  builder: (_, _) =>
                      Text('${(_camera.value.planarScale * 100).round()}%'),
                ),
                IconButton(
                  tooltip: context.tr('확대'),
                  icon: const Icon(Icons.add, size: 18),
                  onPressed: () => _toolbarZoom(1.25),
                ),
                IconButton(
                  tooltip: context.tr('그래프 맞춤'),
                  icon: const Icon(Icons.fit_screen_outlined, size: 18),
                  onPressed: () => _toolbarZoom(null),
                ),
              ],
            ),
          ),
        ],
      ),
    );
    return Theme(data: sessionGraphTheme(Theme.of(context)), child: content);
  }
}

class _GraphStatusBadge extends StatelessWidget {
  const _GraphStatusBadge({required this.label, required this.color});

  final String label;
  final Color color;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: Theme.of(context).scaffoldBackgroundColor,
      borderRadius: BorderRadius.circular(4),
    ),
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 2),
      child: Text(
        label,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: TextStyle(fontSize: 10, color: color),
      ),
    ),
  );
}

class _ProviderIcon extends StatelessWidget {
  const _ProviderIcon({required this.provider});
  final String provider;
  @override
  Widget build(BuildContext context) {
    final name = switch (provider) {
      'claude' || 'codex' || 'gemini' => '$provider-color',
      'opencode' => 'opencode',
      _ => null,
    };
    return name == null
        ? const Icon(Icons.terminal, size: 16)
        : SvgPicture.asset(
            'assets/providers/$name.svg',
            width: 16,
            height: 16,
            semanticsLabel: provider,
          );
  }
}

class _Wires extends CustomPainter {
  _Wires(this.index, this.viewport, this.color);
  final _VerticalIndex index;
  final Rect viewport;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.translate(-viewport.left, -viewport.top);
    final pen = Paint()
      ..color = color
      ..strokeWidth = 1
      ..style = PaintingStyle.stroke;
    for (final node in index.candidates(viewport)) {
      final parent = node.parent;
      if (parent == null) continue;
      final a = parent.box.topRight + const Offset(0, 22),
          b = node.box.topLeft + const Offset(0, 22);
      if (!Rect.fromPoints(a, b).inflate(1).overlaps(viewport)) continue;
      final mid = (a.dx + b.dx) / 2;
      canvas.drawPath(
        Path()
          ..moveTo(a.dx, a.dy)
          ..lineTo(mid, a.dy)
          ..lineTo(mid, b.dy)
          ..lineTo(b.dx, b.dy),
        pen,
      );
    }
  }

  @override
  bool shouldRepaint(_Wires old) =>
      old.index != index || old.viewport != viewport || old.color != color;
}

class _PanePreview extends ConsumerStatefulWidget {
  const _PanePreview({
    required this.binding,
    required this.childrenCount,
    required this.collapsed,
    required this.onToggle,
    required this.onOpen,
    required this.onTree,
  });
  final SessionPaneBinding binding;
  final int childrenCount;
  final bool collapsed;
  final VoidCallback onToggle;
  final OpenSessionPane onOpen;
  final void Function(_ChildTree, PaneChatSnapshot) onTree;
  @override
  ConsumerState<_PanePreview> createState() => _PanePreviewState();
}

class _PanePreviewState extends ConsumerState<_PanePreview> {
  Timer? _treeRefresh;
  String? _epoch;
  int? _seq;

  @override
  void dispose() {
    _treeRefresh?.cancel();
    super.dispose();
  }

  void _refreshNewCalls(PaneChatSnapshot? snapshot, AgentGraphTarget? target) {
    final transcript = snapshot?.transcript;
    if (target == null || transcript == null) {
      _seq = null;
      _treeRefresh?.cancel();
      return;
    }
    final previous = _seq;
    _seq = transcript.seq;
    if (_epoch != transcript.epoch) {
      _epoch = transcript.epoch;
      _treeRefresh?.cancel();
      return;
    }
    if (previous == null || transcript.seq <= previous) return;
    final calls = transcript.messages.take(
      math.min(24, transcript.seq - previous),
    );
    const operations = {
      'agent',
      'task',
      'spawn_agent',
      'close_agent',
      'wait_agent',
    };
    if (!calls.any((m) => operations.contains(m.toolName?.toLowerCase()))) {
      return;
    }
    final launch = snapshot?.targetToken;
    _treeRefresh?.cancel();
    _treeRefresh = Timer(const Duration(milliseconds: 300), () {
      if (!mounted) return;
      final pane = (taskId: target.taskId, paneId: widget.binding.paneId);
      final current = ref.read(paneChatProvider(pane)).value?.snapshot;
      if (current?.targetToken == launch &&
          current?.transcript.sessionId == target.sessionId) {
        ref.invalidate(agentCallGraphProvider(target));
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final binding = widget.binding;
    final onOpen = widget.onOpen;
    final onTree = widget.onTree;
    final target = (taskId: binding.task.id, paneId: binding.paneId);
    final chat = ref.watch(paneChatProvider(target)).value?.snapshot;
    final verified =
        chat?.paneId == binding.paneId && chat?.provider == binding.provider
        ? chat
        : null;
    final session = verified?.targetToken == null
        ? null
        : verified?.transcript.sessionId;
    _refreshNewCalls(
      verified,
      session == null
          ? null
          : (
              taskId: binding.task.id,
              provider: binding.provider,
              sessionId: session,
            ),
    );
    final nodes = session == null
        ? const <AgentCallNode>[]
        : ref
                  .watch(
                    agentCallGraphProvider((
                      taskId: binding.task.id,
                      provider: binding.provider,
                      sessionId: session,
                    )),
                  )
                  .value
                  ?.roots ??
              const <AgentCallNode>[];
    if (chat != null) {
      onTree((
        launch: verified?.targetToken,
        session: session,
        nodes: nodes,
      ), chat);
    }
    final status = switch (verified?.agentActivity) {
      PaneChatAgentActivity.working => context.tr('실행 중'),
      PaneChatAgentActivity.idle => context.tr('대기 중'),
      _ => context.tr('상태를 확인할 수 없습니다.'),
    };
    final messages = verified?.transcript.messages.take(24).toList();
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Tooltip(
            message: context.tr('터미널 열기'),
            child: InkWell(
              onTap: verified?.targetToken == null
                  ? null
                  : () => _openGraphPane(
                      context,
                      ref,
                      binding,
                      verified!.targetToken!,
                      onOpen,
                    ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 40),
                child: Row(
                  children: [
                    _ProviderIcon(provider: binding.provider),
                    const SizedBox(width: 6),
                    Text(
                      switch (binding.provider) {
                        'claude' => 'Claude',
                        'codex' => 'Codex',
                        'gemini' => 'Gemini',
                        'opencode' => 'OpenCode',
                        _ => binding.provider,
                      },
                      style: const TextStyle(
                        fontWeight: FontWeight.w600,
                        fontSize: 13,
                      ),
                    ),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: _GraphStatusBadge(
                          label: status,
                          color: switch (verified?.agentActivity) {
                            PaneChatAgentActivity.working =>
                              AppColors.statusDone,
                            PaneChatAgentActivity.idle =>
                              AppColors.statusProgress,
                            _ => Theme.of(context).colorScheme.onSurfaceVariant,
                          },
                        ),
                      ),
                    ),
                    const Icon(Icons.open_in_new, size: 15),
                  ],
                ),
              ),
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: GraphTranscriptPreview(
                messages: messages ?? const <ChatMessage>[],
                provider: binding.provider,
                taskId: binding.task.id,
                sessionId: verified?.transcript.sessionId,
              ),
            ),
          ),
          Text(
            [
              if (binding.task.sessionType case final type?
                  when type.isNotEmpty)
                type,
              binding.windowName ?? binding.windowId,
              binding.paneId,
            ].join(' · '),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.labelSmall,
          ),
          if (verified?.transcript.messages.firstOrNull?.timestamp?.toLocal()
              case final time?)
            Text(
              '${MaterialLocalizations.of(context).formatShortMonthDay(time)}  ${MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(time))}',
              style: Theme.of(context).textTheme.labelSmall,
            ),
          if (widget.childrenCount > 0)
            Padding(
              padding: const EdgeInsets.only(top: 4, bottom: 6),
              child: Material(
                color: Theme.of(context).colorScheme.surfaceContainerLow,
                borderRadius: BorderRadius.circular(4),
                child: InkWell(
                  borderRadius: BorderRadius.circular(4),
                  onTap: widget.onToggle,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 7,
                      vertical: 4,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        const Icon(Icons.account_tree_outlined, size: 13),
                        const SizedBox(width: 3),
                        Text(
                          context.tr('하위 세션 {count}개', {
                            'count': widget.childrenCount,
                          }),
                          style: Theme.of(context).textTheme.labelSmall,
                        ),
                        Icon(
                          widget.collapsed
                              ? Icons.chevron_right
                              : Icons.expand_more,
                          size: 14,
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

Future<void> _openGraphPane(
  BuildContext context,
  WidgetRef ref,
  SessionPaneBinding binding,
  String launch,
  OpenSessionPane onOpen,
) async {
  final target = (taskId: binding.task.id, paneId: binding.paneId);

  final connection = ref
      .read(connectionControllerProvider)
      .value
      ?.activeConnection;
  if (connection == null) return;
  try {
    final fresh = await ref
        .read(desktopClientProvider)
        .fetchPaneChat(connection, target, includeScreen: false);
    if (!context.mounted) return;
    final active = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (active?.id == connection.id &&
        active?.token == connection.token &&
        fresh.targetToken == launch &&
        fresh.paneId == binding.paneId &&
        fresh.provider == binding.provider) {
      onOpen(binding.task, binding.windowId, binding.paneId);
      return;
    }
  } on DesktopRequestException {
    if (!context.mounted) return;
  }
  ScaffoldMessenger.maybeOf(
    context,
  )?.showSnackBar(SnackBar(content: Text(context.tr('해당 터미널 탭을 찾지 못했습니다.'))));
}

/// 끌어서 줄이거나 늘릴 수 있는 에이전트 열 폭의 범위. 가장 좁은 기본 폭보다 좁아지지 않고, 넓은 화면 한쪽을 넘지 않는다
const _minAgentColumnWidth = 244.0;
const _maxAgentColumnWidth = 900.0;

/// 에이전트 카드 오른쪽 모서리에 걸친 손잡이. 좌우로 끌면 에이전트 열 전체의 폭이 바뀌고, 캔버스 이동은 시작하지 않는다
class _ColumnResizeHandle extends StatelessWidget {
  const _ColumnResizeHandle({required this.onDrag});

  /// 카드 좌표로 옮긴 가로 거리. 캔버스 확대와 상관없이 열 폭에 그대로 더한다
  final ValueChanged<double> onDrag;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    label: context.tr('에이전트 열 폭 조절'),
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      dragStartBehavior: DragStartBehavior.down,
      onHorizontalDragUpdate: (details) => onDrag(details.delta.dx),
      child: const SizedBox.expand(),
    ),
  );
}

/// 끌어서 줄이거나 늘릴 수 있는 에이전트 카드 높이의 범위. 머리줄과 채팅 몇 줄은 늘 보이고, 한 화면을 넘지 않는다
const _minCardHeight = 160.0;
const _maxCardHeight = 1200.0;

/// 에이전트 카드 맨 아래 줄의 손잡이. 위아래로 끌면 카드 높이가 바뀌고, 캔버스 이동은 시작하지 않는다.
/// 카드 내용 위에 겹치지 않도록 자기 줄을 차지한다
class _CardResizeHandle extends StatelessWidget {
  const _CardResizeHandle({required this.onDrag});

  /// 카드 좌표로 옮긴 세로 거리. 캔버스 확대와 상관없이 카드 높이에 그대로 더한다
  final ValueChanged<double> onDrag;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    label: context.tr('카드 높이 조절'),
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      // 누른 자리부터 센다. 손잡이가 손가락을 그대로 따라오고, 끌기로 인정되기 전 움직임도 높이에 들어간다
      dragStartBehavior: DragStartBehavior.down,
      onVerticalDragUpdate: (details) => onDrag(details.delta.dy),
      child: SizedBox(
        height: 16,
        child: Center(
          child: Container(
            width: 28,
            height: 3,
            decoration: BoxDecoration(
              color: Theme.of(context).dividerColor,
              borderRadius: BorderRadius.circular(2),
            ),
          ),
        ),
      ),
    ),
  );
}
