import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../../common/widgets/ordered_sort_editor.dart';
import '../domain/session_sort.dart';

final sessionSortProvider =
    AsyncNotifierProvider<SessionSortController, List<SessionSortKey>>(
      SessionSortController.new,
      retry: (_, _) => null,
    );

class SessionSortController extends AsyncNotifier<List<SessionSortKey>> {
  static const _key = 'kanvibe_session_sort_v1';
  static const _storage = FlutterSecureStorage();

  Future<bool> _lastSave = Future.value(true);

  @override
  Future<List<SessionSortKey>> build() async {
    final raw = await _storage.read(key: _key);
    if (raw == null) return const [];
    try {
      return readSessionSort(jsonDecode(raw));
    } on FormatException {
      return const [];
    }
  }

  Future<bool> save(List<SessionSortKey> draft) {
    final keys = List<SessionSortKey>.unmodifiable(draft);
    return _lastSave = _lastSave.then((_) => _write(keys));
  }

  Future<bool> _write(List<SessionSortKey> draft) async {
    try {
      await _storage.write(
        key: _key,
        value: jsonEncode([
          for (final key in draft)
            {
              'field': key.field.name,
              'direction': key.descending ? 'desc' : 'asc',
            },
        ]),
      );
      if (ref.mounted) state = AsyncData(List.unmodifiable(draft));
      return true;
    } catch (_) {
      return false;
    }
  }
}

class SessionSortPicker extends ConsumerWidget {
  const SessionSortPicker({this.showLabel = false, super.key});
  final bool showLabel;
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final keys = ref.watch(sessionSortProvider);
    final onPressed = keys.isLoading
        ? null
        : () => showOrderedSortDialog(
            context,
            (_) => OrderedSortEditor<SessionSortField>(
              title: context.tr('세션 정렬'),
              defaultHint: context.tr('기본 순서는 최근 활동순입니다.'),
              directionLabel: (field, desc) => context.tr(switch (field) {
                SessionSortField.lastActivityAt => desc ? '최신순' : '오래된 순',
                SessionSortField.status => desc ? '대기 우선' : '실행 우선',
                _ => desc ? '역순' : '가나다순',
              }),
              fields: SessionSortField.values,
              initial: keys.value ?? const [],
              defaultDescending: (field) =>
                  field == SessionSortField.lastActivityAt,
              label: (field) => context.tr(switch (field) {
                SessionSortField.lastActivityAt => '최근 활동',
                SessionSortField.title => '작업 이름',
                SessionSortField.project => '프로젝트',
                SessionSortField.agent => '에이전트',
                SessionSortField.status => '세션 상태',
              }),
              save: ref.read(sessionSortProvider.notifier).save,
            ),
          );
    if (showLabel) {
      return Tooltip(
        message: context.tr('세션 정렬'),
        child: OutlinedButton.icon(
          onPressed: onPressed,
          style: OutlinedButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            minimumSize: const Size(0, 32),
            visualDensity: VisualDensity.compact,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(5),
            ),
          ),
          icon: const Icon(Icons.sort, size: 15),
          label: Text(context.tr('정렬')),
        ),
      );
    }
    return IconButton(
      tooltip: context.tr('세션 정렬'),
      icon: const Icon(Icons.sort),
      onPressed: onPressed,
    );
  }
}
