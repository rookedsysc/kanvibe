import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../../board/presentation/widgets/board_navigation.dart';
import '../application/ai_accounts_controller.dart';
import '../domain/ai_account.dart';
import '../domain/ai_usage.dart';
import 'ai_account_login_screen.dart';
import 'widgets/ai_account_form.dart';
import 'widgets/ai_request_failure.dart';
import 'widgets/usage_account_card.dart';
import 'widgets/usage_provider_card.dart';
import '../../../common/constants/app_theme.dart';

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
            builder: (_) => AiAccountLoginScreen(
              account: account,
              connection: connection,
              showNavigation: !embedded,
            ),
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
    WidgetRef ref, {
    AiAccountProvider? provider,
    AiAccount? existing,
  }) async {
    final original = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (original == null) return;
    final account = provider == null
        ? await showDialog<AiAccount>(
            context: context,
            useRootNavigator: !embedded,
            builder: (_) => const AiAccountForm(),
          )
        : await Navigator.of(context).push<AiAccount>(
            MaterialPageRoute(
              builder: (_) => AiAccountForm(
                initialProvider: provider,
                fullPage: true,
                showNavigation: !embedded,
                existing: existing,
              ),
            ),
          );
    if (!context.mounted || account == null) return;
    final active = ref
        .read(connectionControllerProvider)
        .value
        ?.activeConnection;
    if (active?.id == original.id && active?.token == original.token) {
      _openLogin(context, ref, account);
    }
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
          OutlinedButton(
            style: dialogCancelButtonStyle(context),
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(context.tr('취소')),
          ),
          TextButton(
            style: dialogDangerButtonStyle(context),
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
    final usage = hasConnectedAccount
        ? ref.watch(aiUsageProvider).asData?.value
        : null;
    final action = ref.watch(aiAccountActionsProvider);
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    void refresh() {
      ref.invalidate(aiAccountsProvider);
      ref.invalidate(aiUsageProvider);
    }

    final enabled = !action.isLoading && connection != null;
    final tools = [
      IconButton(
        tooltip: context.tr('계정 추가'),
        icon: const Icon(Icons.person_add_alt, size: 17),
        onPressed: enabled ? () => _add(context, ref) : null,
      ),
      IconButton(
        tooltip: context.tr('새로고침'),
        icon: const Icon(Icons.refresh, size: 17),
        onPressed: refresh,
      ),
    ];
    return Scaffold(
      backgroundColor: context.quotaPage,
      bottomNavigationBar: embedded
          ? null
          : const BoardNavigation(settingsSelected: true),
      appBar: embedded
          ? null
          : AppBar(
              toolbarHeight: 44,
              title: Text(context.tr('AI 계정')),
              actions: tools,
            ),
      body: SafeArea(
        top: !embedded,
        bottom: false,
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 920),
            child: accounts.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) =>
                  AiRequestFailure(error: error, onRetry: refresh),
              data: (values) => RefreshIndicator(
                onRefresh: () async {
                  ref.invalidate(aiUsageProvider);
                  await AsyncValue.guard(
                    () => ref.refresh(aiAccountsProvider.future),
                  );
                },
                child: ListView(
                  padding: const EdgeInsets.fromLTRB(16, 12, 16, 32),
                  physics: const AlwaysScrollableScrollPhysics(),
                  children: [
                    if (embedded)
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              context.tr('AI 계정'),
                              style: const TextStyle(
                                fontSize: 26,
                                height: 1.35,
                                letterSpacing: -1.2,
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          ),
                          ...tools,
                        ],
                      ),
                    Padding(
                      padding: EdgeInsets.only(
                        bottom: 12,
                        top: embedded ? 24 : 2,
                      ),
                      child: Text(
                        connection?.displayName ?? context.tr('연결된 PC'),
                        textAlign: TextAlign.end,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ),
                    if (action.hasError)
                      Text(
                        context.tr(aiRequestErrorMessage(action.error)),
                        style: TextStyle(
                          color: Theme.of(context).colorScheme.error,
                        ),
                      ),
                    if (values.isEmpty)
                      Text(
                        context.tr('등록된 AI 계정이 없습니다. 계정을 추가해 주세요.'),
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    for (final provider in usageProvidersByConnection(
                      (p) => values.any((a) => a.provider == p && a.isLoggedIn),
                    ))
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: _provider(
                          context,
                          ref,
                          provider,
                          values,
                          usage,
                          enabled,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _provider(
    BuildContext context,
    WidgetRef ref,
    AiAccountProvider provider,
    List<AiAccount> accounts,
    AiUsageSnapshot? usage,
    bool enabled,
  ) {
    final owners = usage?.ownersFor(provider, accounts);
    final matching = accounts.where((a) => a.provider == provider);
    final defaultAccount = matching
        .where((a) => a.accountName == null && !a.isRemovable)
        .firstOrNull;
    final existing = defaultAccount?.isLoggedIn == false
        ? defaultAccount
        : null;
    final rows = matching
        .where((a) => a.isLoggedIn || a != defaultAccount)
        .toList();
    final connect = UsageOutlineButton(
      label: context.tr('계정 연결'),
      icon: Icons.add,
      onPressed: enabled
          ? () => _add(context, ref, provider: provider, existing: existing)
          : null,
    );
    Widget menu(AiAccount account) => PopupMenuButton<String>(
      tooltip: context.tr('계정 관리'),
      enabled: enabled,
      onSelected: (choice) {
        switch (choice) {
          case 'login':
            _openLogin(context, ref, account);
          case 'remove':
            _remove(context, ref, account);
          case 'add':
            _add(context, ref, provider: provider, existing: existing);
        }
      },
      itemBuilder: (_) => [
        PopupMenuItem(
          value: 'login',
          child: Text(context.tr(account.isLoggedIn ? '다시 로그인' : '로그인')),
        ),
        if (account.isRemovable)
          PopupMenuItem(value: 'remove', child: Text(context.tr('계정 삭제'))),
        PopupMenuItem(value: 'add', child: Text(context.tr('계정 연결'))),
      ],
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 48),
        child: Center(
          widthFactor: 1,
          child: DecoratedBox(
            decoration: BoxDecoration(
              border: Border.all(color: context.quotaBorder),
              borderRadius: BorderRadius.circular(6),
            ),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 5, horizontal: 9),
              child: Text(
                context.tr('계정 관리'),
                style: const TextStyle(fontSize: 12),
              ),
            ),
          ),
        ),
      ),
    );
    return UsageProviderCard(
      provider: provider,
      action: rows.length == 1 ? menu(rows.single) : connect,
      children: [
        for (final account in rows)
          Builder(
            builder: (context) {
              final sample = owners?.entries
                  .where((entry) => entry.value == account)
                  .firstOrNull
                  ?.key;
              return UsageAccountCard(
                key: ValueKey(account.accountId),
                label: account.label,
                planName: account.planName,
                account: sample,
                status: !account.isLoggedIn
                    ? context.tr('로그인 필요')
                    : sample == null
                    ? context.tr('계정 사용량 미제공')
                    : null,
                actions: rows.length > 1
                    ? Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: menu(account),
                      )
                    : null,
              );
            },
          ),
      ],
    );
  }
}
