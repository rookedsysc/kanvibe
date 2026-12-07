import 'sync_review_screen.dart';
import '../../board/presentation/widgets/mobile_shell_theme.dart';
import '../../../common/l10n/app_localizations.dart';

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'notification_settings_screen.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/providers.dart';
import '../../task_detail/presentation/task_detail_screen.dart';
import '../application/notification_inbox_controller.dart';
import '../application/background_sync_controller.dart';
import '../application/notification_navigation_controller.dart';
import '../domain/inbox_notification.dart';
import 'background_sync_card.dart';

const _notificationButtonConstraints = BoxConstraints(
  minWidth: AppSizes.minTouchTarget,
  minHeight: AppSizes.minTouchTarget,
);

/// iOS 시트처럼 아래에서 올라오며 뒤 화면을 줄여 밀어낸다. 목록 맨 위에서 아래로 끌면 시트가 닫힌다.
/// `showCupertinoSheet`는 손잡이 설정을 시트에 넘기지 않아(Flutter 3.47.2) 같은 방식으로 루트 내비게이터에 직접 띄운다
Future<void> showNotificationCenter(BuildContext context) =>
    Navigator.of(context, rootNavigator: true).push(
      CupertinoSheetRoute<void>(
        showDragHandle: true,
        scrollableBuilder: (_, scrollController) => ScaffoldMessenger(
          child: NotificationCenterScreen(
            compact: true,
            scrollController: scrollController,
          ),
        ),
      ),
    );

class NotificationCenterButton extends ConsumerWidget {
  const NotificationCenterButton({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final unread = ref.watch(
      notificationInboxProvider.select(
        (value) => value.value?.unreadCount ?? 0,
      ),
    );
    final connection = ref.watch(
      connectionControllerProvider.select(
        (value) => value.value?.activeConnection,
      ),
    );
    final syncRunning = ref.watch(
      backgroundSyncProvider.select((value) {
        final snapshot = value.value;
        return snapshot?.belongsTo(connection) == true &&
            (snapshot!.isStarting || snapshot.status.isRunning);
      }),
    );
    return Semantics(
      identifier: 'notification-center',
      value: [
        if (unread > 0) context.tr('읽지 않은 알림 {count}개', {'count': unread}),
        if (syncRunning) context.tr('백그라운드 동기화 진행 중'),
      ].join(', '),
      child: IconButton(
        constraints: _notificationButtonConstraints,
        onPressed: () => showNotificationCenter(context),
        tooltip: context.tr('알림'),
        icon: Badge(
          isLabelVisible: unread > 0 || syncRunning,
          backgroundColor: context.shellAccent,
          smallSize: 5,
          child: Icon(Icons.notifications_outlined),
        ),
      ),
    );
  }
}

class NotificationCenterScreen extends ConsumerStatefulWidget {
  const NotificationCenterScreen({
    super.key,
    this.compact = false,
    this.scrollController,
  });
  final bool compact;

  /// 시트가 넘겨주는 컨트롤러. 목록이 맨 위일 때 아래로 끄는 동작을 시트 닫기로 잇는다
  final ScrollController? scrollController;

