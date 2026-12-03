import 'package:flutter/material.dart';

extension MobileShellTheme on BuildContext {
  bool get _darkShell => Theme.of(this).brightness == Brightness.dark;
  Color get shellSide =>
      _darkShell ? const Color(0xff101114) : const Color(0xfff5f5f7);
  Color get shellPanel => _darkShell ? const Color(0xff1b1c20) : Colors.white;
  Color get shellEdge =>
      _darkShell ? const Color(0xff363940) : const Color(0xffc8cbd2);
  Color get shellMuted =>
      _darkShell ? const Color(0xff9599a4) : const Color(0xff626977);
  Color get shellAccent =>
      _darkShell ? const Color(0xff88a9ff) : const Color(0xff365ab0);
}

class ShellDialog extends StatelessWidget {
  const ShellDialog({
    required this.child,
    required this.maxHeight,
    required this.maxWidth,
    super.key,
  });
  final Widget child;
  final double maxHeight;
  final double maxWidth;

  @override
  Widget build(BuildContext context) => Dialog(
    backgroundColor: context.shellPanel,
    surfaceTintColor: Colors.transparent,
    insetPadding: const EdgeInsets.symmetric(horizontal: 17, vertical: 16),
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(8),
      side: BorderSide(color: context.shellEdge),
    ),
    clipBehavior: Clip.antiAlias,
    child: ConstrainedBox(
      constraints: BoxConstraints(maxWidth: maxWidth, maxHeight: maxHeight),
      child: child,
    ),
  );
}
