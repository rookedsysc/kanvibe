import 'app_shortcut_settings_page.dart';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_colors.dart';
import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../application/device_preferences_controller.dart';
import '../domain/device_preferences.dart';

class DevicePreferencesScreen extends ConsumerWidget {
  const DevicePreferencesScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final preferences = ref.watch(devicePreferencesProvider);
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('화면 및 언어'))),
      body: SafeArea(
        child: preferences.when(
          loading: () => const Center(child: CircularProgressIndicator()),
          error: (_, _) => Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(context.tr('설정을 불러오지 못했습니다.')),
                TextButton(
                  onPressed: () => ref.invalidate(devicePreferencesProvider),
                  child: Text(context.tr('다시 시도')),
                ),
              ],
            ),
          ),
          data: (state) => Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 560),
              child: ListView(
                padding: const EdgeInsets.all(AppSizes.p16),
                children: [
                  Text(
                    context.tr('이 기기에만 적용됩니다. 연결된 PC 설정은 바뀌지 않습니다.'),
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: const Icon(Icons.keyboard_outlined),
                    title: Text(context.tr('앱 단축키')),
                    trailing: const Icon(Icons.chevron_right),
                    onTap: () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => const AppShortcutSettingsPage(),
                      ),
                    ),
                  ),
                  const SizedBox(height: AppSizes.p24),
                  Text(
                    context.tr('화면 테마'),
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                  const SizedBox(height: AppSizes.p8),
                  RadioGroup<AppThemePreference>(
                    groupValue: state.preferences.theme,
                    onChanged: (theme) {
                      if (theme == null || state.isSaving) return;
                      _showSaveResult(
                        context,
                        ref
                            .read(devicePreferencesProvider.notifier)
                            .setTheme(theme),
                      );
                    },
                    child: Column(
                      children: [
                        for (final theme in AppThemePreference.values)
                          Semantics(
                            identifier: 'theme-${theme.name}',
                            child: RadioListTile<AppThemePreference>(
                              value: theme,
                              enabled: !state.isSaving,
                              title: Text(context.tr(_themeLabels[theme]!)),
                              tileColor: context.colors.bgSurface,
                            ),
                          ),
                      ],
                    ),
                  ),
                  const SizedBox(height: AppSizes.p24),
                  Text(
                    context.tr('언어'),
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                  const SizedBox(height: AppSizes.p8),
                  RadioGroup<AppLanguage>(
                    groupValue: state.preferences.language,
                    onChanged: (language) {
                      if (language == null || state.isSaving) return;
                      _showSaveResult(
                        context,
                        ref
                            .read(devicePreferencesProvider.notifier)
                            .setLanguage(language),
                      );
                    },
                    child: Column(
                      children: [
                        for (final language in AppLanguage.values)
                          Semantics(
                            identifier: 'language-${language.name}',
                            child: RadioListTile<AppLanguage>(
                              value: language,
                              enabled: !state.isSaving,
                              title: Text(_languageLabels[language]!),
                              tileColor: context.colors.bgSurface,
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (state.isSaving) ...[
                    const SizedBox(height: AppSizes.p16),
                    Semantics(
                      liveRegion: true,
                      child: Text(context.tr('저장 중…')),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class DeviceThemeSetting extends ConsumerWidget {
  const DeviceThemeSetting({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final preferences = ref.watch(devicePreferencesProvider);
    final state = preferences.value;
    final tile = ListTile(
      contentPadding: EdgeInsets.zero,
      leading: const Icon(Icons.palette_outlined),
      title: Text(context.tr('화면 테마')),
      trailing: preferences.hasError
          ? IconButton(
              tooltip: context.tr('다시 시도'),
              onPressed: () => ref.invalidate(devicePreferencesProvider),
              icon: const Icon(Icons.refresh),
            )
          : state == null
          ? null
          : Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(context.tr(_themeLabels[state.preferences.theme]!)),
                const Icon(Icons.arrow_drop_down),
              ],
            ),
    );
    if (state == null || preferences.hasError) return tile;
    return PopupMenuButton<AppThemePreference>(
      enabled: !state.isSaving,
      initialValue: state.preferences.theme,
      tooltip: context.tr('화면 테마'),
      itemBuilder: (context) => [
        for (final theme in AppThemePreference.values)
          PopupMenuItem(
            value: theme,
            child: Text(context.tr(_themeLabels[theme]!)),
          ),
      ],
      onSelected: (theme) => _showSaveResult(
        context,
        ref.read(devicePreferencesProvider.notifier).setTheme(theme),
      ),
      child: tile,
    );
  }
}

Future<void> _showSaveResult(BuildContext context, Future<bool> action) async {
  final saved = await action;
  if (saved || !context.mounted) return;
  ScaffoldMessenger.of(context).showSnackBar(
    SnackBar(content: Text(context.tr('설정을 저장하지 못했습니다. 다시 시도해 주세요.'))),
  );
}

const _themeLabels = {
  AppThemePreference.system: '시스템 설정 따르기',
  AppThemePreference.light: '라이트',
  AppThemePreference.dark: '다크',
};

const _languageLabels = {
  AppLanguage.ko: '한국어',
  AppLanguage.en: 'English',
  AppLanguage.zh: '中文',
};
