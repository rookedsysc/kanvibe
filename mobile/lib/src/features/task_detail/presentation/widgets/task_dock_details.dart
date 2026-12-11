import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/providers.dart';
import '../../data/task_details_api.dart';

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
