import 'dart:math' as math;

import 'package:flutter/material.dart';

/// 데스크탑 projectColor.ts와 같은 UTF-16 해시와 팔레트를 사용한다.
Color projectColor(String name, String? configured) {
  if (configured != null &&
      RegExp(r'^#[0-9a-fA-F]{6}$').hasMatch(configured.trim())) {
    return Color(
      0xFF000000 | int.parse(configured.trim().substring(1), radix: 16),
    );
  }
  const palette = [
    0xFFF9A8D4,
    0xFF93C5FD,
    0xFF86EFAC,
    0xFFC4B5FD,
    0xFFFDBA74,
    0xFFFDE047,
    0xFF5EEAD4,
    0xFFA5B4FC,
  ];
  var hash = 0;
  for (final unit in name.codeUnits) {
    hash = (hash * 31 + unit).toSigned(32);
  }
  return Color(palette[hash % palette.length]);
}

/// 배경과 대비가 높은 데스크탑 글자색을 선택한다.
Color projectTextColor(Color background) {
  return _isLightBackground(_relativeLuminance(background))
      ? const Color(0xFF111827)
      : Colors.white;
}

/// 본문 글자가 배경에서 읽히는 WCAG AA 최소 대비
const _minimumTextContrast = 4.5;

/// 밝은 배경에서 프로젝트 이름 색을 한 번에 어둡게 낮추는 비율
const _darkenStep = 0.05;

/// 프로젝트 이름을 프로젝트 색 글자로 그릴 때 쓸 색으로, 데스크탑 `readable_project_name_color`와 같은 계산이다.
/// 어두운 배경에서는 프로젝트 색을 그대로 쓰고, 밝은 배경에서 대비가 4.5:1에 못 미치면 세 채널을 같은
/// 비율로 낮춰 색 계열은 유지한 채 읽힐 때까지 어둡게 만든다. 저장된 색은 바꾸지 않는 그리기 전용 값이다.
Color projectNameColor(String name, String? configured, Color background) {
  final color = projectColor(name, configured);
  final backgroundLuminance = _relativeLuminance(background);
  if (!_isLightBackground(backgroundLuminance)) return color;
  var brightness = 1.0;
  while (true) {
    int darken(double channel) => (channel * 255 * brightness).round();
    final darkened = Color.fromARGB(
      255,
      darken(color.r),
      darken(color.g),
      darken(color.b),
    );
    final contrast = _contrastRatio(
      _relativeLuminance(darkened),
      backgroundLuminance,
    );
    if (contrast >= _minimumTextContrast || brightness <= 0) return darkened;
    brightness = math.max(brightness - _darkenStep, 0);
  }
}

double _relativeLuminance(Color color) {
  double linear(double channel) => channel <= 0.03928
      ? channel / 12.92
      : math.pow((channel + 0.055) / 1.055, 2.4).toDouble();
  return linear(color.r) * 0.2126 +
      linear(color.g) * 0.7152 +
      linear(color.b) * 0.0722;
}

double _contrastRatio(double luminanceA, double luminanceB) =>
    (math.max(luminanceA, luminanceB) + 0.05) /
    (math.min(luminanceA, luminanceB) + 0.05);

/// 검은 글자가 흰 글자보다 더 잘 읽히는 배경이면 밝은 배경으로 본다
bool _isLightBackground(double backgroundLuminance) =>
    _contrastRatio(backgroundLuminance, 0.0092) >=
    _contrastRatio(backgroundLuminance, 1.0);
