import 'package:flutter/material.dart';

import '../constants/app_colors.dart';

/// Surfaces shared by project management and the desktop connection forms.
extension ManagementColors on BuildContext {
  bool get _darkManagement => Theme.of(this).brightness == Brightness.dark;
  Color get managementPage =>
      _darkManagement ? const Color(0xff151619) : colors.bgPage;
  Color get managementCard =>
      _darkManagement ? const Color(0xff1b1c20) : colors.bgSurface;
  Color get managementBorder =>
      _darkManagement ? const Color(0xff2d2f35) : colors.borderDefault;
  Color get managementAccent => _darkManagement
      ? const Color(0xff4569ca)
      : Theme.of(this).colorScheme.primary;
}
