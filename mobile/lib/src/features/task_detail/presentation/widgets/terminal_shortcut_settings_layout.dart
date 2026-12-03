import 'package:flutter/material.dart';

import '../../../../common/constants/app_colors.dart';
import '../../../../common/constants/app_sizes.dart';

class SettingsCard extends StatelessWidget {
  const SettingsCard({required this.children, super.key});

  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Material(
    color: AppColors.bgSurface,
    clipBehavior: Clip.antiAlias,
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(AppSizes.radiusCard),
    ),
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: AppSizes.p8),
      child: Column(mainAxisSize: MainAxisSize.min, children: children),
    ),
  );
}
