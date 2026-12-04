// Run this alternate entry point with a profile engine on a 60 Hz device.
// It mounts the production graph and delivers deterministic data at the desktop socket boundary.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui show KeyData, KeyEventType, PlatformDispatcher;
import 'dart:ui' show FramePhase, FrameTiming;

import 'package:flutter/foundation.dart' show debugPrintSynchronously;
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_command.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_socket_events.dart';
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/application/ai_sessions_controller.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/domain/session_graph.dart';
import 'package:kanvibe_mobile/src/features/ai_sessions/presentation/session_graph.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';
import 'package:kanvibe_mobile/src/features/pane_chat/domain/pane_chat.dart';

import '../test/support/fake_desktop.dart';

const device = DesktopConnection(
  host: 'fixture',
  port: 19746,
  token: 'synthetic',
);
const buildLabel = String.fromEnvironment(
  'GRAPH_BUILD',
  defaultValue: 'candidate',
);
int activeSeconds = const int.fromEnvironment(
  'GRAPH_ACTIVE_SECONDS',
  defaultValue: 60,
);
int retentionSeconds = const int.fromEnvironment(
  'GRAPH_RETENTION_SECONDS',
  defaultValue: 300,
);

class _Source extends FakeDesktopClient {
  final subscriptions = <String>{};
  final seq = List.filled(900, 0);
  _Source() {
    onPaneChatSubscription = (command) {
      final panes = (command.fields['panes']! as List).cast<Map>();
      subscriptions
        ..clear()
        ..addAll(panes.map((p) => p['paneId'] as String));
      return {
        'ok': true,
        'panes': [
          for (final p in panes)
            {
              'taskId': p['taskId'],
              'paneId': p['paneId'],
              'freshness': 'current',
            },
        ],
      };
    };
  }
  @override
  Future<Map<String, dynamic>> runCommand(
    DesktopConnection connection,
    DesktopCommand command, {
    Duration? timeout,
  }) async {
    if (command.name == 'set-pane-chat-subscription') {
      return onPaneChatSubscription!(command);
    }
    return super.runCommand(connection, command, timeout: timeout);
  }

  @override
  Future<PaneChatSnapshot> fetchPaneChat(
    DesktopConnection connection,
    PaneChatTarget target, {
    bool includeScreen = true,
  }) async {
    final i = int.parse(target.paneId.substring(1));
    return PaneChatSnapshot.fromJson({
      'taskId': target.taskId,
      'paneId': target.paneId,
      'provider': 'codex',
      'targetToken': 'launch-$i',
      'agentActivity': i.isEven ? 'working' : 'idle',
      'screen': 'command output ${seq[i]}',
      'transcript': {
        'status': 'available',
        'epoch': 's$i',
        'seq': seq[i],
        'messages': [],
      },
    });
  }
}

final tasks = [
  for (var t = 0; t < 90; t++)
    BoardTask(
      id: 't$t',
      title: 'Task $t',
      status: TaskStatus.progress,
      projectId: 'p${t ~/ 9}',
      projectName: 'Project ${t ~/ 9}',
    ),
];
final snapshot = SessionGraphSnapshot([
  for (var i = 0; i < 900; i++)
    SessionPaneBinding(tasks[i ~/ 10], '%$i', '@${i ~/ 2}', 'codex'),
]);

String driver = 'engine';
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final options = File(
    '${Directory.systemTemp.path}/session-graph-profile.json',
  );
  if (await options.exists()) {
    final config =
        jsonDecode(await options.readAsString()) as Map<String, dynamic>;
    driver = config['driver'] as String? ?? driver;
    activeSeconds = config['activeSeconds'] as int? ?? activeSeconds;
    retentionSeconds = config['retentionSeconds'] as int? ?? retentionSeconds;
  }
  final source = _Source();
  final container = ProviderContainer(
    overrides: [
      connectionStoreProvider.overrideWithValue(
        FakeConnectionStore(
          initial: const SavedConnections(
            connections: [device],
            activeId: 'fixture:19746',
          ),
        ),
      ),
      desktopClientProvider.overrideWithValue(source),
      sessionGraphProvider.overrideWith((_) => snapshot),
    ],
  );
  final open = ValueNotifier(true);
  final replay = _Replay(source, container, open);
  runApp(
    UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        theme: ThemeData.dark(),
        home: Scaffold(
          body: SafeArea(
            child: ValueListenableBuilder(
              valueListenable: open,
              builder: (_, value, _) => value
                  ? AgentSessionGraph(
                      tasks: tasks,
                      onOpenPane: (_, _, _) {},
                      onKeyboardNavigation: replay.measureNavigation,
                    )
                  : const SizedBox(),
            ),
          ),
        ),
      ),
    ),
  );
  replay.run();
}

