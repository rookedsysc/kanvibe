import 'ai_account.dart';

class AiUsageWindow {
  const AiUsageWindow({
    required this.kind,
    required this.usedPercent,
    this.modelName,
    this.resetsAt,
  });
  final String kind;
  final String? modelName;
  final double usedPercent;
  final DateTime? resetsAt;
}

class AiUsageAccount {
  const AiUsageAccount({
    required this.accountId,
    required this.provider,
    required this.label,
    required this.status,
    required this.fetchedAt,
    required this.windows,
    this.planName,
    this.reason,
    this.remainingResetPasses,
  });
  final String accountId;
  final String provider;
  final String label;
  final String status;
  final String? planName;
  final String? reason;
  final int? remainingResetPasses;
  final DateTime? fetchedAt;
  final List<AiUsageWindow> windows;
}

class AiUsageSnapshot {
  const AiUsageSnapshot({required this.accounts, required this.fetchedAt});
  final List<AiUsageAccount> accounts;
  final DateTime? fetchedAt;

  /// 현재 PC에서 소유자가 확인된 계정의 5시간 창 최댓값을 공급자 요약으로 쓴다.
  /// 5시간 창을 주는 계정이 하나도 없으면 데스크탑 헤더처럼 계정 전체의 7일 창으로 대신하고,
  /// 모델별 7일 창은 빼며 두 종류의 창을 계정 사이에서 섞지 않는다.
  ({double? percent, bool previous, bool failed, bool isWeekly}) headerUsage(
    AiAccountProvider provider,
    Iterable<AiAccount> identities,
  ) {
    final matched = ownersFor(provider, identities);
    var failed = identities.any(
      (a) =>
          a.provider == provider && a.isLoggedIn && !matched.containsValue(a),
    );
    for (final sample in matched.keys) {
      if (sample.status != 'ok' && sample.reason != 'empty-response') {
        failed = true;
      }
    }
    var peak = _usagePeak(matched.keys, (window) => window.kind == 'session');
    final isWeekly = peak.current == null && peak.previous == null;
    if (isWeekly) {
      peak = _usagePeak(
        matched.keys,
        (window) => window.kind == 'weekly' && window.modelName == null,
      );
    }
    return (
      percent: peak.current ?? peak.previous,
      previous: peak.current == null && peak.previous != null,
      failed: failed,
      isWeekly: isWeekly,
    );
  }

  /// 한 종류 창의 최댓값. 이번 조회로 확인한 값과 이전 조회에서 이어 온 값을 나눠 담는다
  ({double? current, double? previous}) _usagePeak(
    Iterable<AiUsageAccount> samples,
    bool Function(AiUsageWindow window) isTargetWindow,
  ) {
    double? current;
    double? previous;
    for (final sample in samples) {
      for (final window in sample.windows) {
        if (!isTargetWindow(window) || !window.usedPercent.isFinite) continue;
        final used = window.usedPercent.clamp(0.0, 100.0).toDouble();
        if (sample.status == 'ok') {
          if (current == null || used > current) current = used;
        } else if (previous == null || used > previous) {
          previous = used;
        }
      }
    }
    return (current: current, previous: previous);
  }

  Map<AiUsageAccount, AiAccount> ownersFor(
    AiAccountProvider provider,
    Iterable<AiAccount> identities,
  ) {
    final same = identities.where((identity) => identity.provider == provider);
    final samples = accounts.where(
      (sample) => sample.provider == provider.name,
    );
    final legacyOwner =
        same.length == 1 &&
            samples.length == 1 &&
            !same.single.hasUsageAccountIds
        ? same.single
        : null;
    final owners = {
      for (final identity in same)
        for (final id in identity.usageAccountIds) id: identity,
    };
    return {
      for (final sample in samples)
        if ((owners[sample.accountId] ?? legacyOwner) case final owner?)
          if (owner.isLoggedIn) sample: owner,
    };
  }
}
