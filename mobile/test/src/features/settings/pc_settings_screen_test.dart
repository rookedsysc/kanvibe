import 'dart:convert';
import 'dart:async';

import 'package:http/http.dart' as http;

import 'package:flutter/material.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_client.dart';
import 'package:kanvibe_mobile/src/common/network/desktop_connection.dart';
import 'package:kanvibe_mobile/src/features/settings/presentation/pc_settings_screen.dart';

import '../ai_accounts/ai_test_support.dart';
import 'pc_settings_controller_test.dart' show pcSettings;

class _PcSettingsClient extends AiStreamClient {
  _PcSettingsClient(Future<http.Response> Function(http.Request) handler)
    : super((request) async {
        if (request.method == 'GET' &&
            request.url.path.endsWith('/sync/status')) {
          return aiResponse({
            'success': true,
            'status': {
              'phase': 'idle',
              'isRunning': false,
              'completedStages': 0,
              'reviewNeeded': false,
              'boardUpdated': false,
              'error': null,
            },
          });
        }
        return handler(request);
      });

  @override
  DesktopEventStream openEventStream(DesktopConnection connection) {
    final events = StreamController<Map<String, dynamic>>();
    return DesktopEventStream(
      events: events.stream,
      onClose: events.close,
      readCloseCode: () => null,
    );
  }
}

