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

  /// 현재 PC에서 소유자가 확인된 5시간 창만 공급자 요약에 포함한다.
  ({double? percent, bool previous, bool failed}) sessionUsage(
    AiAccountProvider provider,
    Iterable<AiAccount> identities,
  ) {
    final matched = ownersFor(provider, identities);
    double? current;
    double? previous;
    var failed = identities.any(
      (a) =>
          a.provider == provider && a.isLoggedIn && !matched.containsValue(a),
    );
    for (final sample in matched.keys) {
      if (sample.status != 'ok' && sample.reason != 'empty-response') {
        failed = true;
      }
      for (final window in sample.windows) {
        if (window.kind != 'session' || !window.usedPercent.isFinite) continue;
        final used = window.usedPercent.clamp(0.0, 100.0).toDouble();
        if (sample.status == 'ok') {
          if (current == null || used > current) current = used;
        } else if (previous == null || used > previous) {
          previous = used;
        }
      }
    }
    return (
      percent: current ?? previous,
      previous: current == null && previous != null,
      failed: failed,
    );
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
