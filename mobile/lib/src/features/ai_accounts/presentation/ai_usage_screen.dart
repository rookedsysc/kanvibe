import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../../settings/presentation/pc_settings_screen.dart';
import '../../board/presentation/widgets/header_usage_indicators.dart';
import '../application/ai_accounts_controller.dart';
import '../domain/ai_account.dart';
import 'widgets/ai_request_failure.dart';
import 'widgets/usage_account_card.dart';
import 'widgets/usage_provider_card.dart';

class AiUsageScreen extends ConsumerWidget {
  const AiUsageScreen({this.provider, this.embedded = false, super.key});
  final String? provider;
  final bool embedded;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usage = ref.watch(aiUsageProvider);
    final identityState = ref.watch(aiAccountsProvider);
    final identities = identityState.asData?.value;
    final source = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    final content = usage.when(
      loading: () => const Center(child: CircularProgressIndicator()),
      error: (error, _) => AiRequestFailure(
        error: error,
        onRetry: () => ref.invalidate(aiUsageProvider),
      ),
      data: (snapshot) => RefreshIndicator(
        onRefresh: () async {
          await AsyncValue.guard(() => ref.refresh(aiUsageProvider.future));
        },
        child: ListView(
          physics: const AlwaysScrollableScrollPhysics(),
          padding: EdgeInsets.fromLTRB(
            embedded ? 12 : 14,
            embedded ? 17 : 21,
            embedded ? 12 : 14,
            18,
          ),
          children: [
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Text(
                snapshot.fetchedAt == null
                    ? source?.displayName ?? ''
                    : context.tr('조회 {time}', {
                        'time': MaterialLocalizations.of(context)
                            .formatTimeOfDay(
                              TimeOfDay.fromDateTime(
                                snapshot.fetchedAt!.toLocal(),
                              ),
                            ),
                      }),
                textAlign: TextAlign.end,
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
            for (final kind in usageProvidersByConnection(
              (p) => identities == null
                  ? snapshot.accounts.any((s) => s.provider == p.name)
                  : identities.any((a) => a.provider == p && a.isLoggedIn),
            ).where((p) => provider == null || p.name == provider))
              Builder(
                builder: (context) {
                  final same = identities
                      ?.where((a) => a.provider == kind)
                      .toList();
                  final visible = snapshot.accounts.where((s) {
                    if (s.provider != kind.name) return false;
                    if (same == null) return !identityState.isLoading;
                    final matched = same.where(
                      (a) => a.usageAccountIds.contains(s.accountId),
                    );
                    if (matched.isNotEmpty) {
                      return matched.any((a) => a.isLoggedIn);
                    }
                    return same.any(
                      (a) => a.isLoggedIn && a.usageAccountIds.isEmpty,
                    );
                  }).toList();
                  final missing = same?.where(
                    (a) =>
                        a.isLoggedIn &&
                        !visible.any(
                          (s) =>
                              a.usageAccountIds.contains(s.accountId) ||
                              a.usageAccountIds.isEmpty,
                        ),
                  );
                  final owners = {
                    for (final a in same ?? const <AiAccount>[])
                      if (a.isLoggedIn)
                        for (final id in a.usageAccountIds) id: a,
                  };
                  return Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: UsageProviderCard(
                      provider: kind,
                      emptyMessage: same == null
                          ? context.tr('계정 사용량 미제공')
                          : null,
                      children: [
                        for (final sample in visible)
                          UsageAccountCard(
                            account: sample,
                            label:
                                owners[sample.accountId]?.label ?? sample.label,
                            planName: owners[sample.accountId]?.planName,
                          ),
                        for (final account in missing ?? const <AiAccount>[])
                          UsageAccountCard(
                            label: account.label,
                            planName: account.planName,
                            status: context.tr('계정 사용량 미제공'),
                          ),
                      ],
                    ),
                  );
                },
              ),
          ],
        ),
      ),
    );
    return Scaffold(
      backgroundColor: context.quotaPage,
      bottomNavigationBar: embedded ? null : const BoardNavigation(),
      appBar: embedded
          ? null
          : AppBar(
              toolbarHeight: 44,
              title: Text(context.tr('사용량')),
              actions: [
                HeaderUsageIndicators(activeProvider: provider),
                IconButton(
                  tooltip: context.tr('AI 계정 관리'),
                  onPressed: () =>
                      Navigator.of(context, rootNavigator: true).push(
                        MaterialPageRoute<void>(
                          builder: (_) => const PcSettingsScreen.accounts(),
                        ),
                      ),
                  icon: const Icon(Icons.manage_accounts_outlined, size: 18),
                ),
                IconButton(
                  tooltip: context.tr('사용량 새로고침'),
                  onPressed: () => ref.invalidate(aiUsageProvider),
                  icon: const Icon(Icons.refresh, size: 18),
                ),
              ],
            ),
      body: SafeArea(
        top: !embedded,
        bottom: false,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (!embedded)
              Container(
                alignment: AlignmentDirectional.centerStart,
                constraints: const BoxConstraints(minHeight: 73),
                padding: const EdgeInsets.symmetric(horizontal: 16),
                decoration: BoxDecoration(
                  border: Border(
                    bottom: BorderSide(color: context.quotaBorder),
                  ),
                ),
                child: Text(
                  context.tr('AI 사용량'),
                  style: const TextStyle(
                    fontSize: 23,
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            Expanded(
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 920),
                  child: content,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
