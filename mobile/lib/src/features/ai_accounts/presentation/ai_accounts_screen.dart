import 'package:flutter/material.dart';

import 'package:flutter_svg/flutter_svg.dart';

import '../../board/presentation/widgets/board_navigation.dart';
import 'widgets/usage_account_card.dart';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../application/ai_accounts_controller.dart';
import '../domain/ai_account.dart';
import 'ai_account_login_screen.dart';
import 'widgets/ai_account_form.dart';
import 'widgets/ai_request_failure.dart';

class AiAccountsScreen extends ConsumerWidget {
  const AiAccountsScreen({this.embedded = false, super.key});
  final bool embedded;
  void _openLogin(BuildContext context, WidgetRef ref, AiAccount account) {
    final connection = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (connection == null) return;
    Navigator.of(context)
        .push(
          MaterialPageRoute<void>(
            builder: (_) =>
                AiAccountLoginScreen(account: account, connection: connection),
          ),
        )
        .whenComplete(() {
          if (context.mounted) {
            ref.invalidate(aiAccountsProvider);
            ref.invalidate(aiUsageProvider);
          }
        });
  }

  Future<void> _add(
    BuildContext context,
    WidgetRef ref, [
    AiAccountProvider provider = AiAccountProvider.claude,
  ]) async {
    final account = await showDialog<AiAccount>(
      context: context,
      builder: (_) => AiAccountForm(initialProvider: provider),
    );
    if (context.mounted && account != null) _openLogin(context, ref, account);
  }

