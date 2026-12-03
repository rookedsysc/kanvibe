import 'package:flutter/material.dart';

import '../../../../common/l10n/app_localizations.dart';
import '../../domain/ai_usage.dart';
import 'usage_provider_card.dart';

class UsageAccountCard extends StatelessWidget {
  const UsageAccountCard({
    required this.label,
    this.account,
    this.planName,
    this.status,
    this.actions,
    super.key,
  });
  final String label;
  final AiUsageAccount? account;
  final String? planName;
  final String? status;
  final Widget? actions;

  @override
  Widget build(BuildContext context) {
    final sample = account;
    final plan = sample?.planName ?? planName;
    final count = sample?.remainingResetPasses;
    final balance = count == null
        ? context.tr('잔여 리셋권 · 미제공')
        : context.tr('잔여 리셋권 · {count}개', {'count': count});
    final caption = Theme.of(context).textTheme.bodySmall;
    final identity = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          label,
          style: const TextStyle(
            fontSize: 14,
            height: 1.5,
            fontWeight: FontWeight.w600,
          ),
        ),
        if (plan != null) ...[
          const SizedBox(height: 3),
          Text(plan, style: caption),
        ],
      ],
    );
    final badge = DecoratedBox(
      decoration: BoxDecoration(
        color: context.quotaPage,
        border: Border.all(color: context.quotaBorder),
        borderRadius: BorderRadius.circular(5),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 4, horizontal: 8),
        child: Text(balance, style: caption),
      ),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          LayoutBuilder(
            builder: (context, constraints) {
              if (constraints.maxWidth < 245 ||
                  MediaQuery.textScalerOf(context).scale(14) > 19) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [identity, if (sample != null) badge],
                );
              }
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: identity),
                  if (sample != null) ...[const SizedBox(width: 8), badge],
                ],
              );
            },
          ),
          if (status != null) Text(status!, style: caption),
          if (sample?.reason != null)
            Text(
              context.tr(_reason(sample!.reason)),
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          if (sample != null) ...[
            if (sample.windows.isEmpty)
              Text(context.tr('표시할 사용량 한도가 없습니다.'), style: caption),
            if (sample.status != 'ok' && sample.windows.isNotEmpty)
              Text(context.tr('마지막으로 확인한 값입니다.'), style: caption),
            for (final window in sample.windows)
              Padding(
                padding: const EdgeInsets.only(top: 18),
                child: _UsageMeter(window: window, provider: sample.provider),
              ),
            if (sample.fetchedAt != null && sample.status != 'ok')
              Text(
                context.tr('계정 조회 {time}', {
                  'time': _localTime(context, sample.fetchedAt!),
                }),
                style: caption,
              ),
          ],
          ?actions,
        ],
      ),
    );
  }
}

String _localTime(BuildContext context, DateTime value) {
  final local = value.toLocal();
  final strings = MaterialLocalizations.of(context);
  final date = DateUtils.isSameDay(local, DateTime.now())
      ? context.tr('오늘')
      : strings.formatShortMonthDay(local);
  final time = strings.formatTimeOfDay(
    TimeOfDay.fromDateTime(local),
    alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
  );
  return '$date $time';
}

class _UsageMeter extends StatelessWidget {
  const _UsageMeter({required this.window, required this.provider});
  final AiUsageWindow window;
  final String provider;

  @override
  Widget build(BuildContext context) {
    final period = switch (window.kind) {
      'session' => context.tr('5시간'),
      'weekly' => context.tr('주간'),
      'monthly' => context.tr('월간'),
      _ => window.modelName ?? window.kind,
    };
    final label = window.modelName != null && period != window.modelName
        ? '$period · ${window.modelName}'
        : period;
    final number = window.usedPercent;
    final percent = number == number.roundToDouble()
        ? number.toStringAsFixed(0)
        : number.toString();
    final reset = window.resetsAt;
    final barColor = switch (provider) {
      'codex' => const Color(0xff4789e9),
      'claude' => const Color(0xffca7658),
      'gemini' => const Color(0xff8770cc),
      _ => Theme.of(context).colorScheme.primary,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Expanded(child: Text(label, style: const TextStyle(fontSize: 13))),
            Text.rich(
              TextSpan(
                text: percent,
                children: const [
                  TextSpan(text: '%', style: TextStyle(fontSize: 11)),
                ],
              ),
              style: const TextStyle(
                fontSize: 20,
                height: 1.5,
                fontWeight: FontWeight.w700,
              ),
            ),
          ],
        ),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: LinearProgressIndicator(
            value: (number / 100).clamp(0.0, 1.0),
            minHeight: 5,
            borderRadius: BorderRadius.circular(4),
            color: barColor,
            backgroundColor: context.quotaBorder,
            semanticsLabel: context.tr('{period} {percent}퍼센트 사용', {
              'period': label,
              'percent': percent,
            }),
            semanticsValue: '$percent%',
          ),
        ),
        if (reset != null)
          Text(
            context.tr('{time} 초기화', {'time': _localTime(context, reset)}),
            semanticsLabel: context.tr('{time} 초기화', {
              'time': reset.toLocal().toIso8601String(),
            }),
            style: Theme.of(context).textTheme.bodySmall,
          ),
      ],
    );
  }
}

String _reason(String? reason) => switch (reason) {
  'missing-credentials' => '로그인이 필요합니다.',
  'expired-credentials' => '로그인이 만료되었습니다. 다시 로그인해 주세요.',
  'keychain-unreadable' => 'PC의 키체인 접근을 확인해 주세요.',
  'gemini-cli-not-found' => 'PC에 Gemini CLI를 설치해 주세요.',
  'rate-limited' => '잠시 요청이 제한되었습니다. 잠시 뒤 새로고침해 주세요.',
  'empty-response' => 'AI 제공자가 사용량을 반환하지 않았습니다.',
  _ => '사용량을 조회하지 못했습니다. 다시 시도해 주세요.',
};
