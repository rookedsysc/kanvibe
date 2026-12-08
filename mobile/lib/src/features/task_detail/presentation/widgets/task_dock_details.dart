import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_theme.dart';
import '../../../../common/providers.dart';
import '../../data/task_details_api.dart';
import '../../../board/domain/board_task.dart';
import '../../../diff/application/diff_controller.dart';

final _api = Provider.autoDispose<TaskDetailsApi?>((ref) {
  final connection = ref
      .watch(connectionControllerProvider)
      .value
      ?.activeConnection;
  return connection == null
      ? null
      : TaskDetailsApi(ref.watch(desktopClientProvider), connection);
});

final _hooks = FutureProvider.autoDispose.family<Map<String, bool>, String>((
  ref,
  id,
) {
  final api = ref.watch(_api);
  if (api == null) throw StateError('연결된 PC가 없습니다.');
  return api.readHooks(id);
}, retry: (_, _) => null);

class TaskHookStatuses extends ConsumerWidget {
  const TaskHookStatuses({required this.taskId, super.key});
  final String taskId;

  @override
  Widget build(BuildContext context, WidgetRef ref) => ref
      .watch(_hooks(taskId))
      .when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (error, _) => Center(
          child: TextButton(
            onPressed: () => ref.invalidate(_hooks(taskId)),
            child: Text(context.tr('Hooks 상태를 불러오지 못했습니다. 다시 시도')),
          ),
        ),
        data: (hooks) => ListView(
          padding: const EdgeInsets.fromLTRB(12, 14, 12, 24),
          children: [
            Text(
              context.tr('세션 훅'),
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 12),
            for (final entry in hooks.entries) ...[
              ListTile(
                visualDensity: VisualDensity.compact,
                leading: Icon(
                  entry.value ? Icons.check : Icons.remove,
                  size: 16,
                ),
                horizontalTitleGap: 8,
                minLeadingWidth: 16,
                title: Text(
                  entry.key,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                trailing: Text(
                  context.tr(entry.value ? '설치됨' : '설치되지 않음'),
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
              const Divider(height: 1),
            ],
          ],
        ),
      );
}

class TaskPullRequestPanel extends ConsumerWidget {
  const TaskPullRequestPanel({
    required this.task,
    required this.openPullRequest,
    required this.showChanges,
    super.key,
  });
  final BoardTask task;
  final VoidCallback openPullRequest;
  final VoidCallback showChanges;
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final files = ref.watch(diffFilesProvider(task.id)).value;
    final head = task.branchName;
    final base = task.baseBranch;
    return ListView(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 14),
      children: [
        Card(
          margin: EdgeInsets.zero,
          elevation: 0,
          color: context.colors.bgSurface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(8),
            side: BorderSide(color: context.colors.borderDefault),
          ),
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  context.tr('풀 리퀘스트'),
                  style: monoStyle(
                    fontSize: 11,
                    color: context.colors.textMuted,
                  ),
                ),
                const SizedBox(height: 8),
                Text(
                  task.title,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                if (head != null)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 12),
                    child: Text(
                      base == null ? head : '$head → $base',
                      style: monoStyle(color: context.colors.textSecondary),
                    ),
                  ),
                if (files != null)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 8),
                    child: Wrap(
                      spacing: 12,
                      runSpacing: 4,
                      children: [
                        Text(
                          context.tr('작업 변경 파일 {count}개', {
                            'count': files.length,
                          }),
                        ),
                        Text(
                          '+${files.fold<int>(0, (sum, file) => sum + file.additions)}',
                          style: monoStyle(color: context.colors.textSecondary),
                        ),
                        Text(
                          '−${files.fold<int>(0, (sum, file) => sum + file.deletions)}',
                          style: monoStyle(color: context.colors.textSecondary),
                        ),
                      ],
                    ),
                  ),
                Wrap(
                  spacing: 8,
                  children: [
                    OutlinedButton.icon(
                      onPressed: showChanges,
                      icon: const Icon(Icons.difference_outlined, size: 16),
                      label: Text(context.tr('변경 사항')),
                    ),
                    TextButton.icon(
                      onPressed: openPullRequest,
                      icon: const Icon(Icons.open_in_new, size: 16),
                      label: Text(context.tr('PR 열기')),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
