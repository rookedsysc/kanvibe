import 'package:flutter/material.dart';

import 'app_colors.dart';
import 'app_sizes.dart';

/// 화면 전체의 기본값.
///
/// 서체는 두 갈래다. 식별자(브랜치, 세션, pane 명령)와 터미널은 고정폭이라야 글자 폭이 흔들리지 않고,
/// 제목과 설명은 시스템 서체가 읽기 좋다. 전부 고정폭으로 쓰면 목록이 코드 덤프처럼 보인다.
const monoFontFamily = 'JetBrainsMono';

ThemeData buildAppTheme([Brightness brightness = Brightness.dark]) {
  final palette = brightness == Brightness.dark
      ? AppPalette.dark
      : AppPalette.light;
  final colorScheme = ColorScheme.fromSeed(
    seedColor: AppColors.brandPrimary,
    brightness: brightness,
    primary: AppColors.brandPrimary,
    onPrimary: Colors.white,
    surface: palette.bgSurface,
    onSurface: palette.textPrimary,
    error: brightness == Brightness.dark
        ? AppColors.statusError
        : const Color(0xFFB3261E),
    outline: palette.borderDefault,
  );

  return ThemeData(
    useMaterial3: true,
    brightness: brightness,
    extensions: [palette],
    colorScheme: colorScheme,
    scaffoldBackgroundColor: palette.bgPage,
    dividerColor: palette.borderDefault,
    appBarTheme: AppBarTheme(
      backgroundColor: palette.bgPage,
      surfaceTintColor: Colors.transparent,
      foregroundColor: palette.textPrimary,
      elevation: 0,
      centerTitle: false,
    ),
    textTheme: TextTheme(
      titleMedium: const TextStyle(
        fontSize: 16,
        height: 1.4,
        fontWeight: FontWeight.w600,
      ),
      bodyMedium: TextStyle(
        fontSize: 14,
        height: 1.5,
        color: palette.textPrimary,
      ),
      bodySmall: TextStyle(
        fontSize: 12,
        height: 1.5,
        color: palette.textSecondary,
      ),
      labelSmall: TextStyle(
        fontSize: 11,
        height: 1.4,
        color: palette.textMuted,
      ),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: palette.bgSurface,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        borderSide: BorderSide(color: palette.borderDefault),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        borderSide: BorderSide(color: palette.borderDefault),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        borderSide: const BorderSide(color: AppColors.brandPrimary, width: 2),
      ),
    ),
    // 대화상자는 데스크톱 대화상자와 같은 모양을 쓴다. 표면색 패널에 기본 테두리를 두르고,
    // 제목은 굵은 18px, 설명은 보조 글자색 14px로 둔다. Material 기본값의 보랏빛 바탕과 큰 둥근 모서리는 앱의 다른 표면과 어긋난다
    dialogTheme: DialogThemeData(
      backgroundColor: palette.bgSurface,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(AppSizes.radiusDialog),
        side: BorderSide(color: palette.borderDefault),
      ),
      // 내용 폭에 맞춰 줄어들면 입력칸이 좁아진다. 데스크톱처럼 최대 너비까지 가로를 채운다
      constraints: const BoxConstraints.tightFor(
        width: AppSizes.dialogMaxWidth,
      ),
      insetPadding: const EdgeInsets.symmetric(
        horizontal: AppSizes.p16,
        vertical: AppSizes.p24,
      ),
      titleTextStyle: TextStyle(
        fontSize: 18,
        height: 1.5,
        fontWeight: FontWeight.w600,
        color: palette.textPrimary,
      ),
      contentTextStyle: TextStyle(
        fontSize: 14,
        height: 1.5,
        color: palette.textSecondary,
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size.fromHeight(AppSizes.minTouchTarget),
        backgroundColor: AppColors.brandPrimary,
        foregroundColor: Colors.white,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        ),
      ),
    ),
  );
}

/// 대화상자 버튼 줄의 취소 버튼. 데스크톱 대화상자처럼 테두리만 두른 보조 버튼으로 그린다
ButtonStyle dialogCancelButtonStyle(BuildContext context) =>
    OutlinedButton.styleFrom(
      minimumSize: const Size(64, AppSizes.minTouchTarget),
      foregroundColor: context.colors.textSecondary,
      side: BorderSide(color: context.colors.borderDefault),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
      ),
    );

/// 대화상자 버튼 줄의 확인 버튼. 테마의 [FilledButton]은 가로를 꽉 채우므로,
/// 그대로 두면 버튼 줄이 넘쳐 확인 버튼이 취소 아래로 내려간다. 글자 너비만 차지하게 한다
final dialogConfirmButtonStyle = FilledButton.styleFrom(
  minimumSize: const Size(64, AppSizes.minTouchTarget),
);

/// 대화상자 버튼 줄의 되돌릴 수 없는 확인 버튼(삭제 등). 데스크톱 Danger 버튼처럼 빨간 글자만 쓴다
ButtonStyle dialogDangerButtonStyle(BuildContext context) =>
    TextButton.styleFrom(
      minimumSize: const Size(64, AppSizes.minTouchTarget),
      foregroundColor: Theme.of(context).colorScheme.error,
    );

/// 식별자와 터미널에 쓰는 고정폭 스타일
TextStyle monoStyle({
  double fontSize = 12,
  Color? color,
  FontWeight? fontWeight,
}) => TextStyle(
  fontFamily: monoFontFamily,
  fontSize: fontSize,
  height: 1.4,
  color: color ?? AppColors.textSecondary,
  fontWeight: fontWeight,
);
