import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../../ai_accounts/application/ai_accounts_controller.dart';
import '../../../ai_accounts/domain/ai_account.dart';
import '../../../ai_accounts/domain/ai_usage.dart';
import '../../../ai_accounts/presentation/ai_usage_screen.dart';

class HeaderUsageIndicators extends ConsumerWidget {
  const HeaderUsageIndicators({this.activeProvider, super.key});
  final String? activeProvider;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final accounts = ref.watch(aiAccountsProvider);
    final connected = accounts.asData?.value.any((a) => a.isLoggedIn) ?? false;
    final usage = connected ? ref.watch(aiUsageProvider) : null;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final kind in [AiAccountProvider.claude, AiAccountProvider.codex])
          Builder(
            builder: (context) {
              final provider = kind.name;
              final value = _label(context, kind, accounts, usage);
              final label = '${kind.label} · ${context.tr('사용량')} · $value';
              final icon = SvgPicture.asset(
                'assets/providers/$provider-color.svg',
                width: 15,
                height: 15,
              );
              final text = FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  value,
                  maxLines: 1,
                  style: const TextStyle(fontSize: 10),
                ),
              );
              final stacked =
                  !value.endsWith('%') ||
                  value.length > 4 ||
                  MediaQuery.textScalerOf(context).scale(10) > 12;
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
                    child: SizedBox(
                      width: 44,
                      height: 44,
                      child: Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 2),
                        child: stacked
                            ? Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [icon, text],
                              )
                            : Row(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [
                                  icon,
                                  const SizedBox(width: 3),
                                  Flexible(child: text),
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

  String _label(
    BuildContext context,
    AiAccountProvider kind,
    AsyncValue<List<AiAccount>> identities,
    AsyncValue<AiUsageSnapshot>? usage,
  ) {
    final accounts = identities.asData?.value;
    if (accounts == null) {
      return context.tr(identities.hasError ? '조회 실패' : '조회 중');
    }
    if (!accounts.any((a) => a.provider == kind && a.isLoggedIn)) {
      return context.tr('미연결');
    }
    final snapshot = usage?.asData?.value;
    if (snapshot == null) {
      return context.tr(usage?.hasError == true ? '조회 실패' : '조회 중');
    }
    final result = snapshot.headerUsage(kind, accounts);
    if (result.percent case final value?) {
      final percent = result.isWeekly
          ? '${context.tr('7일')} ${value.round()}%'
          : '${value.round()}%';
      return result.previous
          ? context.tr('이전 {value}', {'value': percent})
          : percent;
    }
    return context.tr(result.failed ? '조회 실패' : '한도 미제공');
  }
}