  @override
  ConsumerState<NotificationCenterScreen> createState() =>
      _NotificationCenterScreenState();
}

class _NotificationCenterScreenState
    extends ConsumerState<NotificationCenterScreen> {
  bool _unreadOnly = false;
  String? _openingId;
  int _openGeneration = 0;
  late final NotificationNavigationController _navigation;

  @override
  void initState() {
    super.initState();
    _navigation = ref.read(notificationNavigationControllerProvider);
  }

  Future<void> _markRead(InboxNotification notification) async {
    try {
      await ref
          .read(notificationInboxProvider.notifier)
          .markRead(notification.id);
    } catch (_) {
      _showError('읽음 처리하지 못했습니다. 다시 시도해 주세요.');
    }
  }

  Future<void> _markAllRead() async {
    try {
      await ref.read(notificationInboxProvider.notifier).markAllRead();
    } catch (_) {
      _showError('읽음 처리하지 못했습니다. 다시 시도해 주세요.');
    }
  }

  Future<void> _open(InboxNotification notification) async {
    if (!notification.hasSyncReview && notification.taskId == null) {
      await _markRead(notification);
      return;
    }
    if (_openingId != null) return;
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (connection == null) return;
    final generation = ++_openGeneration;
    setState(() => _openingId = notification.id);
    try {
      final read = await ref
          .read(notificationInboxProvider.notifier)
          .markRead(notification.id);
      if (!mounted || !read || generation != _openGeneration) return;
      final current = ref
          .read(connectionControllerProvider)
          .value
          ?.activeConnection;
      if (current?.id != connection.id || current?.token != connection.token) {
        return;
      }
      if (notification.hasSyncReview) {
        setState(() => _openingId = null);
        await showSyncReviewDialog(context, notification.id);
        return;
      }
      final taskId = notification.taskId;
      if (taskId == null) return;
      final destination = await _navigation.prepareTaskDestination(
        connectionId: connection.id,
        taskId: taskId,
      );
      if (!mounted ||
          generation != _openGeneration ||
          destination == null ||
          ref
                  .read(connectionControllerProvider)
                  .value
                  ?.activeConnection
                  ?.token !=
              connection.token ||
          ref.read(connectionControllerProvider).value?.activeId !=
              connection.id) {
        return;
      }
      await Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => TaskDetailScreen(
            task: destination.task,
            initialPaneId: notification.paneId,
            shouldOpenTaskWhenPaneMissing: true,
          ),
        ),
      );
    } on NotificationNavigationException catch (error) {
      _showError(error.message);
    } catch (_) {
      _showError('알림을 열지 못했습니다. 다시 시도해 주세요.');
    } finally {
      if (mounted && generation == _openGeneration) {
        setState(() => _openingId = null);
      }
    }
  }

  void _showError(String message) {
    if (mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(context.tr(message))));
    }
  }

  @override
  void dispose() {
    _openGeneration += 1;
    _navigation.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final inbox = ref.watch(notificationInboxProvider);
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    final isUpdating = inbox.value?.isUpdating == true;
    if (widget.compact) {
      final actionStyle = OutlinedButton.styleFrom(
        foregroundColor: Theme.of(context).colorScheme.onSurface,
        side: BorderSide(color: context.shellEdge),
        textStyle: const TextStyle(fontSize: 12, fontWeight: FontWeight.w500),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(6)),
        minimumSize: const Size(0, 32),
        padding: const EdgeInsets.symmetric(horizontal: 10),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      );
      return Scaffold(
        backgroundColor: context.shellPanel,
        body: Column(
          children: [
            SizedBox(
              height: 69,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 7, 0),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        context.tr('알림 센터'),
                        style: const TextStyle(
                          fontSize: 16,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                    // 목록을 아래로 끄는 동작은 시트 닫기가 가져가므로 새로고침은 버튼으로 둔다
                    IconButton(
                      constraints: _notificationButtonConstraints,
                      tooltip: context.tr('새로고침'),
                      onPressed: isUpdating
                          ? null
                          : () => ref.invalidate(notificationInboxProvider),
                      icon: const Icon(Icons.refresh),
                    ),
                    const CloseButton(),
                  ],
                ),
              ),
            ),
            Divider(height: 1, color: context.shellEdge),
            Expanded(
              child: ListView(
                controller: widget.scrollController,
                // 시트는 화면 아래 끝까지 닿으므로 마지막 알림이 홈 표시줄에 가리지 않게 아래 안전 영역을 더한다
                padding: EdgeInsets.fromLTRB(
                  18,
                  18,
                  18,
                  18 + MediaQuery.paddingOf(context).bottom,
                ),
                physics: const AlwaysScrollableScrollPhysics(),
                children: [
                  Wrap(
                    spacing: 8,
                    children: [
                      Semantics(
                        identifier: 'notifications-mark-all-read',
                        child: OutlinedButton.icon(
                          style: actionStyle,
                          onPressed:
                              isUpdating || (inbox.value?.unreadCount ?? 0) == 0
                              ? null
                              : _markAllRead,
                          icon: const Icon(Icons.check, size: 15),
                          label: Text(context.tr('모두 읽음')),
                        ),
                      ),
                      OutlinedButton.icon(
                        style: actionStyle,
                        onPressed: connection == null
                            ? null
                            : () => Navigator.of(context).push(
                                MaterialPageRoute<void>(
                                  builder: (_) => NotificationSettingsScreen(),
                                ),
                              ),
                        icon: const Icon(Icons.settings_outlined, size: 15),
                        label: Text(context.tr('알림 설정')),
                      ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  ...inbox.when(
                    loading: () => [const LinearProgressIndicator()],
                    error: (_, _) => [
                      Text(context.tr('알림을 불러오지 못했습니다.')),
                      TextButton(
                        onPressed: () =>
                            ref.invalidate(notificationInboxProvider),
                        child: Text(context.tr('다시 시도')),
                      ),
                    ],
                    data: (value) => [
                      if (value.notifications.isEmpty)
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 24),
                          child: Center(child: Text(context.tr('알림이 없습니다.'))),
                        ),
                      for (final notice in value.notifications)
                        ListTile(
                          key: ValueKey(notice.id),
                          contentPadding: const EdgeInsets.symmetric(
                            horizontal: 10,
                          ),
                          minTileHeight: 55,
                          minLeadingWidth: 16,
                          horizontalTitleGap: 10,
                          shape: Border(
                            bottom: BorderSide(
                              color: context.shellEdge,
                              width: .5,
                            ),
                          ),
                          dense: true,
                          leading: const Icon(
                            Icons.notifications_none,
                            size: 17,
                          ),
                          title: Text(
                            notice.title,
                            style: const TextStyle(fontWeight: FontWeight.w600),
                          ),
                          subtitle: _NotificationBody(notification: notice),
                          trailing: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (!notice.isRead)
                                Padding(
                                  padding: const EdgeInsets.only(right: 5),
                                  child: Icon(
                                    Icons.circle,
                                    size: 6,
                                    color: context.shellAccent,
                                  ),
                                ),
                              const Icon(Icons.chevron_right, size: 16),
                            ],
                          ),
                          onTap: isUpdating || _openingId != null
                              ? null
                              : () => _open(notice),
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
      );
    }
    return Scaffold(
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(context.tr('알림')),
            if (connection != null)
              Text(
                connection.displayName,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.labelSmall,
              ),
          ],
        ),
        actions: [
          IconButton(
            tooltip: context.tr('알림 설정'),
            onPressed: connection == null
                ? null
                : () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => NotificationSettingsScreen(),
                    ),
                  ),
            icon: Icon(Icons.settings_outlined),
          ),
          Semantics(
            identifier: 'notifications-mark-all-read',
            child: IconButton(
              constraints: _notificationButtonConstraints,
              tooltip: context.tr('모두 읽음'),
              onPressed: isUpdating || (inbox.value?.unreadCount ?? 0) == 0
                  ? null
                  : _markAllRead,
              icon: Icon(Icons.done_all),
            ),
          ),
          IconButton(
            constraints: _notificationButtonConstraints,
            tooltip: context.tr('새로고침'),
            onPressed: isUpdating
                ? null
                : () => ref.invalidate(notificationInboxProvider),
            icon: Icon(Icons.refresh),
          ),
        ],
      ),
      body: SafeArea(
        child: RefreshIndicator(
          onRefresh: () => ref.refresh(notificationInboxProvider.future),
          child: CustomScrollView(
            physics: const AlwaysScrollableScrollPhysics(),
            slivers: [
              SliverToBoxAdapter(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const Padding(
                      padding: EdgeInsets.fromLTRB(
                        AppSizes.p12,
                        AppSizes.p8,
                        AppSizes.p12,
                        AppSizes.p8,
                      ),
                      child: BackgroundSyncCard(),
                    ),
                    Padding(
                      padding: EdgeInsets.symmetric(horizontal: AppSizes.p16),
                      child: Wrap(
                        spacing: AppSizes.p8,
                        children: [
                          Semantics(
                            identifier: 'notifications-all',
                            child: ChoiceChip(
                              label: Text(context.tr('전체')),
                              selectedColor: AppColors.brandSubtle,
                              checkmarkColor: AppColors.brandPrimary,
                              labelStyle: TextStyle(
                                color: context.colors.textPrimary,
                              ),
                              selected: !_unreadOnly,
                              onSelected: (_) =>
                                  setState(() => _unreadOnly = false),
                            ),
                          ),
                          Semantics(
                            identifier: 'notifications-unread',
                            child: ChoiceChip(
                              label: Text(context.tr('안 읽음')),
                              selectedColor: AppColors.brandSubtle,
                              checkmarkColor: AppColors.brandPrimary,
                              labelStyle: TextStyle(
                                color: context.colors.textPrimary,
                              ),
                              selected: _unreadOnly,
                              onSelected: (_) =>
                                  setState(() => _unreadOnly = true),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              if (isUpdating)
                const SliverToBoxAdapter(child: LinearProgressIndicator()),
              inbox.when(
                loading: () => const SliverFillRemaining(
                  hasScrollBody: false,
                  child: Center(child: CircularProgressIndicator()),
                ),
                error: (_, _) => SliverFillRemaining(
                  hasScrollBody: false,
                  child: Center(
                    child: Padding(
                      padding: const EdgeInsets.all(AppSizes.p24),
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Text(
                            context.tr(
                              '알림을 불러오지 못했습니다.\nPC 연결과 데스크톱 앱 버전을 확인해 주세요.',
                            ),
                            textAlign: TextAlign.center,
                          ),
                          const SizedBox(height: AppSizes.p16),
                          FilledButton(
                            onPressed: () =>
                                ref.invalidate(notificationInboxProvider),
                            child: Text(context.tr('다시 시도')),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
                data: (snapshot) {
                  final visible = snapshot.notifications
                      .where((entry) => !_unreadOnly || !entry.isRead)
                      .toList();
                  return SliverPadding(
                    padding: const EdgeInsets.all(AppSizes.p16),
                    sliver: SliverList.separated(
                      itemCount: visible.isEmpty ? 1 : visible.length,
                      separatorBuilder: (_, _) => const Divider(),
                      itemBuilder: (context, index) => visible.isEmpty
                          ? Padding(
                              padding: const EdgeInsets.all(AppSizes.p24),
                              child: Center(
                                child: Text(
                                  _unreadOnly ? '읽지 않은 알림이 없습니다.' : '알림이 없습니다.',
                                ),
                              ),
                            )
                          : _NotificationRow(
                              key: ValueKey(visible[index].id),
                              notification: visible[index],
                              isOpening: _openingId == visible[index].id,
                              onOpen: isUpdating || _openingId != null
                                  ? null
                                  : () => _open(visible[index]),
                              onMarkRead: isUpdating
                                  ? null
                                  : () => _markRead(visible[index]),
                            ),
                    ),
                  );
                },
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _NotificationRow extends StatelessWidget {
  const _NotificationRow({
    super.key,
    required this.notification,
    required this.isOpening,
    required this.onOpen,
    required this.onMarkRead,
  });

  final InboxNotification notification;
  final bool isOpening;
  final VoidCallback? onOpen;
  final VoidCallback? onMarkRead;

  @override
  Widget build(BuildContext context) {
    final date = notification.createdAt.toLocal();
    final localizations = MaterialLocalizations.of(context);
    final timestamp =
        '${localizations.formatShortDate(date)} ${localizations.formatTimeOfDay(TimeOfDay.fromDateTime(date))}';
    return Semantics(
      identifier: 'notification-${notification.id}',
      child: ListTile(
        contentPadding: EdgeInsets.zero,
        onTap: onOpen,
        leading: Icon(
          notification.isRead
              ? Icons.notifications_none
              : Icons.mark_email_unread_outlined,
          color: notification.isRead
              ? context.colors.textSecondary
              : AppColors.brandPrimary,
        ),
        title: Text(
          notification.title,
          style: TextStyle(
            fontWeight: notification.isRead
                ? FontWeight.normal
                : FontWeight.w600,
          ),
        ),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _NotificationBody(notification: notification),
            SizedBox(height: AppSizes.p4),
            Text(timestamp, style: Theme.of(context).textTheme.labelSmall),
            if (notification.hasSyncReview)
              Text(context.tr('동기화 결과 검토'))
            else if (notification.taskId == null)
              Text(context.tr('데스크톱에서 확인')),
          ],
        ),
        trailing: isOpening
            ? SizedBox(
                width: AppSizes.p24,
                height: AppSizes.p24,
                child: CircularProgressIndicator(),
              )
            : notification.isRead
            ? null
            : Semantics(
                identifier: 'notification-mark-read-${notification.id}',
                child: IconButton(
                  constraints: _notificationButtonConstraints,
                  tooltip: context.tr('읽음 처리'),
                  onPressed: onMarkRead,
                  icon: Icon(Icons.done),
                ),
              ),
      ),
    );
  }
}

/// 옛 알림 본문과 에이전트 답변은 이 줄 수에서 말줄임으로 자른다
const _notificationBodyMaxLines = 4;
const _notificationDescriptionMaxLines = 2;

/// 작업 상태 알림은 머신·상태 줄·설명·답변을 줄을 나눠 보이고, 그 내용이 없는 알림은 본문을 그대로 보인다
class _NotificationBody extends StatelessWidget {
  const _NotificationBody({required this.notification});

  final InboxNotification notification;

  @override
  Widget build(BuildContext context) {
    final taskContext = notification.taskContext;
    if (taskContext == null) {
      return _clampedText(notification.body, _notificationBodyMaxLines);
    }
    final description = taskContext.description;
    final lastAssistantMessage = taskContext.lastAssistantMessage;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _machineLine(context, taskContext.sshHost ?? context.tr('로컬')),
        _clampedText(taskContext.statusMessage, 1),
        if (description != null)
          _clampedText(description, _notificationDescriptionMaxLines),
        if (lastAssistantMessage != null)
          _clampedText(lastAssistantMessage, _notificationBodyMaxLines),
      ],
    );
  }

  Widget _machineLine(BuildContext context, String machine) => Row(
    children: [
      Icon(
        Icons.desktop_windows_outlined,
        size: 12,
        color: context.colors.textSecondary,
      ),
      const SizedBox(width: AppSizes.p4),
      Flexible(child: _clampedText(machine, 1)),
    ],
  );

  Widget _clampedText(String text, int maxLines) =>
      Text(text, maxLines: maxLines, overflow: TextOverflow.ellipsis);
}
