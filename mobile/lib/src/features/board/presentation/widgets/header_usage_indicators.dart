import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_accounts/application/ai_accounts_controller.dart';
import '../../../ai_accounts/presentation/ai_usage_screen.dart';

class HeaderUsageIndicators extends ConsumerWidget {
  const HeaderUsageIndicators({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final signedIn =
        ref
            .watch(aiAccountsProvider)
            .value
            ?.where((account) => account.isLoggedIn)
            .toList() ??
        [];
    final samples = signedIn.isEmpty
        ? null
        : ref.watch(aiUsageProvider).value?.accounts;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final provider in ['claude', 'codex'])
          Builder(
            builder: (context) {
              final identities = signedIn
                  .where((account) => account.provider.name == provider)
                  .toList();
              final current =
                  identities
                      .where((account) => account.accountName == null)
                      .firstOrNull ??
                  (identities.length == 1 ? identities.single : null);
              final sample = samples
                  ?.where(
                    (account) =>
                        account.provider == provider &&
                        current?.usageAccountIds.contains(account.accountId) ==
                            true,
                  )
                  .firstOrNull;
              final window = sample?.windows
                  .where((w) => w.kind == 'session')
                  .firstOrNull;
              final value = window == null
                  ? '—'
                  : '${window.usedPercent.round()}%';
              final label =
                  '${provider == 'claude' ? 'Claude' : 'Codex'} · ${context.tr('5시간 사용량')} · $value';
              return Tooltip(
                message: label,
                child: Semantics(
                  label: label,
                  button: true,
                  child: InkWell(
                    onTap: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => AiUsageScreen(provider: provider),
                      ),
                    ),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 3),
                      child: Row(
                        children: [
                          SvgPicture.asset(
                            'assets/providers/${provider}-color.svg',
                            width: 13,
                            height: 13,
                          ),
                          Text(value, style: const TextStyle(fontSize: 10)),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
      ],
    );
  }
}
