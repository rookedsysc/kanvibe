import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show setEquals;
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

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
    super.key,
  });
  final List<BoardTask> tasks;
  final OpenSessionPane onOpenPane;
  final bool showSummary;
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
    this.child,
    this.childProvider,
    this.parent,
  });
  final _NodeId id;
  final String title;
  final IconData icon;
  final String? projectIcon;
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

class _AgentSessionGraphState extends ConsumerState<AgentSessionGraph> {
  final _camera = TransformationController();
  bool _initialCameraSet = false;
  PaneChatAgentActivity? _filter;
  Size _view = Size.zero;
  Size _extent = Size.zero;

  void _zoom(double? factor) {
    if (_view.isEmpty || _extent.isEmpty) return;
    final previous = _camera.value;
    final current = previous.getMaxScaleOnAxis();
    final scale = factor == null
        ? math
              .min(_view.width / _extent.width, _view.height / _extent.height)
              .clamp(.25, 2.5)
        : (current * factor).clamp(.25, 2.5);
    final center = _view.center(Offset.zero);
    final world = factor == null
        ? _extent.center(Offset.zero)
        : _camera.toScene(center);
    _camera.value = Matrix4.translationValues(
      center.dx - world.dx * scale,
      center.dy - world.dy * scale,
      0,
    )..scaleByDouble(scale, scale, 1, 1);
  }

