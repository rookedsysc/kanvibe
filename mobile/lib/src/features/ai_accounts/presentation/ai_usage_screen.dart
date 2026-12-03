import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../application/ai_accounts_controller.dart';
import 'widgets/usage_account_card.dart';
import 'ai_accounts_screen.dart';
import 'widgets/ai_request_failure.dart';

class AiUsageScreen extends ConsumerWidget {
  const AiUsageScreen({this.provider, super.key});
  final String? provider;
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final usage = ref.watch(aiUsageProvider);
    return Scaffold(
      appBar: AppBar(
        title: Text(
          provider == null
              ? context.tr('AI 사용량')
              : '${provider == 'claude' ? 'Claude' : 'Codex'} · ${context.tr('AI 사용량')}',
        ),
        actions: [
          IconButton(
            tooltip: context.tr('AI 계정 관리'),
            onPressed: () => Navigator.of(context).push(
              MaterialPageRoute<void>(builder: (_) => const AiAccountsScreen()),
            ),
            icon: const Icon(Icons.manage_accounts_outlined),
          ),
          IconButton(
            tooltip: context.tr('사용량 새로고침'),
            onPressed: () => ref.invalidate(aiUsageProvider),
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 840),
            child: usage.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) => AiRequestFailure(
                error: error,
                onRetry: () => ref.invalidate(aiUsageProvider),
              ),
              data: (snapshot) => RefreshIndicator(
                onRefresh: () async {
                  await AsyncValue.guard(
                    () => ref.refresh(aiUsageProvider.future),
                  );
                },
                child: ListView(
                  padding: const EdgeInsets.all(AppSizes.p16),
                  physics: const AlwaysScrollableScrollPhysics(),
                  children: [
                    if (snapshot.fetchedAt != null)
                      Text(
                        context.tr('조회 {time}', {
                          'time': snapshot.fetchedAt!
                              .toLocal()
                              .toString()
                              .split('.')
                              .first,
                        }),
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    if (!snapshot.accounts.any(
                      (a) => provider == null || a.provider == provider,
                    ))
                      Padding(
                        padding: EdgeInsets.all(AppSizes.p24),
                        child: Text(
                          context.tr('사용량을 조회할 계정이 없습니다. AI 계정에서 로그인해 주세요.'),
                        ),
                      ),
                    for (final account in snapshot.accounts)
                      if (provider == null || provider == account.provider)
                        UsageAccountCard(account: account),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
