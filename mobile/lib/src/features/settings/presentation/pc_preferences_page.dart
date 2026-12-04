import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../common/constants/app_sizes.dart';
import '../../../common/l10n/app_localizations.dart';
import '../../../common/providers.dart';
import '../../task_create/domain/session_type.dart';
import '../application/pc_settings_controller.dart';
import 'widgets/bulk_session_change_section.dart';
import 'device_preferences_screen.dart';
import 'widgets/pc_sync_section.dart';
import 'widgets/pc_request_failure.dart';

class PcPreferencesPage extends ConsumerStatefulWidget {
  const PcPreferencesPage({
    super.key,
    this.sync = false,
    this.onBackToSettings,
  });
  final bool sync;
  final VoidCallback? onBackToSettings;
  @override
  ConsumerState<PcPreferencesPage> createState() => _PcPreferencesPageState();
}

class _PcPreferencesPageState extends ConsumerState<PcPreferencesPage> {
  final _interval = TextEditingController();
  final _form = GlobalKey<FormState>();
  bool _dirty = false;
  @override
  void initState() {
    super.initState();
    ref.listenManual(pcSettingsProvider, (_, next) {
      final value = next.value;
      if (value != null && !value.isSaving && !_dirty) {
        _interval.text = value.settings.intervalMinutes.toString();
      }
    }, fireImmediately: true);
  }

  @override
  void dispose() {
    _interval.dispose();
    super.dispose();
  }

  Future<void> _saveInterval() async {
    if (!_form.currentState!.validate()) return;
    final saved = await ref
        .read(pcSettingsProvider.notifier)
        .save(intervalMinutes: int.parse(_interval.text));
    if (mounted && saved) setState(() => _dirty = false);
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(connectionControllerProvider, (previous, next) {
      if (previous?.value?.activeId != next.value?.activeId) {
        _dirty = false;
        _interval.clear();
      }
    });
    final settings = ref.watch(pcSettingsProvider);
    final isOperating = ref.watch(
      pcOperationsProvider.select((value) => value.isLoading),
    );
    final connection = ref
        .watch(connectionControllerProvider)
        .value
        ?.activeConnection;
    return Scaffold(
      appBar: AppBar(
        automaticallyImplyLeading: false,
        toolbarHeight: 44,
        titleSpacing: widget.onBackToSettings == null ? null : 6,
        title: widget.onBackToSettings == null
            ? Text(context.tr(widget.sync ? '동기화' : '일반'))
            : TextButton.icon(
                key: const ValueKey('settings-index-back'),
                icon: const Icon(Icons.arrow_back_ios_new, size: 16),
                label: Text(context.tr('설정')),
                onPressed: widget.onBackToSettings,
              ),
        actions: [
          IconButton(
            tooltip: context.tr('새로고침'),
            onPressed: () => ref.invalidate(pcSettingsProvider),
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 840),
            child: settings.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) => PcRequestFailure(
                error: error,
                onRetry: () => ref.invalidate(pcSettingsProvider),
              ),
              data: (value) {
                if (widget.sync) {
                  return PcSyncSection(
                    showPageTitle: widget.onBackToSettings != null,
                    state: value,
                    interval: _interval,
                    form: _form,
                    dirty: _dirty,
                    edit: () => setState(() => _dirty = true),
                    save: _saveInterval,
                  );
                }
                final busy = value.isSaving || isOperating;
                return ListView(
                  padding: const EdgeInsets.all(AppSizes.p16),
                  children: [
                    if (widget.onBackToSettings != null)
                      Text(
                        context.tr('일반'),
                        style: Theme.of(context).textTheme.headlineSmall,
                      ),
                    const DeviceThemeSetting(),
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      leading: const Icon(Icons.language),
                      title: Text(context.tr('화면 및 언어')),
                      trailing: const Icon(Icons.chevron_right),
                      onTap: () => Navigator.of(context).push(
                        MaterialPageRoute<void>(
                          builder: (_) => const DevicePreferencesScreen(),
                        ),
                      ),
                    ),
                    const SizedBox(height: AppSizes.p16),
                    Text(
                      connection?.displayName ?? context.tr('연결된 PC'),
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: AppSizes.p8),
                    Text(context.tr('이 설정은 선택한 PC의 데스크탑과 모바일에 함께 적용됩니다.')),
                    const SizedBox(height: AppSizes.p16),
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(AppSizes.p16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Semantics(
                              identifier: 'pc-default-session',
                              child: DropdownButtonFormField<SessionType>(
                                key: ValueKey(
                                  value.settings.defaultSessionType,
                                ),
                                initialValue: value.settings.defaultSessionType,
                                decoration: InputDecoration(
                                  labelText: context.tr('새 태스크 기본 세션'),
                                ),
                                items: [
                                  for (final type in SessionType.values)
                                    DropdownMenuItem(
                                      value: type,
                                      child: Text(type.wireValue),
                                    ),
                                ],
                                onChanged: busy
                                    ? null
                                    : (type) {
                                        if (type != null) {
                                          ref
                                              .read(pcSettingsProvider.notifier)
                                              .save(defaultSessionType: type);
                                        }
                                      },
                              ),
                            ),
                            ListTile(
                              contentPadding: EdgeInsets.zero,
                              title: Text(context.tr('기존 세션 일괄 변경')),
                              trailing: const Icon(Icons.chevron_right),
                              onTap: busy
                                  ? null
                                  : () => showDialog<void>(
                                      context: context,
                                      builder: (context) => AlertDialog(
                                        scrollable: true,
                                        content:
                                            const BulkSessionChangeSection(),
                                        actions: [
                                          TextButton(
                                            onPressed: () =>
                                                Navigator.of(context).pop(),
                                            child: Text(context.tr('닫기')),
                                          ),
                                        ],
                                      ),
                                    ),
                            ),
                            Semantics(
                              identifier: 'pc-vim-mode',
                              child: SwitchListTile.adaptive(
                                key: const ValueKey('settings-vim-toggle'),
                                contentPadding: EdgeInsets.zero,
                                title: Text(context.tr('Vim 키 바인딩 켜기')),
                                subtitle: Text(
                                  context.tr(
                                    '칸반에서 H·J·K·L로 이동하고 /로 작업을 검색합니다.',
                                  ),
                                ),
                                value: value.settings.isVimModeEnabled ?? false,
                                onChanged:
                                    busy ||
                                        value.settings.isVimModeEnabled == null
                                    ? null
                                    : (enabled) => ref
                                          .read(pcSettingsProvider.notifier)
                                          .save(isVimModeEnabled: enabled),
                              ),
                            ),
                            if (value.error != null)
                              Padding(
                                padding: const EdgeInsets.only(
                                  top: AppSizes.p8,
                                ),
                                child: Text(
                                  context.tr(pcRequestError(value.error)),
                                  style: TextStyle(
                                    color: Theme.of(context).colorScheme.error,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                    const SizedBox(height: AppSizes.p16),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}