  final _collapsed = <_NodeId>{};
  final _trees = <_BindingKey, _ChildTree>{};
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
        setState(() => _paneStates.addAll(states));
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
      if (!mounted || !_visibleKeys.contains(binding.key)) return;
      final status = _stateFor(binding, snapshot);
      if (_trees[binding.key] == tree && _paneStates[binding.key] == status) {
        return;
      }
      setState(() {
        _trees[binding.key] = tree;
        _paneStates[binding.key] = status;
      });
    });
  }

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
    final roots = _buildForest(
      matching(_filter),
      ref.watch(sessionSortProvider).value ?? const [],
      _paneStates,
    );
    if (roots.isEmpty) _visibleKeys = {};
    final content = AiPolling(
      interval: const Duration(seconds: 5),
      onRefresh: () {
        unawaited(_readPaneStates(connection, bindings));
        if (!ref.read(sessionGraphProvider).isLoading) {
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
                  child: ListView(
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
                        : Text(
                            graph.hasError
                                ? context.tr('불러오지 못했습니다.')
                                : context.tr('실행 중인 AI 세션이 없습니다.'),
                          ),
                  )
                : LayoutBuilder(
                    builder: (context, constraints) {
                      final nodes = <_GraphNode>[];
                      final widths = [
                        (.14 * constraints.maxWidth).clamp(130.0, 180.0),
                        (.2 * constraints.maxWidth).clamp(168.0, 240.0),
                        (.29 * constraints.maxWidth).clamp(244.0, 350.0),
                        (.24 * constraints.maxWidth).clamp(218.0, 300.0),
                      ];
                      final gap = (.026 * constraints.maxWidth).clamp(
                        20.0,
                        34.0,
                      );
                      var extent = Offset.zero;
                      double layout(
                        _GraphNode node,
                        double x,
                        double y,
                        int depth,
                      ) {
                        final width = widths[math.min(3, depth)];
                        final height = node.heightFor(width);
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
                      if (!_initialCameraSet) {
                        _initialCameraSet = true;
                        if (constraints.maxWidth <= 640) {
                          final firstPane = nodes
                              .where((node) => node.pane != null)
                              .firstOrNull;
                          if (firstPane != null) {
                            WidgetsBinding.instance.addPostFrameCallback((_) {
                              if (mounted && _camera.value.isIdentity()) {
                                _camera.value = Matrix4.translationValues(
                                  12 - firstPane.box.left,
                                  0,
                                  0,
                                );
                              }
                            });
                          }
                        }
                      }
                      _view = constraints.biggest;
                      _extent = Size(extent.dx + 12, extent.dy + 12);
                      final viewer = InteractiveViewer.builder(
                        transformationController: _camera,
                        minScale: .25,
                        maxScale: 2.5,
                        boundaryMargin: const EdgeInsets.all(double.infinity),
                        builder: (context, viewport) {
                          final seen = Rect.fromLTRB(
                            viewport.point0.x,
                            viewport.point0.y,
                            viewport.point2.x,
                            viewport.point2.y,
                          ).inflate(60);
                          _visibleKeys = {
                            for (final node in nodes)
                              if (node.pane case final pane?
                                  when node.box.overlaps(seen))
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
                                Positioned.fill(
                                  child: CustomPaint(
                                    painter: _Wires(
                                      nodes,
                                      seen,
                                      Theme.of(context).dividerColor,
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
                                for (final node in nodes)
                                  if (node.box.overlaps(seen))
                                    Positioned.fromRect(
                                      key: ValueKey(node.id),
                                      rect: node.box,
                                      child: Material(
                                        color: Theme.of(context)
                                            .colorScheme
                                            .surface,
                                        shape: RoundedRectangleBorder(
                                          borderRadius: BorderRadius.circular(
                                            6,
                                          ),
                                          side: BorderSide(
                                            color: Theme.of(context)
                                                .dividerColor,
                                          ),
                                        ),
                                        clipBehavior: Clip.antiAlias,
                                        child: Column(
                                          crossAxisAlignment:
                                              CrossAxisAlignment.stretch,
                                          children: [
                                            if (node.pane == null)
                                              InkWell(
                                                onTap: node.children.isEmpty
                                                    ? null
                                                    : () => setState(() {
                                                        if (!_collapsed.remove(
                                                          node.id,
                                                        )) {
                                                          _collapsed.add(
                                                            node.id,
                                                          );
                                                        }
                                                      }),
                                                child: Padding(
                                                  padding: const EdgeInsets.all(
                                                    8,
                                                  ),
                                                  child: Row(
                                                    children: [
                                                      if (node.id.$1 ==
                                                          'project')
                                                        TaskProjectIcon(
                                                          dataUrl:
                                                              node.projectIcon,
                                                        )
                                                      else if (node
                                                              .childProvider
                                                          case final provider?)
                                                        _ProviderIcon(
                                                          provider: provider,
                                                        )
                                                      else
                                                        Icon(
                                                          node.icon,
                                                          size: 16,
                                                        ),
                                                      const SizedBox(width: 5),
                                                      Expanded(
                                                        child: Text(
                                                          node.title,
                                                          maxLines: 2,
                                                          overflow: TextOverflow
                                                              .ellipsis,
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
                                                                    )
                                                                    .colorScheme
                                                                    .onSurfaceVariant,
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
                                            if (node.pane case final pane?)
                                              Expanded(
                                                child: _PanePreview(
                                                  binding: pane,
                                                  childrenCount:
                                                      node.children.length,
                                                  collapsed: _collapsed
                                                      .contains(node.id),
                                                  onToggle: () => setState(() {
                                                    if (!_collapsed.remove(
                                                      node.id,
                                                    )) {
                                                      _collapsed.add(node.id);
                                                    }
                                                  }),
                                                  onOpen: widget.onOpenPane,
                                                  onTree: (tree, snapshot) =>
                                                      _receiveTree(
                                                        pane,
                                                        tree,
                                                        snapshot,
                                                      ),
                                                ),
                                              ),
                                            if (node.child case final child?)
                                              Expanded(
                                                child: ListView(
                                                  padding:
                                                      const EdgeInsets.symmetric(
                                                        horizontal: 8,
                                                      ),
                                                  children: [
                                                    if (child.preview.isEmpty)
                                                      Text(
                                                        context.tr(
                                                          '출력을 확인할 수 없습니다.',
                                                        ),
                                                        style: Theme.of(context)
                                                            .textTheme
                                                            .labelSmall,
                                                      ),
                                                    for (final row
                                                        in child.preview)
                                                      GraphMessagePreview(row),
                                                  ],
                                                ),
                                              ),
                                            if (node.child case final child?)
                                              Padding(
                                                padding:
                                                    const EdgeInsets.fromLTRB(
                                                      8,
                                                      0,
                                                      8,
                                                      6,
                                                    ),
                                                child: Row(
                                                  children: [
                                                    Expanded(
                                                      child: Text(
                                                        [
                                                          child.agentType,
                                                          child.skill,
                                                        ].nonNulls.join(' · '),
                                                        maxLines: 1,
                                                        overflow: TextOverflow
                                                            .ellipsis,
                                                        style: Theme.of(context)
                                                            .textTheme
                                                            .labelSmall,
                                                      ),
                                                    ),
                                                    if ((child.endedAt ??
                                                                child.startedAt)
                                                            ?.toLocal()
                                                        case final time?)
                                                      Flexible(
                                                        flex: 2,
                                                        child: Text(
                                                          '${MaterialLocalizations.of(context).formatShortMonthDay(time)}  ${MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(time))}',
                                                          maxLines: 1,
                                                          overflow: TextOverflow
                                                              .ellipsis,
                                                          style:
                                                              Theme.of(context)
                                                                  .textTheme
                                                                  .labelSmall,
                                                        ),
                                                      ),
                                                  ],
                                                ),
                                              ),
                                          ],
                                        ),
                                      ),
                                    ),
                              ],
                            ),
                          );
                        },
                      );
                      return SessionGrid(camera: _camera, child: viewer);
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
                  onPressed: () => _zoom(.8),
                ),
                ListenableBuilder(
                  listenable: _camera,
                  builder: (_, _) => Text(
                    '${(_camera.value.getMaxScaleOnAxis() * 100).round()}%',
                  ),
                ),
                IconButton(
                  tooltip: context.tr('확대'),
                  icon: const Icon(Icons.add, size: 18),
                  onPressed: () => _zoom(1.25),
                ),
                IconButton(
                  tooltip: context.tr('그래프 맞춤'),
                  icon: const Icon(Icons.fit_screen_outlined, size: 18),
                  onPressed: () => _zoom(null),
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
  _Wires(this.nodes, this.viewport, this.color);
  final List<_GraphNode> nodes;
  final Rect viewport;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final pen = Paint()
      ..color = color
      ..strokeWidth = 1
      ..style = PaintingStyle.stroke;
    for (final node in nodes) {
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
      old.nodes != nodes || old.viewport != viewport || old.color != color;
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
    if (verified != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (context.mounted) {
          ref.read(paneChatProvider(target).notifier).setWantsScreen(true);
        }
      });
    }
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
    final fullScreen = verified?.screen.trimRight() ?? '';
    final screen = fullScreen.substring(math.max(0, fullScreen.length - 1024));
    final messages = verified?.transcript.messages.take(3).toList().reversed;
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
                  : () async {
                      final connection = ref
                          .read(connectionControllerProvider)
                          .value
                          ?.activeConnection;
                      if (connection == null) return;
                      try {
                        final fresh = await ref
                            .read(desktopClientProvider)
                            .fetchPaneChat(
                              connection,
                              target,
                              includeScreen: false,
                            );
                        if (!context.mounted) return;
                        final active = ref
                            .read(connectionControllerProvider)
                            .value
                            ?.activeConnection;
                        if (active?.id == connection.id &&
                            active?.token == connection.token &&
                            fresh.targetToken == verified!.targetToken &&
                            fresh.paneId == binding.paneId &&
                            fresh.provider == binding.provider) {
                          onOpen(
                            binding.task,
                            binding.windowId,
                            binding.paneId,
                          );
                          return;
                        }
                      } on DesktopRequestException {
                        if (!context.mounted) return;
                      }
                      ScaffoldMessenger.maybeOf(context)?.showSnackBar(
                        SnackBar(
                          content: Text(context.tr('해당 터미널 탭을 찾지 못했습니다.')),
                        ),
                      );
                    },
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
            child: ListView(
              padding: const EdgeInsets.symmetric(vertical: 5),
              children: [
                for (final message in messages ?? const <ChatMessage>[])
                  GraphMessagePreview(message),
                GraphTerminalPreview(
                  screen
                      .split('\n')
                      .reversed
                      .take(5)
                      .toList()
                      .reversed
                      .join('\n'),
                ),
              ],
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