class _Replay {
  _Replay(this.source, this.container, this.open);
  final _Source source;
  final ProviderContainer container;
  final ValueNotifier<bool> open;
  final frames = <int>[], inputs = <int>[], paintedInputs = <int>[];
  final builds = <int>[], rasters = <int>[], waits = <int>[];
  double maxCenterDx = 0, maxCenterDy = 0;
  FocusNode? targetFocus;
  final pending = <int, int>{};
  int gestureEpoch = 0, superseded = 0;
  int navigationKeys = 0, noOpKeys = 0, coalescedKeys = 0;
  int updates = 0, keys = 0, maxMounted = 0, maxSubscriptions = 0, samples = 0;
  final memory = <int>[];
  final clock = Stopwatch();

  void emit(Map<String, Object?> value) =>
      debugPrintSynchronously('KANVIBE_GRAPH ${jsonEncode(value)}');
  int? p(List<int> values, double quantile) {
    if (values.isEmpty) return null;
    final ordered = [...values]..sort();
    return ordered[(quantile * (ordered.length - 1)).ceil()];
  }

  void timings(List<FrameTiming> batch) {
    for (final frame in batch) {
      if (clock.isRunning && clock.elapsed.inSeconds < activeSeconds) {
        frames.add(frame.totalSpan.inMicroseconds);
        builds.add(frame.buildDuration.inMicroseconds);
        rasters.add(frame.rasterDuration.inMicroseconds);
        waits.add(frame.vsyncOverhead.inMicroseconds);
      }
      final start = pending.remove(frame.frameNumber);
      if (start != null) {
        final latency =
            frame.timestampInMicroseconds(FramePhase.rasterFinishWallTime) -
            start;
        if (latency >= 0) inputs.add(latency);
      }
    }
  }

  Iterable<Element> tree(Element e) sync* {
    yield e;
    final children = <Element>[];
    e.visitChildren(children.add);
    for (final c in children) {
      yield* tree(c);
    }
  }

  Iterable<Element> get elements => tree(WidgetsBinding.instance.rootElement!);
  FocusNode? graphFocus() {
    final viewport = elements
        .where((e) => e.widget is InteractiveViewer)
        .firstOrNull;
    if (viewport == null) return null;
    // Follow Flutter's actual focus ancestry. Debug labels are stripped in profile builds.
    final node = Focus.maybeOf(viewport, createDependency: false);
    return node?.onKeyEvent == null ? null : node;
  }

  void sendKey(LogicalKeyboardKey logical, PhysicalKeyboardKey physical) {
    final stamp = clock.elapsed;
    final dispatch = ui.PlatformDispatcher.instance.onKeyData!;
    for (final type in [ui.KeyEventType.down, ui.KeyEventType.up]) {
      dispatch(
        ui.KeyData(
          timeStamp: stamp,
          type: type,
          physical: physical.usbHidUsage,
          logical: logical.keyId,
          character: null,
          synthesized: true,
        ),
      );
    }
  }

  bool countKey(KeyEvent event) {
    if (event is KeyDownEvent && measuring) keys++;
    return false;
  }

  bool get measuring =>
      clock.isRunning && clock.elapsed.inSeconds < activeSeconds;

