import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/network/desktop_command.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/network/desktop_socket_events.dart';
import '../../../common/providers.dart';

/// 데스크탑이 채팅 탭 변화를 밀어 주는 구독을 한곳에서 관리한다
final chatTabSubscriptionsProvider = Provider<ChatTabSubscriptions>((ref) {
  final subscriptions = ChatTabSubscriptions(ref);
  ref.onDispose(subscriptions.dispose);
  return subscriptions;
});

/// 작업 하나의 채팅 탭 변화를 받으려는 쪽이 등록하는 내용
class ChatTabChangeListener {
  ChatTabChangeListener({
    required this.taskId,
    required this.onChanged,
    required this.onLiveChanged,
  });

  final String taskId;

  /// 그 작업의 탭이 생기거나 닫혔거나, 대화가 자랐다
  final void Function() onChanged;

  /// push가 살아 있는지가 바뀌면 불린다. 살아 있지 않은 동안에는 등록한 쪽이 주기적으로 다시 읽는다
  final void Function(bool isLive) onLiveChanged;
}

/// 화면에 열린 작업 전체를 데스크탑에 통째로 알리고, 받은 `chat-tabs-changed`를 작업별로 나눠 준다.
///
/// pane 채팅 구독과 같이 데스크탑은 놓친 변화를 다시 보내지 않는다. 그래서 소켓이 다시 붙을 때마다 구독을 다시 보내고,
/// 다시 살아난 쪽은 한 번 새로 읽는다.
class ChatTabSubscriptions {
  ChatTabSubscriptions(this._ref) {
    _events = _ref.read(desktopSocketEventsProvider).stream.listen(_receive);
  }

  final Ref _ref;
  late final StreamSubscription<DesktopSocketEvent> _events;
  final _listeners = <ChatTabChangeListener>[];
  bool _isLive = false;
  bool _isSyncScheduled = false;
  int _syncGeneration = 0;
  bool _isDisposed = false;

  bool get isLive => _isLive;

  void add(ChatTabChangeListener listener) {
    final isNewTask = _listeners.every(
      (entry) => entry.taskId != listener.taskId,
    );
    _listeners.add(listener);
    if (isNewTask) _scheduleSync();
  }

  void remove(ChatTabChangeListener listener) {
    if (!_listeners.remove(listener)) return;
    final isLastOfTask = _listeners.every(
      (entry) => entry.taskId != listener.taskId,
    );
    if (isLastOfTask) _scheduleSync();
  }

  void dispose() {
    _isDisposed = true;
    unawaited(_events.cancel());
  }

  DesktopConnection? get _activeConnection =>
      _ref.read(connectionControllerProvider).value?.activeConnection;

  void _receive(DesktopSocketEvent received) {
    if (_isDisposed || received.connectionId != _activeConnection?.id) return;
    final event = received.event;
    switch (event['type']) {
      case 'connected':
        _scheduleSync();
      case 'disconnected':
        _syncGeneration++;
        _changeLive(false);
      case 'chat-tabs-changed':
        final taskId = event['taskId']?.toString();
        for (final listener in List.of(_listeners)) {
          if (listener.taskId == taskId) listener.onChanged();
        }
    }
  }

  void _changeLive(bool isLive) {
    if (_isLive == isLive) return;
    _isLive = isLive;
    for (final listener in List.of(_listeners)) {
      listener.onLiveChanged(isLive);
    }
  }

  // 한 프레임에 여러 화면이 등록·해제돼도 구독 명령은 한 번만 보낸다
  void _scheduleSync() {
    if (_isSyncScheduled || _isDisposed) return;
    _isSyncScheduled = true;
    scheduleMicrotask(() {
      _isSyncScheduled = false;
      if (!_isDisposed) unawaited(_sync());
    });
  }

  Future<void> _sync() async {
    final generation = ++_syncGeneration;
    final taskIds = {for (final listener in _listeners) listener.taskId};
    try {
      final connections = await _ref.read(connectionControllerProvider.future);
      final connection = connections.activeConnection;
      if (_isDisposed || generation != _syncGeneration || connection == null) {
        return;
      }
      await _ref
          .read(desktopClientProvider)
          .runCommand(
            connection,
            DesktopCommand.setChatTabSubscription(taskIds.toList()),
          );
    } catch (_) {
      // 구독을 모르는 데스크탑이거나 소켓이 없는 동안에는 등록한 쪽이 주기 조회로 돌아간다
      if (!_isDisposed && generation == _syncGeneration) _changeLive(false);
      return;
    }
    if (_isDisposed || generation != _syncGeneration) return;
    final wasLive = _isLive;
    _changeLive(taskIds.isNotEmpty);
    // 다시 붙었으면 끊긴 동안 놓친 변화를 한 번 새로 읽는다
    if (!wasLive && _isLive) {
      for (final listener in List.of(_listeners)) {
        listener.onChanged();
      }
    }
  }
}
