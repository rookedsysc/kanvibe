import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

enum AppShortcutScope { global, board, task }

enum AppShortcut {
  back('뒤로 가기', AppShortcutScope.global, 'Alt+ArrowLeft'),
  search('태스크 검색', AppShortcutScope.board, 'Mod+K'),
  paneChat('Pane 채팅', AppShortcutScope.task, 'Mod+Shift+J');

  const AppShortcut(this.label, this.scope, this.defaultChord);
  final String label;
  final AppShortcutScope scope;
  final String defaultChord;

  bool overlaps(AppShortcut other) =>
      scope == other.scope ||
      scope == AppShortcutScope.global ||
      other.scope == AppShortcutScope.global;
}

final shortcutTriggerKeys = <String, LogicalKeyboardKey>{
  for (var i = 0; i < 26; i++)
    String.fromCharCode(65 + i): LogicalKeyboardKey(97 + i),
  for (var i = 0; i < 10; i++) '$i': LogicalKeyboardKey(48 + i),
  '[': LogicalKeyboardKey.bracketLeft,
  ']': LogicalKeyboardKey.bracketRight,
  '/': LogicalKeyboardKey.slash,
  'ArrowLeft': LogicalKeyboardKey.arrowLeft,
  'ArrowRight': LogicalKeyboardKey.arrowRight,
  'ArrowUp': LogicalKeyboardKey.arrowUp,
  'ArrowDown': LogicalKeyboardKey.arrowDown,
  'Enter': LogicalKeyboardKey.enter,
  'Space': LogicalKeyboardKey.space,
  'Tab': LogicalKeyboardKey.tab,
  for (var i = 0; i < 12; i++)
    'F${i + 1}': LogicalKeyboardKey(LogicalKeyboardKey.f1.keyId + i),
};

bool usesCommandKey(TargetPlatform platform) =>
    platform == TargetPlatform.iOS || platform == TargetPlatform.macOS;

String? normalizeAppChord(String value) {
  final parts = value.split('+');
  final trigger = parts.removeLast();
  const modifiers = ['Mod', 'Alt', 'Shift'];
  if (!shortcutTriggerKeys.containsKey(trigger) ||
      parts.isEmpty ||
      parts.any((part) => !modifiers.contains(part)) ||
      parts.toSet().length != parts.length) {
    return null;
  }
  return [
    for (final mod in modifiers)
      if (parts.contains(mod)) mod,
    trigger,
  ].join('+');
}

bool isReservedAppChord(String chord, TargetPlatform platform) =>
    switch (platform) {
      TargetPlatform.macOS || TargetPlatform.iOS => {
        'Mod+Tab',
        'Mod+Space',
        'Mod+Q',
        'Mod+Shift+3',
        'Mod+Shift+4',
        'Mod+Shift+5',
      }.contains(chord),
      TargetPlatform.windows ||
      TargetPlatform.linux => {'Alt+Tab', 'Alt+F4'}.contains(chord),
      TargetPlatform.android => chord == 'Alt+Tab',
      TargetPlatform.fuchsia => false,
    };

String formatAppChord(String chord, TargetPlatform platform) =>
    chord.replaceFirst('Mod', usesCommandKey(platform) ? '⌘' : 'Ctrl');

SingleActivator appShortcutActivator(String chord, TargetPlatform platform) {
  final parts = chord.split('+');
  return SingleActivator(
    shortcutTriggerKeys[parts.last]!,
    control: parts.contains('Mod') && !usesCommandKey(platform),
    meta: parts.contains('Mod') && usesCommandKey(platform),
    alt: parts.contains('Alt'),
    shift: parts.contains('Shift'),
    includeRepeats: false,
  );
}

String? captureAppChord(KeyEvent event, TargetPlatform platform) {
  final keyboard = HardwareKeyboard.instance;
  final triggers = shortcutTriggerKeys.entries.where(
    (entry) => entry.value == event.logicalKey,
  );
  if (triggers.isEmpty) return null;
  final meta = usesCommandKey(platform);
  if (meta && keyboard.isControlPressed || !meta && keyboard.isMetaPressed) {
    return null;
  }
  return normalizeAppChord(
    [
      if (meta ? keyboard.isMetaPressed : keyboard.isControlPressed) 'Mod',
      if (keyboard.isAltPressed) 'Alt',
      if (keyboard.isShiftPressed) 'Shift',
      triggers.first.key,
    ].join('+'),
  );
}

final appShortcutsProvider =
    AsyncNotifierProvider<AppShortcuts, Map<AppShortcut, String>>(
      AppShortcuts.new,
      retry: (_, _) => null,
    );
final appShortcutStorageProvider = Provider(
  (ref) => const FlutterSecureStorage(),
);

class AppShortcuts extends AsyncNotifier<Map<AppShortcut, String>> {
  static const _key = 'kanvibe_device_app_shortcuts_v1';
  @override
  Future<Map<AppShortcut, String>> build() async {
    final raw = await ref.watch(appShortcutStorageProvider).read(key: _key);
    if (raw == null) return {};
    Object? decoded;
    try {
      decoded = jsonDecode(raw);
    } on FormatException {
      return {};
    }
    if (decoded is! Map) return {};
    final valid = <AppShortcut, String>{};
    for (final cmd in AppShortcut.values) {
      final stored = decoded[cmd.name];
      final normalized = stored is String ? normalizeAppChord(stored) : null;
      if (normalized != null) valid[cmd] = normalized;
    }
    return valid;
  }

  Future<void> _pending = Future.value();

  Future<void> save(
    AppShortcut? command,
    String? chord,
    TargetPlatform platform,
  ) {
    final write = _pending.then((_) async {
      final next = {...await future};
      if (command == null) {
        next.clear();
      } else {
        final canonical = normalizeAppChord(chord ?? command.defaultChord);
        if (canonical == null || isReservedAppChord(canonical, platform)) {
          throw const FormatException();
        }
        if (conflictingAppShortcut(next, command, canonical) != null) {
          throw StateError('conflict');
        }
        if (canonical == command.defaultChord) {
          next.remove(command);
        } else {
          next[command] = canonical;
        }
      }
      await ref
          .read(appShortcutStorageProvider)
          .write(
            key: _key,
            value: jsonEncode({
              for (final entry in next.entries) entry.key.name: entry.value,
            }),
          );
      if (ref.mounted) state = AsyncData(Map.unmodifiable(next));
    });
    _pending = write.then<void>((_) {}, onError: (Object _, StackTrace _) {});
    return write;
  }
}

AppShortcut? conflictingAppShortcut(
  Map<AppShortcut, String> saved,
  AppShortcut selected,
  String chord,
) {
  for (final other in AppShortcut.values) {
    if (other != selected &&
        other.overlaps(selected) &&
        (saved[other] ?? other.defaultChord) == chord) {
      return other;
    }
  }
  return null;
}

SingleActivator readAppActivator(
  Map<AppShortcut, String>? saved,
  AppShortcut cmd,
  TargetPlatform platform,
) => appShortcutActivator(saved?[cmd] ?? cmd.defaultChord, platform);
