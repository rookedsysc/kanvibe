import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../../common/providers.dart';
import '../../../board/presentation/widgets/mobile_shell_theme.dart';
import '../../../notifications/application/background_sync_controller.dart';
import '../../../notifications/presentation/background_sync_card.dart';
import '../../../notifications/presentation/sync_review_button.dart';
import '../../application/pc_settings_controller.dart';
import 'pc_request_failure.dart';

class PcSyncSection extends ConsumerWidget {
  const PcSyncSection({
    required this.showPageTitle,
    required this.state,
    required this.interval,
    required this.form,
    required this.dirty,
    required this.edit,
    required this.save,
    super.key,
  });
  final bool showPageTitle;
  final PcSettingsState state;
  final TextEditingController interval;
  final GlobalKey<FormState> form;
  final bool dirty;
  final VoidCallback edit;
  final VoidCallback save;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final operation = ref.watch(backgroundSyncProvider);
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    final current = operation.value?.belongsTo(connection) == true
        ? operation.value
        : null;
    final status = current?.status;
    final running =
        operation.isLoading ||
        current?.isStarting == true ||
        status?.isRunning == true;
    final error = operation.error ?? current?.requestError ?? status?.error;
    final enabled = state.settings.isSyncEnabled;
    final minutes = int.tryParse(interval.text);
    final valid = minutes != null && minutes >= 1 && minutes <= 1440;
    final button = error != null
        ? '다시 시도'
        : running
        ? '동기화 처리 중…'
        : '지금 동기화';
    final completed = status?.lastCompletedAt?.toLocal();
    final localizations = MaterialLocalizations.of(context);
    final time = completed == null
        ? context.tr('아직 실행되지 않았습니다.')
        : '${localizations.formatCompactDate(completed)} ${localizations.formatTimeOfDay(TimeOfDay.fromDateTime(completed))}';
    Widget heading(String label) => Padding(
      padding: const EdgeInsets.only(bottom: 9),
      child: Text(
        context.tr(label),
        style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w600),
      ),
    );
    Widget group(List<Widget> rows) => Material(
      color: context.shellPanel,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(8),
        side: BorderSide(color: context.shellEdge),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        children: [
          for (var i = 0; i < rows.length; i++) ...[
            if (i != 0)
              Divider(height: 1, thickness: 1, color: context.shellEdge),
            rows[i],
          ],
        ],
      ),
    );
    Widget row(String label, String desc, Widget control) => Padding(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  context.tr(label),
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  desc,
                  style: TextStyle(fontSize: 12, color: context.shellMuted),
                ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          control,
        ],
      ),
    );
    return ListView(
      padding: EdgeInsets.fromLTRB(16, showPageTitle ? 8 : 18, 16, 28),
      children: [
        if (showPageTitle) ...[
          Text(
            context.tr('동기화'),
            style: Theme.of(context).textTheme.headlineSmall,
          ),
          const SizedBox(height: 8),
        ],
        heading('워크트리 동기화'),
        group([
          InkWell(
            onTap: state.isSaving
                ? null
                : () => ref
                      .read(pcSettingsProvider.notifier)
                      .save(isSyncEnabled: !enabled),
            child: row(
              '자동 동기화',
              context.tr('설정한 간격마다 워크트리 상태를 확인합니다.'),
              Semantics(
                identifier: 'pc-background-sync',
                child: Switch.adaptive(
                  value: enabled,
                  onChanged: state.isSaving
                      ? null
                      : (v) => ref
                            .read(pcSettingsProvider.notifier)
                            .save(isSyncEnabled: v),
                ),
              ),
            ),
          ),
          row(
            '동기화 간격',
            context.tr('1~1,440분'),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                SizedBox(
                  width: 66,
                  child: Form(
                    key: form,
                    child: Semantics(
                      identifier: 'pc-sync-interval',
                      child: TextFormField(
                        controller: interval,
                        enabled: enabled && !state.isSaving,
                        keyboardType: TextInputType.number,
                        textAlign: TextAlign.end,
                        decoration: InputDecoration(
                          isDense: true,
                          contentPadding: const EdgeInsets.symmetric(
                            horizontal: 8,
                            vertical: 9,
                          ),
                          errorMaxLines: 3,
                          semanticCounterText: context.tr('동기화 간격(분)'),
                        ),
                        onChanged: (_) => edit(),
                        onFieldSubmitted: (_) => save(),
                        validator: (text) {
                          final n = int.tryParse(text ?? '');
                          return n != null && n >= 1 && n <= 1440 ? null : '';
                        },
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 5),
                Text(context.tr('분')),
              ],
            ),
          ),
          if (dirty && enabled)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      valid ? '' : context.tr('1분에서 1440분 사이로 입력해 주세요.'),
                      style: TextStyle(
                        color: Theme.of(context).colorScheme.error,
                        fontSize: 12,
                      ),
                    ),
                  ),
                  TextButton(
                    onPressed: state.isSaving ? null : save,
                    child: Text(context.tr('주기 저장')),
                  ),
                ],
              ),
            ),
          row(
            '마지막 동기화',
            time,
            Semantics(
              identifier: 'pc-sync-now',
              child: OutlinedButton(
                onPressed: running || connection == null
                    ? null
                    : operation.hasError
                    ? () => ref.invalidate(backgroundSyncProvider)
                    : () => ref.read(backgroundSyncProvider.notifier).start(),
                child: Text(context.tr(button)),
              ),
            ),
          ),
        ]),
        if (error != null || status?.phase == 'completed' || running)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: Text(
              error != null
                  ? context.tr(pcRequestError(error))
                  : status != null
                  ? context.tr(BackgroundSyncCard.message(status))
                  : context.tr('동기화 처리 중…'),
              style: TextStyle(fontSize: 12, color: context.shellMuted),
            ),
          ),
        if (state.error != null)
          Text(
            context.tr(pcRequestError(state.error!)),
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        const SizedBox(height: 23),
        heading('동기화 결과'),
        group([const SyncReviewButton(settingsRow: true)]),
      ],
    );
  }
}
