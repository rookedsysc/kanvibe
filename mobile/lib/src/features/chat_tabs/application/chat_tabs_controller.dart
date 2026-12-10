import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/network/desktop_client.dart';
import '../../../common/network/desktop_command.dart';
import '../../../common/network/desktop_connection.dart';
import '../../../common/providers.dart';
import '../data/chat_tabs_repository.dart';
import '../domain/chat_tab.dart';
import 'chat_tab_subscriptions.dart';

final chatTabsRepositoryProvider = Provider<ChatTabsRepository>(
  (ref) => ChatTabsRepository(ref.watch(desktopClientProvider)),
);

/// 작업 하나의 채팅 탭 줄. 데스크탑 작업 상세와 같은 탭을 보인다
final chatTabsProvider = AsyncNotifierProvider.autoDispose
    .family<ChatTabsController, ChatTabList, String>(
      ChatTabsController.new,
      retry: (_, _) => null,
    );

/// 데스크탑이 연결돼 있으면 그 연결을, 아니면 끊겼다는 예외를 돌려준다
Future<DesktopConnection> _readActiveConnection(Ref ref) async {
  final connection = (await ref.watch(connectionControllerProvider.future))
      .activeConnection;
  if (connection == null) throw const DesktopDisconnectedException();
  return connection;
}

/// 짧은 사이에 몰려온 변화 알림을 한 번의 조회로 묶는다. 조회 중에 또 오면 끝난 뒤 한 번 더 읽는다
class _CoalescedRefresh {
  _CoalescedRefresh(this.minimumGap, this.read);

  final Duration minimumGap;
  final Future<void> Function() read;
  Timer? _timer;
  bool _isReading = false;
  bool _isPending = false;
  DateTime _lastStartedAt = DateTime.fromMillisecondsSinceEpoch(0);

  void request() {
    if (_isReading) {
      _isPending = true;
      return;
    }
    if (_timer?.isActive ?? false) return;
    final elapsed = DateTime.now().difference(_lastStartedAt);
    final wait = elapsed >= minimumGap ? Duration.zero : minimumGap - elapsed;
    _timer = Timer(wait, () => unawaited(_run()));
  }

  Future<void> _run() async {
    _isReading = true;
    _isPending = false;
    _lastStartedAt = DateTime.now();
    try {
      await read();
    } finally {
      _isReading = false;
      if (_isPending) request();
    }
  }

  void cancel() {
    _timer?.cancel();
    _isPending = false;
  }
}

class ChatTabsController extends AsyncNotifier<ChatTabList> {
  ChatTabsController(this.taskId);
  final String taskId;

  /// push가 없을 때 탭 줄을 다시 읽는 간격. 다른 기기에서 열고 닫은 탭이 이 안에 보인다
  static const _pollInterval = Duration(seconds: 5);
  static const _refreshGap = Duration(seconds: 1);

  Timer? _pollTimer;
  ChatTabChangeListener? _listener;
  late _CoalescedRefresh _refresh;
  int _generation = 0;

  @override
  Future<ChatTabList> build() async {
    final generation = ++_generation;
    _pollTimer?.cancel();
    _refresh = _CoalescedRefresh(_refreshGap, refresh);
    final subscriptions = ref.read(chatTabSubscriptionsProvider);
    ref.onDispose(() {
      _generation++;
      _pollTimer?.cancel();
      _refresh.cancel();
      final listener = _listener;
      if (listener != null) subscriptions.remove(listener);
    });
    final connection = await _readActiveConnection(ref);
    final ChatTabList list;
    try {
      list = await ref
          .read(chatTabsRepositoryProvider)
          .fetchTabs(connection, taskId);
    } on DesktopRequestException catch (error) {
      // 채팅 탭을 모르는 데스크탑은 경로가 없어 404로 답한다. 이때는 탭 줄을 숨기고 다시 묻지 않는다
      if (error.statusCode == 404) return const ChatTabList.unsupported();
      rethrow;
    } on FormatException {
      return const ChatTabList.unsupported();
    }
    if (ref.mounted && generation == _generation) {
      final listener = ChatTabChangeListener(
        taskId: taskId,
        onChanged: _refresh.request,
        onLiveChanged: (_) => _schedulePoll(),
      );
      _listener = listener;
      subscriptions.add(listener);
      _schedulePoll();
    }
    return list;
  }

  void _schedulePoll() {
    _pollTimer?.cancel();
    if (!ref.mounted || ref.read(chatTabSubscriptionsProvider).isLive) return;
    _pollTimer = Timer(_pollInterval, () => _refresh.request());
  }

  Future<void> refresh() async {
    final generation = _generation;
    final previous = state.value;
    if (previous == null || !previous.isSupported) return;
    try {
      final connection = await _readActiveConnection(ref);
      final list = await ref
          .read(chatTabsRepositoryProvider)
          .fetchTabs(connection, taskId);
      if (ref.mounted && generation == _generation) state = AsyncData(list);
    } catch (_) {
      // 잠깐 끊긴 동안에는 가진 탭 줄을 그대로 보이고 다음 조회에서 다시 맞춘다
    } finally {
      if (ref.mounted && generation == _generation) _schedulePoll();
    }
  }

