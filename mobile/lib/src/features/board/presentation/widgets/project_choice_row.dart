import 'package:flutter/material.dart';

import 'mobile_shell_theme.dart';

class ProjectChoiceRow extends StatelessWidget {
  const ProjectChoiceRow({
    required this.identifier,
    required this.label,
    required this.icon,
    required this.checked,
    required this.onPressed,
    super.key,
  });

  final String identifier;
  final String label;
  final Widget icon;
  final bool checked;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final accent = context.shellAccent;
    final compact = MediaQuery.sizeOf(context).width > 760;
    final largeText = MediaQuery.textScalerOf(context).scale(13) > 18;
    final height = largeText
        ? 56.0
        : compact
        ? 34.0
        : 44.0;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Semantics(
        key: ValueKey(identifier),
        identifier: identifier,
        label: label,
        checked: checked,
        enabled: onPressed != null,
        onTap: onPressed,
        excludeSemantics: true,
        child: Tooltip(
          message: label,
          excludeFromSemantics: true,
          child: TextButton(
            onPressed: onPressed,
            style: ButtonStyle(
              foregroundColor: WidgetStateProperty.resolveWith((states) {
                if (checked) return accent;
                return states.contains(WidgetState.hovered)
                    ? context.shellHoverText
                    : context.shellSecondary;
              }),
              backgroundColor: WidgetStateProperty.resolveWith((states) {
                if (checked) return context.shellSelection;
                return states.contains(WidgetState.hovered)
                    ? context.shellHover
                    : Colors.transparent;
              }),
              overlayColor: const WidgetStatePropertyAll(Colors.transparent),
              side: WidgetStateProperty.resolveWith((states) {
                if (states.contains(WidgetState.focused)) {
                  return BorderSide(color: accent, width: 2);
                }
                return BorderSide(
                  color: checked
                      ? accent.withValues(alpha: .45)
                      : Colors.transparent,
                );
              }),
              textStyle: const WidgetStatePropertyAll(
                TextStyle(
                  fontSize: 13,
                  height: 1.5,
                  fontWeight: FontWeight.w500,
                ),
              ),
              shape: WidgetStatePropertyAll(
                RoundedRectangleBorder(borderRadius: BorderRadius.circular(6)),
              ),
              padding: const WidgetStatePropertyAll(
                EdgeInsets.symmetric(horizontal: 9),
              ),
              minimumSize: WidgetStatePropertyAll(Size.fromHeight(height)),
              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
              visualDensity: VisualDensity.standard,
            ),
            child: Row(
              children: [
                SizedBox.square(dimension: 17, child: FittedBox(child: icon)),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                const SizedBox(width: 8),
                Container(
                  width: 15,
                  height: 15,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    border: Border.all(
                      color: checked ? accent : context.shellEdge,
                    ),
                    borderRadius: BorderRadius.circular(3),
                  ),
                  child: checked
                      ? Icon(Icons.check, size: 12, color: accent)
                      : null,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