  void measureNavigation(Key card, bool changed, bool deferred) {
    if (!measuring) return;
    navigationKeys++;
    if (!changed) {
      noOpKeys++;
      return;
    }
    final input = navigationKeys - noOpKeys;
    final at = DateTime.now().microsecondsSinceEpoch;
    final epoch = gestureEpoch;
    final binding = SchedulerBinding.instance;

    void matchFrame(Duration _) {
      if (epoch != gestureEpoch) {
        superseded++;
        return;
      }
      if (input != navigationKeys - noOpKeys) {
        coalescedKeys++;
        return;
      }
      final node = elements.where((element) {
        final widget = element.widget;
        return widget is Semantics &&
            widget.properties.focused == true &&
            element.findAncestorWidgetOfExactType<Positioned>()?.key == card &&
            element.findAncestorWidgetOfExactType<InteractiveViewer>() != null;
      }).firstOrNull;
      final bounds = node?.renderObject;
      if (bounds is! RenderBox || !bounds.attached || !bounds.hasSize) return;
      final viewport =
          elements.firstWhere((e) => e.widget is InteractiveViewer).renderObject
              as RenderBox;
      final error =
          bounds.localToGlobal(bounds.size.center(Offset.zero)) -
          viewport.localToGlobal(viewport.size.center(Offset.zero));
      maxCenterDx = math.max(maxCenterDx, error.dx.abs());
      maxCenterDy = math.max(maxCenterDy, error.dy.abs());
      final frameNumber = ui.PlatformDispatcher.instance.frameData.frameNumber;
      if (frameNumber < 0) return;
      if (pending.containsKey(frameNumber)) {
        coalescedKeys++;
        return;
      }
      paintedInputs.add(DateTime.now().microsecondsSinceEpoch - at);
      pending[frameNumber] = at;
    }

    // Opening a collapsed branch selects the child after layout of the first frame.
    if (deferred) {
      binding.addPostFrameCallback(
        (_) => binding.addPostFrameCallback(matchFrame),
      );
    } else {
      binding.addPostFrameCallback(matchFrame);
    }
  }

  void sample() {
    maxMounted = math.max(
      maxMounted,
      elements
          .where((e) => e.widget is Positioned && e.widget.key != null)
          .length,
    );
    maxSubscriptions = math.max(maxSubscriptions, source.subscriptions.length);
    memory.add(ProcessInfo.currentRss);
    samples++;
  }

  void panZoom(int n) {
    gestureEpoch++;
    final viewer = elements
        .where((e) => e.widget is InteractiveViewer)
        .firstOrNull;
    if (viewer == null) return;
    final box = viewer.renderObject as RenderBox;
    final pos = box.localToGlobal(box.size.center(Offset.zero));
    final binding = GestureBinding.instance;
    final id = 5000 + n * 2;
    final d = n.isEven ? 1.0 : -1.0;
    for (final (p, offset) in [(id, -24.0), (id + 1, 24.0)]) {
      binding.handlePointerEvent(
        PointerDownEvent(pointer: p, position: pos + Offset(offset, 0)),
      );
    }
    for (final (p, offset) in [(id, -24.0), (id + 1, 24.0)]) {
      final shift = Offset(5 * d + offset * d * .12, 3 * d);
      binding.handlePointerEvent(
        PointerMoveEvent(
          pointer: p,
          position: pos + Offset(offset, 0) + shift,
          delta: shift,
        ),
      );
      binding.handlePointerEvent(
        PointerUpEvent(pointer: p, position: pos + Offset(offset, 0) + shift),
      );
    }
  }

