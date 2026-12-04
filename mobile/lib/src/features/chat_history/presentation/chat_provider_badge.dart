import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../common/constants/app_colors.dart';

String chatProviderName(String provider) => switch (provider.toLowerCase()) {
  'codex' => 'Codex',
  'claude' => 'Claude',
  'opencode' => 'OpenCode',
  'gemini' => 'Gemini',
  _ => provider,
};

class ChatProviderBadge extends StatelessWidget {
  const ChatProviderBadge(this.provider, {this.size = 22, super.key});
  final String provider;
  final double size;

  @override
  Widget build(BuildContext context) {
    final asset = switch (provider.toLowerCase()) {
      'codex' => 'codex-color',
      'claude' => 'claude-color',
      'opencode' => 'opencode',
      'gemini' => 'gemini-color',
      _ => null,
    };
    return Container(
      width: size,
      height: size,
      padding: EdgeInsets.all(size * 0.16),
      decoration: BoxDecoration(
        color: context.colors.bgSurface,
        border: Border.all(color: context.colors.borderDefault),
        borderRadius: BorderRadius.circular(6),
      ),
      child: asset == null
          ? Icon(Icons.terminal, size: size * 0.6)
          : SvgPicture.asset(
              'assets/providers/$asset.svg',
              excludeFromSemantics: true,
            ),
    );
  }
}
