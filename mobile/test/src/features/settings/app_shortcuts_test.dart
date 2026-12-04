import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/settings/application/app_shortcuts.dart';
import 'package:kanvibe_mobile/src/features/settings/presentation/app_shortcut_settings_page.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUp(() => FlutterSecureStorage.setMockInitialValues({}));
  test('맥의 Command와 Linux의 Ctrl은 같은 저장 키를 사용한다', () {
    final mac = appShortcutActivator('Mod+Shift+K', TargetPlatform.macOS);
    final linux = appShortcutActivator('Mod+Shift+K', TargetPlatform.linux);
    expect(mac.meta, isTrue);
    expect(linux.control, isTrue);
    expect(isReservedAppChord('Mod+Shift+4', TargetPlatform.macOS), isTrue);
    expect(isReservedAppChord('Mod+Shift+4', TargetPlatform.linux), isFalse);
    expect(isReservedAppChord('Alt+Tab', TargetPlatform.android), isTrue);
    expect(isReservedAppChord('Mod+R', TargetPlatform.android), isFalse);
    expect(normalizeAppChord('Mod+/'), 'Mod+/');
  });
  test('화면이 다른 단축키는 공존하고 전역 충돌은 거부한다', () async {
    final container = ProviderContainer();
    addTearDown(container.dispose);
    final notifier = container.read(appShortcutsProvider.notifier);
    await notifier.save(AppShortcut.search, 'Mod+Y', TargetPlatform.linux);
    await notifier.save(AppShortcut.paneChat, 'Mod+Y', TargetPlatform.linux);
    await expectLater(
      notifier.save(AppShortcut.back, 'Mod+Y', TargetPlatform.linux),
      throwsStateError,
    );
    final restarted = ProviderContainer();
    addTearDown(restarted.dispose);
    expect(await restarted.read(appShortcutsProvider.future), {
      AppShortcut.search: 'Mod+Y',
      AppShortcut.paneChat: 'Mod+Y',
    });
    await notifier.save(null, null, TargetPlatform.linux);
    expect(await container.read(appShortcutsProvider.future), isEmpty);
  });
  testWidgets('녹화 키는 적용 전까지 저장하지 않고 취소할 수 있다', (tester) async {
    final container = ProviderContainer();
    addTearDown(container.dispose);
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: const MaterialApp(home: AppShortcutSettingsPage()),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.textContaining('Ctrl+K').last);
    await tester.pumpAndSettle();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyY);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pump();
    expect(find.text('Ctrl+Y'), findsOneWidget);
    expect(await container.read(appShortcutsProvider.future), isEmpty);
    await tester.tap(find.text('취소'));
    await tester.pumpAndSettle();
    expect(await container.read(appShortcutsProvider.future), isEmpty);
  });
}