  Future<void> run() async {
    final binding = SchedulerBinding.instance;
    binding.addTimingsCallback(timings);
    HardwareKeyboard.instance.addHandler(countKey);
    await Future<void>.delayed(const Duration(seconds: 3));
    targetFocus = graphFocus();
    targetFocus?.requestFocus();
    final socket = container.read(desktopSocketEventsProvider);
    final keysToSend = [
      (LogicalKeyboardKey.home, PhysicalKeyboardKey.home),
      (LogicalKeyboardKey.arrowRight, PhysicalKeyboardKey.arrowRight),
      (LogicalKeyboardKey.arrowRight, PhysicalKeyboardKey.arrowRight),
      (LogicalKeyboardKey.arrowDown, PhysicalKeyboardKey.arrowDown),
      (LogicalKeyboardKey.arrowDown, PhysicalKeyboardKey.arrowDown),
      (LogicalKeyboardKey.end, PhysicalKeyboardKey.end),
      (LogicalKeyboardKey.arrowUp, PhysicalKeyboardKey.arrowUp),
    ];
    emit({
      'phase': 'start',
      'build': buildLabel,
      'indexedNodes': 1000,
      'availableFeeds': 900,
      'keyboardTarget': targetFocus != null,
      'driver': driver,
      'configFile': File(
        '${Directory.systemTemp.path}/session-graph-profile.json',
      ).path,
      'activeSeconds': activeSeconds,
      'retentionSeconds': retentionSeconds,
      'rssBytes': ProcessInfo.currentRss,
    });
    clock.start();
    int tick = 0;
    final timer = Timer.periodic(const Duration(milliseconds: 50), (_) {
      final active = {
        for (final s in source.subscriptions.take(10))
          int.parse(s.substring(1)),
      };
      for (var i = 0; active.length < 10; i++) {
        active.add((10 * (tick ~/ 20) + i) % 900);
      }
      for (final i in active) {
        source.seq[i]++;
        socket.add(device.id, {
          'type': 'pane-chat-rows',
          'taskId': 't${i ~/ 10}',
          'paneId': '%$i',
          'epoch': 's$i',
          'rows': [
            {
              'seq': source.seq[i],
              'message': {
                'role': 'assistant',
                'fullText': 'updated sample ${source.seq[i]}',
              },
            },
          ],
        });
        if (measuring) updates++;
      }
      if (driver == 'engine' && tick % 4 == 0) {
        final k = keysToSend[(tick ~/ 4) % keysToSend.length];
        sendKey(k.$1, k.$2);
      }
      if (driver != 'output' && tick % 10 == 9) panZoom(tick ~/ 10);
      if (tick == 100) {
        emit({
          'phase': 'calibration',
          'focused': targetFocus?.hasPrimaryFocus,
          'painted': paintedInputs.length,
          'rastered': inputs.length,
        });
      }
      if (tick % 20 == 0) sample();
      tick++;
    });
    await Future<void>.delayed(Duration(seconds: activeSeconds));
    // FrameTiming reports are batched in profile builds. Let the last inputs drain.
    await Future<void>.delayed(const Duration(seconds: 1));
    final eligible = navigationKeys - noOpKeys;
    final inputP95 = p(inputs, .95);
    final frameP95 = p(frames, .95);
    final focusMeasured =
        inputP95 != null &&
        navigationKeys * 100 >= keys * 95 &&
        inputs.length * 100 >= eligible * 95;
    emit({
      'phase': 'active',
      'frames': frames.length,
      'buildP95us': p(builds, .95),
      'rasterP95us': p(rasters, .95),
      'vsyncOverheadP95us': p(waits, .95),
      'frameP95us': frameP95,
      'frameWithinBudget': frameP95 != null && frameP95 <= 16667,
      'frameP99us': p(frames, .99),
      'keys': keys,
      'navigationKeys': navigationKeys,
      'keysOutsideNavigation': keys - navigationKeys,
      'focusNoOpKeys': noOpKeys,
      'focusEligibleKeys': eligible,
      'focusCoalescedKeys': coalescedKeys,
      'focusUnmatchedKeys':
          eligible - superseded - coalescedKeys - inputs.length,
      'focusSamples': inputs.length,
      'paintedFocusSamples': paintedInputs.length,
      'inputToPaintP95us': p(paintedInputs, .95),
      'maxCenterDx': maxCenterDx,
      'maxCenterDy': maxCenterDy,
      'focusSupersededByGesture': superseded,
      'inputP95us': inputP95,
      'focusRasterWithinBudget': focusMeasured && inputP95 <= 100000,
      'focusCenteredWithinTolerance':
          focusMeasured && maxCenterDx <= 1 && maxCenterDy <= 1,
      'inputP99us': p(inputs, .99),
      'updates': updates,
      'maxMountedNodes': maxMounted,
      'maxSubscriptions': maxSubscriptions,
      'rssBytes': ProcessInfo.currentRss,
      'build': buildLabel,
    });
    memory.clear();
    await Future<void>.delayed(Duration(seconds: retentionSeconds));
    timer.cancel();
    clock.stop();
    sample();
    open.value = false;
    await Future<void>.delayed(const Duration(seconds: 1));
    final firstClose = source.subscriptions.length;
    open.value = true;
    await Future<void>.delayed(const Duration(seconds: 1));
    final reopened = source.subscriptions.length;
    open.value = false;
    await Future<void>.delayed(const Duration(seconds: 1));
    emit({
      'phase': 'retention',
      'build': buildLabel,
      'samples': memory.length,
      'rssFirstBytes': memory.first,
      'rssLastBytes': memory.last,
      'rssMinBytes': memory.reduce(math.min),
      'rssMaxBytes': memory.reduce(math.max),
      'updates': updates,
      'closedSubscriptions': firstClose,
      'reopenedSubscriptions': reopened,
      'finalSubscriptions': source.subscriptions.length,
    });
    for (var i = 0; i < memory.length; i += 40) {
      emit({
        'phase': 'rss-samples',
        'build': buildLabel,
        'offset': i,
        'bytes': memory.skip(i).take(40).toList(),
      });
    }
    HardwareKeyboard.instance.removeHandler(countKey);
    binding.removeTimingsCallback(timings);
  }
}