  Future<void> _remove(
    BuildContext context,
    WidgetRef ref,
    AiAccount account,
  ) async {
    final original = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('{name} 계정을 삭제할까요?', {'name': account.label})),
        content: Text(
          context.tr('PC의 CLI에서 로그아웃하고 KanVibe가 만든 계정 설정 폴더를 삭제합니다.'),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(context.tr('취소')),
          ),
          TextButton(
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(context.tr('삭제')),
          ),
        ],
      ),
    );
    if (!context.mounted || confirmed != true) return;
    final active = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (active?.id != original?.id || active?.token != original?.token) return;
    await ref.read(aiAccountActionsProvider.notifier).remove(account.accountId);
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final accounts = ref.watch(aiAccountsProvider);
    final hasConnectedAccount =
        accounts.value?.any((account) => account.isLoggedIn) ?? false;
    final samples = hasConnectedAccount
        ? ref.watch(aiUsageProvider).value?.accounts
        : null;
    final action = ref.watch(aiAccountActionsProvider);
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    return Scaffold(
      bottomNavigationBar: embedded
          ? null
          : const BoardNavigation(settingsSelected: true),
      appBar: embedded
          ? null
          : AppBar(
              toolbarHeight: 44,
              title: Text(context.tr('AI 계정')),
              actions: [
                IconButton(
                  tooltip: context.tr('새로고침'),
                  onPressed: () {
                    ref.invalidate(aiAccountsProvider);
                    ref.invalidate(aiUsageProvider);
                  },
                  icon: const Icon(Icons.refresh),
                ),
              ],
            ),
      floatingActionButton: Semantics(
        identifier: 'ai-add-account',
        child: FloatingActionButton.extended(
          onPressed: action.isLoading || connection == null
              ? null
              : () => _add(context, ref),
          icon: const Icon(Icons.add),
          label: Text(context.tr('계정 추가')),
        ),
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 840),
            child: accounts.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) => AiRequestFailure(
                error: error,
                onRetry: () => ref.invalidate(aiAccountsProvider),
              ),
              data: (values) => RefreshIndicator(
                onRefresh: () async {
                  ref.invalidate(aiUsageProvider);
                  await AsyncValue.guard(
                    () => ref.refresh(aiAccountsProvider.future),
                  );
                },
                child: ListView(
                  physics: const AlwaysScrollableScrollPhysics(),
                  padding: const EdgeInsets.fromLTRB(
                    14,
                    12,
                    14,
                    AppSizes.p32 * 3,
                  ),
                  children: [
                    Row(
                      children: [
                        if (embedded)
                          Expanded(
                            child: Text(
                              context.tr('AI 계정'),
                              style: Theme.of(context).textTheme.titleMedium,
                            ),
                          ),
                        Flexible(
                          child: Text(
                            connection?.displayName ?? context.tr('연결된 PC'),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.labelSmall,
                          ),
                        ),
                        if (embedded)
                          IconButton(
                            tooltip: context.tr('새로고침'),
                            icon: const Icon(Icons.refresh, size: 16),
                            onPressed: () {
                              ref.invalidate(aiAccountsProvider);
                              ref.invalidate(aiUsageProvider);
                            },
                          ),
                      ],
                    ),
                    if (action.hasError)
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          vertical: AppSizes.p12,
                        ),
                        child: Text(
                          context.tr(aiRequestErrorMessage(action.error)),
                          style: TextStyle(
                            color: Theme.of(context).colorScheme.error,
                          ),
                        ),
                      ),
                    if (values.isEmpty)
                      Padding(
                        padding: EdgeInsets.all(AppSizes.p24),
                        child: Text(
                          context.tr('등록된 AI 계정이 없습니다. 계정을 추가해 주세요.'),
                        ),
                      ),
                    for (final provider in [
                      AiAccountProvider.codex,
                      AiAccountProvider.claude,
                      AiAccountProvider.gemini,
                    ]) ...[
                      Padding(
                        padding: const EdgeInsets.only(top: 14),
                        child: Row(
                          children: [
                            SvgPicture.asset(
                              'assets/providers/${provider.name}-color.svg',
                              width: 22,
                              height: 22,
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                provider.label,
                                style: Theme.of(context).textTheme.titleMedium,
                              ),
                            ),
                            TextButton.icon(
                              icon: const Icon(Icons.add, size: 16),
                              label: Text(context.tr('계정 연결')),
                              onPressed: action.isLoading || connection == null
                                  ? null
                                  : () => _add(context, ref, provider),
                            ),
                          ],
                        ),
                      ),
                      for (final account in values.where(
                        (a) => a.provider == provider,
                      ))
                        Card(
                          margin: const EdgeInsets.only(top: AppSizes.p12),
                          child: Padding(
                            padding: const EdgeInsets.all(AppSizes.p16),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  account.label,
                                  style: Theme.of(context)
                                      .textTheme
                                      .titleMedium,
                                ),
                                Text(
                                  '${account.provider.label} · ${account.accountName ?? context.tr('기본 계정')}',
                                ),
                                const SizedBox(height: AppSizes.p8),
                                Wrap(
                                  spacing: AppSizes.p8,
                                  children: [
                                    Chip(
                                      avatar: Icon(
                                        account.isLoggedIn
                                            ? Icons.check_circle_outline
                                            : Icons.login,
                                        size: AppSizes.p16,
                                      ),
                                      label: Text(
                                        account.isLoggedIn
                                            ? context.tr('로그인됨')
                                            : context.tr('로그인 필요'),
                                      ),
                                    ),
                                    if (account.planName != null)
                                      Chip(label: Text(account.planName!)),
                                  ],
                                ),
                                if (account.isLoggedIn)
                                  if (samples
                                          ?.where(
                                            (sample) =>
                                                sample.provider ==
                                                    account.provider.name &&
                                                account.usageAccountIds
                                                    .contains(sample.accountId),
                                          )
                                          .firstOrNull
                                      case final sample?)
                                    UsageAccountCard(
                                      account: sample,
                                      inline: true,
                                    )
                                  else
                                    Text(context.tr('계정 사용량 미제공')),
                                Wrap(
                                  spacing: AppSizes.p12,
                                  children: [
                                    Semantics(
                                      identifier: 'ai-account-login',
                                      child: TextButton.icon(
                                        onPressed: action.isLoading
                                            ? null
                                            : () => _openLogin(
                                                context,
                                                ref,
                                                account,
                                              ),
                                        icon: const Icon(Icons.terminal),
                                        label: Text(
                                          account.isLoggedIn
                                              ? context.tr('다시 로그인')
                                              : context.tr('로그인'),
                                        ),
                                      ),
                                    ),
                                    if (account.isRemovable)
                                      Semantics(
                                        identifier: 'ai-account-delete',
                                        child: TextButton.icon(
                                          onPressed: action.isLoading
                                              ? null
                                              : () => _remove(
                                                  context,
                                                  ref,
                                                  account,
                                                ),
                                          icon: const Icon(
                                            Icons.delete_outline,
                                          ),
                                          label: Text(context.tr('계정 삭제')),
                                        ),
                                      ),
                                  ],
                                ),
                              ],
                            ),
                          ),
                        ),
                    ],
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
