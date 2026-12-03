import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_accounts/application/ai_accounts_controller.dart';
import '../../../ai_accounts/domain/ai_account.dart';
import '../../../ai_accounts/presentation/ai_usage_screen.dart';

class HeaderUsageIndicators extends ConsumerWidget {
  const HeaderUsageIndicators({this.activeProvider, super.key});
  final String? activeProvider;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final accounts = ref.watch(aiAccountsProvider).asData?.value;
    final signedIn =
        accounts?.where((account) => account.isLoggedIn).toList() ?? [];
    final usage = signedIn.isEmpty
        ? null
        : ref.watch(aiUsageProvider).asData?.value;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final kind in [AiAccountProvider.claude, AiAccountProvider.codex])
          Builder(
            builder: (context) {
              final provider = kind.name;
              final identities = signedIn
                  .where((account) => account.provider == kind)
                  .toList();
              final current =
                  identities
                      .where((account) => account.accountName == null)
                      .firstOrNull ??
                  (identities.length == 1 ? identities.single : null);
              final sample = usage
                  ?.ownersFor(kind, accounts ?? const <AiAccount>[])
                  .entries
                  .where((entry) => entry.value == current)
                  .firstOrNull
                  ?.key;
              final window = sample?.windows
                  .where((w) => w.kind == 'session')
                  .firstOrNull;
              final value = window == null
                  ? (accounts != null && identities.isEmpty
                        ? context.tr('미연결')
                        : '—')
                  : '${window.usedPercent.round()}%';
              final label = '${kind.label} · ${context.tr('5시간 사용량')} · $value';
              return Tooltip(
                message: label,
                child: Semantics(
                  label: label,
                  button: true,
                  child: InkWell(
                    onTap: provider == activeProvider
                        ? null
                        : () {
                            final route = MaterialPageRoute<void>(
                              builder: (_) => AiUsageScreen(provider: provider),
                            );
                            final navigator = Navigator.of(
                              context,
                              rootNavigator: true,
                            );
                            if (activeProvider == null) {
                              navigator.push(route);
                            } else {
                              navigator.pushReplacement(route);
                            }
                          },
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 3),
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(
                          minWidth: 36,
                          minHeight: 44,
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            SvgPicture.asset(
                              'assets/providers/$provider-color.svg',
                              width: 15,
                              height: 15,
                            ),
                            const SizedBox(width: 3),
                            Text(value, style: const TextStyle(fontSize: 10)),
                          ],
                        ),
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