  /// 새 채팅 탭을 탭 줄 맨 뒤에 만든다. CLI는 마지막으로 쓴 CLI다
  Future<ChatTab> create() async {
    final connection = await _readActiveConnection(ref);
    final tab = await ref
        .read(chatTabsRepositoryProvider)
        .createTab(connection, taskId);
    _insertOrReplace(tab);
    return tab;
  }

  /// 첫 메시지 전에만 바꿀 수 있다. 대화를 시작한 탭이면 데스크탑이 이유를 담아 거절한다
  Future<void> setProvider(String tabId, ChatTabProvider provider) async {
    final connection = await _readActiveConnection(ref);
    await ref.read(chatTabsRepositoryProvider).setProvider(connection, (
      taskId: taskId,
      tabId: tabId,
    ), provider);
    if (!ref.mounted) return;
    final previous = state.value;
    if (previous != null) {
      state = AsyncData(
        ChatTabList(
          tabs: [
            for (final tab in previous.tabs)
              tab.id == tabId
                  ? ChatTab(
                      id: tab.id,
                      taskId: tab.taskId,
                      provider: provider,
                      title: tab.title,
                      conversationId: tab.conversationId,
                      isWorking: tab.isWorking,
                    )
                  : tab,
          ],
          defaultProvider: previous.defaultProvider,
        ),
      );
    }
    _refresh.request();
  }

  /// CLI를 멈추고 탭을 지운다. 대화 기록은 CLI의 기록 파일에 남는다
  Future<void> close(String tabId) async {
    final connection = await _readActiveConnection(ref);
    await ref.read(chatTabsRepositoryProvider).closeTab(connection, (
      taskId: taskId,
      tabId: tabId,
    ));
    if (!ref.mounted) return;
    final previous = state.value;
    if (previous != null) {
      state = AsyncData(
        ChatTabList(
          tabs: [
            for (final tab in previous.tabs)
              if (tab.id != tabId) tab,
          ],
          defaultProvider: previous.defaultProvider,
        ),
      );
    }
  }

  void _insertOrReplace(ChatTab created) {
    if (!ref.mounted) return;
    final previous = state.value;
    if (previous == null) return;
    state = AsyncData(
      ChatTabList(
        tabs: [
          for (final tab in previous.tabs)
            if (tab.id != created.id) tab,
          created,
        ],
        defaultProvider: previous.defaultProvider,
      ),
    );
  }
}

/// 채팅 탭 하나의 대화
final chatTabChatProvider = AsyncNotifierProvider.autoDispose
    .family<ChatTabChatController, ChatTabChatState, ChatTabTarget>(
      ChatTabChatController.new,
      retry: (_, _) => null,
    );

class ChatTabChatState {
  const ChatTabChatState({
    required this.snapshot,
    this.pendingPrompt,
    this.isActing = false,
    this.actionError,
    this.readError,
  });

  final ChatTabSnapshot snapshot;

  /// 보냈지만 아직 대화에 나타나지 않은 메시지. 화면은 기다리지 않고 이것부터 그린다
  final String? pendingPrompt;
  final bool isActing;
  final String? actionError;
  final String? readError;

  /// 응답을 만드는 동안에는 보내지 않는다(데스크탑 채팅 탭과 같다)
  bool get canSend => !isActing && !snapshot.isWorking && pendingPrompt == null;

  ChatTabChatState copyWith({
    ChatTabSnapshot? snapshot,
    String? Function()? pendingPrompt,
    bool? isActing,
    String? Function()? actionError,
    String? Function()? readError,
  }) => ChatTabChatState(
    snapshot: snapshot ?? this.snapshot,
    pendingPrompt: pendingPrompt == null ? this.pendingPrompt : pendingPrompt(),
    isActing: isActing ?? this.isActing,
    actionError: actionError == null ? this.actionError : actionError(),
    readError: readError == null ? this.readError : readError(),
  );
}

class ChatTabChatController extends AsyncNotifier<ChatTabChatState> {
  ChatTabChatController(this.target);
  final ChatTabTarget target;

  static const _idlePollInterval = Duration(seconds: 3);

  /// 응답이 오가는 동안 push가 없으면 더 자주 확인해 새 답변이 늦게 보이지 않게 한다
  static const _workingPollInterval = Duration(milliseconds: 700);
  static const _refreshGap = Duration(milliseconds: 250);

  /// push가 살아 있어도 답을 기다리는 동안에는 이 간격으로 한 번씩 확인한다. 끝났다는 push를 놓쳐도 작업 중에 머물지 않는다
  static const _livePushFallbackInterval = Duration(seconds: 5);

  Timer? _pollTimer;
  ChatTabChangeListener? _listener;
  late _CoalescedRefresh _refresh;
  int _generation = 0;

