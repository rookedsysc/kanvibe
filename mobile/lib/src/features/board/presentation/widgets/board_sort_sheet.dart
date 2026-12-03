import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/widgets/ordered_sort_editor.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../application/board_sort_controller.dart';
import '../../domain/board_view_options.dart';

class BoardSortSheet extends ConsumerWidget {
  const BoardSortSheet({super.key});
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final preference = ref.watch(boardSortProvider);
    return preference.when(
      loading: () => const SizedBox(
        height: 160,
        child: Center(child: CircularProgressIndicator()),
      ),
      error: (_, _) => TextButton(
        onPressed: () => ref.invalidate(boardSortProvider),
        child: Text(context.tr('정렬 설정을 불러오지 못했습니다.')),
      ),
      data: (keys) => OrderedSortEditor<BoardSortField>(
        title: context.tr('보드 정렬'),
        fields: BoardSortField.values,
        initial: [
          for (final key in keys)
            (field: key.field, descending: key.descending),
        ],
        label: (field) => context.tr(boardSortLabels[field]!),
        save: (draft) => ref.read(boardSortProvider.notifier).save([
          for (final key in draft)
            BoardSortKey(key.field, descending: key.descending),
        ]),
      ),
    );
  }
}

const boardSortLabels = {
  BoardSortField.priority: '우선순위',
  BoardSortField.createdAt: '생성일',
  BoardSortField.updatedAt: '수정일',
  BoardSortField.title: '제목',
  BoardSortField.project: '프로젝트',
};
