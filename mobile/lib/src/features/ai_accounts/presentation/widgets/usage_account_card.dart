import 'package:flutter/material.dart';

import '../../../../common/constants/app_sizes.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../domain/ai_usage.dart';

class UsageAccountCard extends StatelessWidget {
  const UsageAccountCard({
    required this.account,
    this.inline = false,
    super.key,
  });
  final bool inline;
  final AiUsageAccount account;
  @override
  Widget build(BuildContext context) => Padding(
    padding: inline
        ? const EdgeInsets.symmetric(vertical: AppSizes.p8)
        : const EdgeInsets.all(AppSizes.p16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (!inline)
          Text(account.label, style: Theme.of(context).textTheme.titleMedium),
        if (!inline)
          Text(
            '${account.provider}${account.planName == null ? '' : ' · ${account.planName}'}',
          ),
        Text(
          account.remainingResetPasses == null
              ? context.tr('잔여 리셋권 · 미제공')
              : context.tr('잔여 리셋권 · {count}개', {
                  'count': account.remainingResetPasses!,
                }),
        ),
        if (account.reason != null)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: AppSizes.p12),
            child: Text(
              context.tr(_reason(account.reason)),
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ),
        if (account.windows.isEmpty)
          Padding(
            padding: EdgeInsets.only(top: AppSizes.p12),
            child: Text(context.tr('표시할 사용량 한도가 없습니다.')),
          ),
        if (account.status != 'ok' && account.windows.isNotEmpty)
          Text(context.tr('마지막으로 확인한 값입니다.')),
        for (final window in account.windows)
          Padding(
            padding: const EdgeInsets.only(top: AppSizes.p16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  context.tr('{period} · {percent}% 사용', {
                    'period': context.tr(_period(window)),
                    'percent': window.usedPercent.toStringAsFixed(1),
                  }),
                ),
                const SizedBox(height: AppSizes.p8),
                Semantics(
                  label: context.tr('{period} {percent}퍼센트 사용', {
                    'period': context.tr(_period(window)),
                    'percent': window.usedPercent.toStringAsFixed(1),
                  }),
                  child: LinearProgressIndicator(
                    value: (window.usedPercent / 100).clamp(0.0, 1.0),
                    minHeight: AppSizes.p8,
                  ),
                ),
                if (window.resetsAt != null)
                  Padding(
                    padding: const EdgeInsets.only(top: AppSizes.p4),
                    child: Text(
                      context.tr('초기화 {time}', {
                        'time': window.resetsAt!
                            .toLocal()
                            .toString()
                            .split('.')
                            .first,
                      }),
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
              ],
            ),
          ),
        if (account.fetchedAt != null)
          Padding(
            padding: const EdgeInsets.only(top: AppSizes.p16),
            child: Text(
              context.tr('계정 조회 {time}', {
                'time': account.fetchedAt!
                    .toLocal()
                    .toString()
                    .split('.')
                    .first,
              }),
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
      ],
    ),
  );
}

String _period(AiUsageWindow window) => switch (window.kind) {
  'session' => '5시간 한도',
  'weekly' => '주간 한도',
  'monthly' => '월간 한도',
  'model' => window.modelName ?? '모델 한도',
  _ => window.kind,
};
String _reason(String? reason) => switch (reason) {
  'missing-credentials' => '로그인이 필요합니다.',
  'expired-credentials' => '로그인이 만료되었습니다. 다시 로그인해 주세요.',
  'keychain-unreadable' => 'PC의 키체인 접근을 확인해 주세요.',
  'gemini-cli-not-found' => 'PC에 Gemini CLI를 설치해 주세요.',
  'rate-limited' => '잠시 요청이 제한되었습니다. 잠시 뒤 새로고침해 주세요.',
  'empty-response' => 'AI 제공자가 사용량을 반환하지 않았습니다.',
  _ => '사용량을 조회하지 못했습니다. 다시 시도해 주세요.',
};
