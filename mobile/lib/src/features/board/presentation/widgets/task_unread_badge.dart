import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../notifications/application/notification_inbox_controller.dart';

/// 작업의 읽지 않은 알림 수를 종 아이콘 배지로 보인다. 칸반 카드와 리스트 레일이 같은 모양을 쓰며,
/// 읽지 않은 알림이 없으면 아무것도 그리지 않는다
class TaskUnreadBadge extends ConsumerWidget {
  const TaskUnreadBadge({
    required this.taskId,
    required this.identifier,
    this.iconSize = 20,
    this.leadingGap = 0,
    super.key,
  });

  final String taskId;

  /// 자동화 도구가 배지를 찾는 식별자. 화면마다 겹치지 않게 호출하는 쪽이 정한다
  final String identifier;
  final double iconSize;

  /// 배지가 보일 때만 앞에 두는 간격
  final double leadingGap;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final unreadCount = ref.watch(
      notificationInboxProvider.select(
        (value) => value.value?.unreadCountForTask(taskId) ?? 0,
      ),
    );
    if (unreadCount == 0) return const SizedBox.shrink();
    return Padding(
      padding: EdgeInsets.only(left: leadingGap),
      child: Semantics(
        key: ValueKey(identifier),
        identifier: identifier,
        label: '읽지 않은 알림 $unreadCount개',
        excludeSemantics: true,
        child: Badge.count(
          count: unreadCount,
          child: Icon(
            Icons.notifications_outlined,
            size: iconSize,
            color: AppColors.statusProgress,
          ),
        ),
      ),
    );
  }
}
