import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_accounts/application/ai_accounts_controller.dart';
import '../../../ai_accounts/presentation/ai_usage_screen.dart';

class HeaderUsageIndicators extends ConsumerWidget {
  const HeaderUsageIndicators({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final accounts = ref.watch(aiUsageProvider).value?.accounts;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final provider in ['claude', 'codex'])
          Builder(
            builder: (context) {
              final active =
                  accounts
                      ?.where(
                        (account) =>
                            account.provider == provider &&
                            account.status == 'ok',
                      )
                      .toList() ??
                  [];
              final window = active.length == 1
                  ? active.single.windows
                        .where((w) => w.kind == 'session')
                        .firstOrNull
                  : null;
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
                        builder: (_) => const AiUsageScreen(),
                      ),
                    ),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 3),
                      child: Row(
                        children: [
                          Icon(
                            provider == 'claude'
                                ? Icons.wb_sunny_outlined
                                : Icons.code,
                            size: 13,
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