void main() {
  setUp(() => FlutterSecureStorage.setMockInitialValues({}));

  testWidgets('설정에서 세션별 터미널 콤보를 편집한다', (tester) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    FlutterSecureStorage.setMockInitialValues({});
    final client = _PcSettingsClient(
      (_) async => aiResponse({'success': true, 'settings': pcSettings()}),
    );
    await mountAi(tester, const PcSettingsScreen(), client);
    final category = find.byKey(const ValueKey('settings-category-shortcuts'));
    await tester.ensureVisible(category);
    await tester.tap(category);
    await tester.pumpAndSettle();
    final segments = [
      for (final session in ['tmux', 'zellij', 'herdr', 'terminal'])
        find.byKey(ValueKey('shortcut-session-$session')),
    ];
    final firstSegment = tester.getRect(segments.first);
    for (final segment in segments) {
      expect(segment, findsOneWidget);
      final bounds = tester.getRect(segment);
      expect(bounds.width, closeTo(firstSegment.width, 1));
      expect(bounds.top, firstSegment.top);
      expect(bounds.height, greaterThanOrEqualTo(44));
    }
    expect(find.text('입력 바 미리보기'), findsOneWidget);
    await tester.tap(find.text('콤보 추가'));
    await tester.pumpAndSettle();
    expect(find.byType(TextField), findsNWidgets(2));
    expect(find.byKey(const ValueKey('nav-settings')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('settings-combos-back')));
    await tester.pumpAndSettle();
    expect(find.text('입력 바 미리보기'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('settings-index-back')));
    await tester.pumpAndSettle();
    expect(category, findsOneWidget);
  });

  testWidgets('320px 동기화 화면의 단일 헤더와 첫 화면 검토 행', (tester) async {
    tester.view.physicalSize = const Size(320, 568);
    tester.view.devicePixelRatio = 1;
    tester.view.padding = const FakeViewPadding(top: 24, bottom: 24);
    addTearDown(tester.view.resetPadding);
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final client = _PcSettingsClient(
      (_) async => aiResponse(pcSettings(enabled: false)),
    );
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.tap(find.byKey(const ValueKey('settings-category-sync')));
    await tester.pumpAndSettle();
    expect(find.byType(AppBar), findsOneWidget);
    expect(find.byTooltip('새로고침'), findsOneWidget);
    expect(find.text('동기화'), findsOneWidget);
    expect(find.text('워크트리 및 병합된 PR 검토').hitTestable(), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('settings-index-back')));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('settings-category-sync')),
      findsOneWidget,
    );
  });

  testWidgets('모바일 일반 설정에서 현재 테마를 보고 같은 행에서 변경한다', (tester) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final client = _PcSettingsClient((_) async => aiResponse(pcSettings()));
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.tap(find.byKey(const ValueKey('settings-category-general')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('시스템 설정 따르기'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('다크'));
    await tester.pumpAndSettle();
    expect(find.text('다크'), findsOneWidget);
    expect(
      (await const FlutterSecureStorage().readAll()).values.single,
      contains('"theme":"dark"'),
    );
    await tester.tap(find.text('화면 및 언어'));
    await tester.pumpAndSettle();
    expect(find.text('언어'), findsOneWidget);
  });

  testWidgets(
    '390px settings index opens a category and preserves sync and Vim preferences',
    (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      var enabled = false;
      var minutes = 10;
      var vim = false;
      final client = _PcSettingsClient((request) async {
        if (request.url.path.endsWith('change-targets')) {
          return aiResponse({
            'success': true,
            'targets': {'taskCount': 0, 'liveSessionCount': 0, 'sshHosts': []},
          });
        }
        if (request.method == 'PATCH') {
          final body = jsonDecode(request.body) as Map;
          if (body['backgroundSync'] case final Map sync) {
            enabled = sync['isEnabled'] as bool;
            minutes = (sync['intervalMs'] as int) ~/ 60000;
          }
          if (body['isVimModeEnabled'] case final bool value) vim = value;
        }
        final result = pcSettings(enabled: enabled, minutes: minutes);
        (result['settings'] as Map)['isVimModeEnabled'] = vim;
        return aiResponse(result);
      });
      await mountAi(tester, const PcSettingsScreen(), client);
      await tester.pumpAndSettle();
      expect(find.text('환경설정'), findsOneWidget);
      expect(find.text('연결 및 계정'), findsOneWidget);
      expect(find.text('기기 설정'), findsNothing);
      expect(
        tester.getTopLeft(find.text('모바일 연결')).dy,
        lessThan(tester.getTopLeft(find.text('AI 계정')).dy),
      );
      Future<void> open(String id) async {
        await tester.tap(find.byKey(ValueKey('settings-category-$id')));
        await tester.pumpAndSettle();
      }

      Future<void> back() async {
        await tester.tap(find.byKey(const ValueKey('settings-index-back')));
        await tester.pumpAndSettle();
      }

      await open('sync');
      final field = find.byType(TextFormField);
      expect(tester.widget<TextFormField>(field).enabled, isFalse);
      expect(tester.widget<TextFormField>(field).controller!.text, '10');
      expect(find.text('지금 동기화'), findsOneWidget);
      await tester.tap(find.text('자동 동기화'));
      await tester.pumpAndSettle();
      expect(tester.widget<TextFormField>(field).enabled, isTrue);
      await tester.enterText(field, '1441');
      await tester.pump();
      expect(find.text('1분에서 1440분 사이로 입력해 주세요.'), findsOneWidget);
      await tester.enterText(field, '1440');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pumpAndSettle();
      expect(minutes, 1440);
      await tester.tap(find.text('자동 동기화'));
      await tester.pumpAndSettle();
      await back();
      await open('sync');
      expect(tester.widget<TextFormField>(field).enabled, isFalse);
      expect(tester.widget<TextFormField>(field).controller!.text, '1440');
      await back();
      await open('general');
      final toggle = find.byKey(const ValueKey('settings-vim-toggle'));
      await tester.ensureVisible(toggle);
      await tester.tap(toggle);
      await tester.pumpAndSettle();
      expect(vim, isTrue);
      await back();
      await open('general');
      expect(tester.widget<SwitchListTile>(toggle).value, isTrue);
    },
  );

  testWidgets('초기 설정 대기와 조회 실패 재시도를 표시한다', (tester) async {
    final pending = Completer<http.Response>();
    var first = true;
    final client = _PcSettingsClient((request) async {
      if (request.url.path.endsWith('change-targets')) {
        return aiResponse({
          'success': true,
          'targets': {'taskCount': 0, 'liveSessionCount': 0, 'sshHosts': []},
        });
      }
      if (first) return pending.future;
      return aiResponse(pcSettings());
    });
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 350));
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    pending.complete(
      aiResponse({'success': false, 'error': 'settings offline'}, status: 503),
    );
    await tester.pumpAndSettle();
    expect(find.text('settings offline'), findsOneWidget);
    first = false;
    await tester.tap(find.text('다시 시도'));
    await tester.pumpAndSettle();
    expect(find.text('새 태스크 기본 세션'), findsOneWidget);
  });

  testWidgets('PC 기본 세션과 유효한 주기를 저장하고 범위 밖 주기는 보내지 않는다', (tester) async {
    final writes = <Map<String, dynamic>>[];
    final client = _PcSettingsClient((request) async {
      if (request.url.path.endsWith('change-targets')) {
        return aiResponse({
          'success': true,
          'targets': {'taskCount': 0, 'liveSessionCount': 0, 'sshHosts': []},
        });
      }
      if (request.method == 'PATCH') {
        final body = jsonDecode(request.body) as Map<String, dynamic>;
        writes.add(body);
        return aiResponse(
          pcSettings(
            type: body['defaultSessionType'] as String? ?? 'herdr',
            minutes: 5,
          ),
        );
      }
      return aiResponse(pcSettings());
    });
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.pumpAndSettle();
    final dropdown = find
        .byWidgetPredicate((widget) => widget is DropdownButtonFormField)
        .first;
    await tester.tap(dropdown);
    await tester.pumpAndSettle();
    await tester.tap(find.text('tmux').last);
    await tester.pumpAndSettle();
    expect(writes.single, {'defaultSessionType': 'tmux'});
    await tester.tap(find.byKey(const ValueKey('settings-category-sync')));
    await tester.pumpAndSettle();
    final interval = find.byType(TextFormField);
    await tester.enterText(interval, '0');
    await tester.pump();
    await tester.tap(find.text('주기 저장'));
    await tester.pump();
    expect(find.text('1분에서 1440분 사이로 입력해 주세요.'), findsOneWidget);
    expect(writes.length, 1);
    await tester.enterText(interval, '5');
    await tester.pump();
    await tester.tap(find.text('주기 저장'));
    await tester.pumpAndSettle();
    expect(writes.last, {
      'backgroundSync': {'isEnabled': true, 'intervalMs': 300000},
    });
    expect(tester.takeException(), isNull);
  });

  testWidgets('일괄 변경은 종료 선택과 대상 개수를 확인한 다음 실행한다', (tester) async {
    tester.view.physicalSize = const Size(900, 1800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    Map<String, dynamic>? sent;
    final client = _PcSettingsClient((request) async {
      if (request.url.path.endsWith('change-targets')) {
        return aiResponse({
          'success': true,
          'targets': {
            'taskCount': 2,
            'liveSessionCount': 3,
            'sshHosts': [null, 'work'],
          },
        });
      }
      if (request.url.path.endsWith('change-all')) {
        sent = jsonDecode(request.body) as Map<String, dynamic>;
        return aiResponse({
          'success': true,
          'result': {'changedCount': 1, 'failedCount': 1},
        });
      }
      return aiResponse(pcSettings());
    });
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.pumpAndSettle();
    final bulk = find.text('기존 세션 일괄 변경');
    final vim = find.byKey(const ValueKey('settings-vim-toggle'));
    expect(tester.getTopLeft(bulk).dy, lessThan(tester.getTopLeft(vim).dy));
    expect(find.text('기존 세션 종료'), findsNothing);
    await tester.tap(bulk);
    await tester.pumpAndSettle();
    await tester.tap(find.text('기존 세션 종료'));
    await tester.tap(find.text('변경 내용 확인'));
    await tester.pumpAndSettle();
    expect(sent, isNull);
    expect(find.textContaining('2개 태스크를 herdr'), findsOneWidget);
    expect(find.textContaining('종료합니다'), findsOneWidget);
    await tester.tap(find.text('일괄 변경'));
    await tester.pumpAndSettle();
    expect(sent, {'sessionType': 'herdr', 'shouldCloseExistingSessions': true});
    expect(find.text('1개 변경 · 1개 실패'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('수동 동기화 실패 후 재시도 결과를 표시한다', (tester) async {
    tester.view.physicalSize = const Size(900, 1800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    var fail = true;
    final client = _PcSettingsClient((request) async {
      if (request.method == 'POST') {
        return fail
            ? aiResponse({
                'success': false,
                'error': 'sync failed',
              }, status: 500)
            : aiResponse({
                'success': true,
                'status': {
                  'phase': 'completed',
                  'isRunning': false,
                  'completedStages': 3,
                  'reviewNeeded': true,
                  'boardUpdated': true,
                  'error': null,
                },
              });
      }
      if (request.url.path.endsWith('/sync/status')) {
        return aiResponse({
          'success': true,
          'status': {
            'phase': 'idle',
            'isRunning': false,
            'completedStages': 0,
            'reviewNeeded': false,
            'boardUpdated': false,
            'error': null,
          },
        });
      }
      if (request.url.path.endsWith('change-targets')) {
        return aiResponse({
          'success': true,
          'targets': {'taskCount': 0, 'liveSessionCount': 0, 'sshHosts': []},
        });
      }
      return aiResponse(pcSettings());
    });
    await mountAi(tester, const PcSettingsScreen(), client);
    await tester.tap(find.byKey(const ValueKey('settings-category-sync')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('지금 동기화'));
    await tester.pumpAndSettle();
    expect(find.text('sync failed'), findsOneWidget);
    fail = false;
    await tester.tap(find.text('다시 시도'));
    await tester.pumpAndSettle();
    expect(find.text('동기화 완료 · 탐지 항목을 눌러 결과를 확인하세요.'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