  @override
  Future<ChatTabChatState> build() async {
    final generation = ++_generation;
    _pollTimer?.cancel();
    _refresh = _CoalescedRefresh(_refreshGap, refresh);
    final subscriptions = ref.read(chatTabSubscriptionsProvider);
    ref.onDispose(() {
      _generation++;
      _pollTimer?.cancel();
      _refresh.cancel();
      final listener = _listener;
      if (listener != null) subscriptions.remove(listener);
    });
    final connection = await _readActiveConnection(ref);
    final snapshot = await ref
        .read(chatTabsRepositoryProvider)
        .fetchChat(connection, target);
    if (ref.mounted && generation == _generation) {
      final listener = ChatTabChangeListener(
        taskId: target.taskId,
        onChanged: _refresh.request,
        onLiveChanged: (_) => _schedulePoll(),
      );
      _listener = listener;
      subscriptions.add(listener);
      _schedulePoll(isWorking: snapshot.isWorking);
    }
    return ChatTabChatState(snapshot: snapshot);
  }

  void _schedulePoll({bool? isWorking}) {
    _pollTimer?.cancel();
    if (!ref.mounted) return;
    final working = isWorking ?? state.value?.snapshot.isWorking ?? false;
    final isLive = ref.read(chatTabSubscriptionsProvider).isLive;
    if (isLive && !working) return;
    _pollTimer = Timer(switch ((isLive, working)) {
      (true, _) => _livePushFallbackInterval,
      (false, true) => _workingPollInterval,
      (false, false) => _idlePollInterval,
    }, _refresh.request);
  }

  Future<void> refresh() async {
    final generation = _generation;
    if (state.value == null) return;
    try {
      final connection = await _readActiveConnection(ref);
      final snapshot = await ref
          .read(chatTabsRepositoryProvider)
          .fetchChat(connection, target);
      final current = state.value;
      if (!ref.mounted || generation != _generation || current == null) return;
      state = AsyncData(
        current.copyWith(
          snapshot: snapshot,
          pendingPrompt: () => _isRecorded(current.pendingPrompt, snapshot)
              ? null
              : current.pendingPrompt,
          readError: () => null,
        ),
      );
    } catch (_) {
      final current = state.value;
      if (!ref.mounted || generation != _generation || current == null) return;
      state = AsyncData(
        current.copyWith(readError: () => '채팅 상태를 불러오지 못했습니다. 다시 확인해 주세요.'),
      );
    } finally {
      if (ref.mounted && generation == _generation) _schedulePoll();
    }
  }

  /// 보낸 메시지가 대화에 나타났는지. 최신 사용자 메시지가 보낸 글과 같으면 나타난 것이다
  bool _isRecorded(String? pending, ChatTabSnapshot snapshot) {
    if (pending == null) return true;
    final latestUser = snapshot.messages
        .where((message) => message.role == 'user')
        .firstOrNull;
    return latestUser?.text.trim() == pending.trim();
  }

  Future<bool> send(String text) async {
    final current = state.value;
    final trimmed = text.trim();
    if (current == null || !current.canSend || trimmed.isEmpty) return false;
    state = AsyncData(
      current.copyWith(
        isActing: true,
        pendingPrompt: () => text,
        actionError: () => null,
      ),
    );
    final isSent = await _act(
      (repository, connection) =>
          repository.sendPrompt(connection, target, text),
      failureMessage: '메시지를 보내지 못했습니다. 다시 시도해 주세요.',
    );
    // 데스크탑은 받은 메시지를 곧바로 대화에 넣으므로, 답이 온 뒤에는 대기 표시를 거둔다
    if (!ref.mounted) return isSent;
    final settled = state.value;
    if (settled != null) {
      state = AsyncData(settled.copyWith(pendingPrompt: () => null));
    }
    return isSent;
  }

  Future<bool> interrupt() => _act(
    (repository, connection) => repository.interrupt(connection, target),
    failureMessage: '응답을 멈추지 못했습니다. 다시 시도해 주세요.',
  );

  Future<bool> answerApproval({required bool isAllowed}) async {
    final approval = state.value?.snapshot.approval;
    if (approval == null) return false;
    return _act(
      (repository, connection) => repository.answerApproval(
        connection,
        target,
        approval.id,
        isAllowed: isAllowed,
      ),
      failureMessage: '허용 요청에 답하지 못했습니다. 다시 시도해 주세요.',
    );
  }

  Future<bool> _act(
    Future<void> Function(
      ChatTabsRepository repository,
      DesktopConnection connection,
    )
    action, {
    required String failureMessage,
  }) async {
    final generation = _generation;
    final current = state.value;
    if (current == null) return false;
    if (!current.isActing) {
      state = AsyncData(
        current.copyWith(isActing: true, actionError: () => null),
      );
    }
    var isDone = false;
    String? error;
    try {
      final connection = await _readActiveConnection(ref);
      await action(ref.read(chatTabsRepositoryProvider), connection);
      isDone = true;
    } on DesktopRequestException catch (failure) {
      error = failure.message ?? failureMessage;
    } catch (_) {
      error = failureMessage;
    }
    if (!ref.mounted || generation != _generation) return isDone;
    final after = state.value;
    if (after != null) {
      state = AsyncData(
        after.copyWith(isActing: false, actionError: () => error),
      );
    }
    if (isDone) await refresh();
    return isDone;
  }
}
