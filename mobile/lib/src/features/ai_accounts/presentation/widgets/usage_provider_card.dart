import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/l10n/app_localizations.dart';
import '../../domain/ai_account.dart';

const usageProviderOrder = [
  AiAccountProvider.codex,
  AiAccountProvider.claude,
  AiAccountProvider.gemini,
];

extension UsageColors on BuildContext {
  bool get _dark => Theme.of(this).brightness == Brightness.dark;
  Color get quotaPage => _dark ? const Color(0xff151619) : colors.bgPage;
  Color get quotaSurface => _dark ? const Color(0xff1b1c20) : colors.bgSurface;
  Color get quotaBorder =>
      _dark ? const Color(0xff363940) : colors.borderStrong;
}

Iterable<AiAccountProvider> usageProvidersByConnection(
  bool Function(AiAccountProvider) connected,
) => [
  ...usageProviderOrder.where(connected),
  ...usageProviderOrder.where((provider) => !connected(provider)),
];

class UsageProviderCard extends StatelessWidget {
  const UsageProviderCard({
    required this.provider,
    required this.children,
    this.action,
    this.emptyMessage,
    super.key,
  });

  final AiAccountProvider provider;
  final List<Widget> children;
  final Widget? action;
  final String? emptyMessage;

  @override
  Widget build(BuildContext context) {
    final compact = children.isEmpty;
    final identity = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        SvgPicture.asset(
          'assets/providers/${provider.name}-color.svg',
          width: compact ? 20 : 30,
          height: compact ? 20 : 30,
        ),
        const SizedBox(width: 9),
        Text(
          provider.label,
          style: TextStyle(
            fontSize: compact ? 14 : 19,
            fontWeight: FontWeight.w700,
          ),
        ),
      ],
    );
    final controls = Wrap(
      spacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [identity, if (compact && action != null) action!],
    );
    final heading = Padding(
      padding: EdgeInsets.symmetric(horizontal: compact ? 14 : 18),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: compact ? (action == null ? 41 : 48) : 64,
        ),
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: SizedBox(
            width: double.infinity,
            child: OverflowBar(
              alignment: MainAxisAlignment.spaceBetween,
              overflowAlignment: OverflowBarAlignment.start,
              spacing: 8,
              children: [
                controls,
                if (compact)
                  Text(
                    emptyMessage ?? context.tr('연결된 계정 없음'),
                    style: Theme.of(context).textTheme.bodySmall,
                  )
                else
                  ?action,
              ],
            ),
          ),
        ),
      ),
    );
    return Padding(
      padding: EdgeInsets.only(bottom: compact ? 0 : 4),
      child: Card(
        key: ValueKey('quota-provider-${provider.name}'),
        margin: EdgeInsets.zero,
        elevation: 0,
        color: compact ? context.quotaPage : context.quotaSurface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(6),
          side: BorderSide(color: context.quotaBorder),
        ),
        child: Padding(
          padding: const EdgeInsets.all(1),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              heading,
              for (final child in children) ...[
                Divider(height: 1, thickness: 1, color: context.quotaBorder),
                child,
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class UsageOutlineButton extends StatelessWidget {
  const UsageOutlineButton({
    required this.label,
    required this.onPressed,
    this.icon,
    super.key,
  });
  final String label;
  final VoidCallback? onPressed;
  final IconData? icon;

  @override
  Widget build(BuildContext context) => OutlinedButton(
    style: OutlinedButton.styleFrom(
      foregroundColor: context.colors.textPrimary,
      minimumSize: const Size(0, 28),
      padding: const EdgeInsets.symmetric(horizontal: 9),
      side: BorderSide(color: context.quotaBorder),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(6)),
      textStyle: const TextStyle(fontSize: 12),
    ),
    onPressed: onPressed,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (icon != null) ...[Icon(icon, size: 15), const SizedBox(width: 6)],
        Flexible(child: Text(label)),
      ],
    ),
  );
}
