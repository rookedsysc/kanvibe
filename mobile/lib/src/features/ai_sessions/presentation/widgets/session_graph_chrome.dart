import 'package:flutter/material.dart';

import '../../../../common/l10n/app_localizations.dart';

ThemeData sessionGraphTheme(ThemeData theme) {
  if (theme.brightness != Brightness.dark) return theme;
  return theme.copyWith(
    scaffoldBackgroundColor: const Color(0xff151619),
    dividerColor: const Color(0xff363940),
    colorScheme: theme.colorScheme.copyWith(
      surface: const Color(0xff1b1c20),
      surfaceContainerLow: const Color(0xff101114),
      primaryContainer: const Color(0xff222b39),
      outlineVariant: const Color(0xff363940),
      onSurfaceVariant: const Color(0xffa9adb8),
    ),
  );
}

class GraphColumnLabels extends StatelessWidget {
  const GraphColumnLabels({required this.widths, required this.gap, super.key});
  final List<double> widths;
  final double gap;

  @override
  Widget build(BuildContext context) {
    const names = ['프로젝트', '작업', '에이전트 세션', '하위 세션'];
    return ExcludeSemantics(
      child: Row(
        children: [
          for (var index = 0; index < names.length; index++) ...[
            if (index != 0) SizedBox(width: gap),
            SizedBox(
              width: widths[index],
              child: Text(
                context.tr(names[index]),
                maxLines: 1,
                style: TextStyle(
                  color: Theme.of(context).colorScheme.onSurfaceVariant,
                  fontSize: 11,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class GraphFilterButton extends StatelessWidget {
  const GraphFilterButton({
    required this.label,
    required this.selected,
    required this.onPressed,
    super.key,
  });
  final String label;
  final bool selected;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      button: true,
      selected: selected,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 3),
        child: Material(
          color: selected ? scheme.primaryContainer : Colors.transparent,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(5),
            side: selected
                ? BorderSide(color: scheme.outlineVariant)
                : BorderSide.none,
          ),
          child: InkWell(
            onTap: onPressed,
            borderRadius: BorderRadius.circular(5),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 5),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (selected) ...[
                    const Icon(Icons.check, size: 12),
                    const SizedBox(width: 3),
                  ],
                  Text(
                    label,
                    style: TextStyle(
                      fontSize: 12,
                      color: selected
                          ? scheme.onSurface
                          : scheme.onSurfaceVariant,
                      fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
