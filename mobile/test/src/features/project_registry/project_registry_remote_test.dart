import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:kanvibe_mobile/src/features/connection/domain/saved_connections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:kanvibe_mobile/src/common/providers.dart';
import 'package:kanvibe_mobile/src/features/project_registry/application/project_registry_controller.dart';
import 'package:kanvibe_mobile/src/features/project_registry/presentation/project_registry_screen.dart';
import 'package:kanvibe_mobile/src/features/project_registry/presentation/registered_projects_screen.dart';

import '../ai_accounts/ai_test_support.dart';

Map<String, dynamic> scanResult() => {
  'success': true,
  'result': {
    'registered': ['Remote project'],
    'skipped': [],
    'errors': [],
    'worktreeTasks': [],
    'registeredWorktrees': [],
  },
};
void main() {
  testWidgets('홈에서 등록된 폴더를 표시하고 해당 호스트의 중복 등록을 막는다', (tester) async {
    final client = AiStreamClient((request) async {
      final query = request.url.queryParameters;
      final remote = query['sshHost'] == 'work';
      switch (request.url.pathSegments.last) {
        case 'board':
          return aiResponse({
            'success': true,
            'board': {
              'projects': [
                {'id': 'p', 'name': 'Repo', 'repoPath': '/home/dev/repo'},
              ],
              'tasks': [],
            },
          });
        case 'hosts':
          return aiResponse({
            'success': true,
            'hosts': ['work'],
          });
        default:
          return aiResponse({
            'success': true,
            if (query['includeHome'] == '1')
              'homeDirectory': remote ? '/srv/dev' : '/home/dev',
            'directories': query['path'] == '~' ? ['repo'] : [],
          });
      }
    });
    await mountAi(
      tester,
      const ProjectRegistryScreen(connection: fixturePc),
      client,
    );
    await tester.ensureVisible(find.text('repo'));
    expect(find.text('이미 등록됨'), findsOneWidget);
    await tester.tap(find.text('repo'));
    await tester.pumpAndSettle();
    expect(find.text('이미 등록됨'), findsOneWidget);
    expect(find.textContaining('이 폴더에서 등록할 수 있습니다'), findsNothing);
    expect(
      tester
          .widget<FilledButton>(find.byKey(const ValueKey('project-register')))
          .onPressed,
      isNull,
    );
    await tester.tap(find.text('이 PC의 로컬 폴더'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('work').last);
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('repo'));
    expect(find.text('이미 등록됨'), findsNothing);
  });

  testWidgets('데스크톱 A의 늦은 조회가 B의 선택과 등록 요청을 바꾸지 않는다', (tester) async {
    final lateA = Completer<http.Response>();
    final registered = <(String, String)>[];
    final client = AiStreamClient((req) async {
      if (req.url.path.endsWith('/hosts')) {
        return aiResponse({'hosts': [], 'success': true});
      }
      if (req.method == 'POST' && req.url.path.endsWith('/projects')) {
        expect(jsonDecode(req.body)['name'], 'B project');
        registered.add((req.url.host, jsonDecode(req.body)['path'] as String));
        return aiResponse({
          'success': true,
          'project': {'name': 'B project'},
        });
      }
      if (req.url.host == fixturePc.host) return lateA.future;
      return aiResponse({
        'success': true,
        'directories': req.url.queryParameters['path'] == '~' ? ['repo'] : [],
      });
    });
    final store = AiMemoryConnections()
      ..registry = SavedConnections(
        connections: const [fixturePc, otherPc],
        activeId: fixturePc.id,
      );
    final container = ProviderContainer(
      overrides: [
        desktopClientProvider.overrideWithValue(client),
        connectionStoreProvider.overrideWithValue(store),
      ],
    );
    addTearDown(container.dispose);
    addTearDown(client.close);
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: const MaterialApp(
          home: ProjectRegistryScreen(connection: fixturePc),
        ),
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text(fixturePc.displayName).first);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    await tester.tap(find.text(otherPc.displayName).last);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    lateA.complete(
      aiResponse({
        'success': true,
        'directories': ['A-only', 'repo'],
      }),
    );
    await tester.pumpAndSettle();
    expect(find.text('A-only'), findsNothing);
    await tester.ensureVisible(find.text('repo'));
    await tester.tap(find.text('repo'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey('project-name')),
      'B project',
    );
    await tester.tap(find.byKey(const ValueKey('project-register')));
    await tester.pumpAndSettle();
    expect(registered, [(otherPc.host, '~/repo')]);
  });

  test('호스트 전환은 경로를 초기화하고 이전 SSH 응답을 폐기한다', () async {
    final remote = Completer<http.Response>();
    final client = AiStreamClient(
      (request) async => request.url.queryParameters['sshHost'] == 'work'
          ? remote.future
          : aiResponse({
              'success': true,
              'directories': ['Local folder'],
            }),
    );
    final container = ProviderContainer(
      overrides: [
        desktopClientProvider.overrideWithValue(client),
        connectionStoreProvider.overrideWithValue(AiMemoryConnections()),
      ],
    );
    addTearDown(() {
      container.dispose();
      client.close();
    });
    final provider = projectRegistryProvider(fixturePc);
    container.listen(provider, (_, _) {});
    final controller = container.read(provider.notifier);
    await controller.browse('/local');
    final pending = controller.selectHost('work');
    await Future<void>.delayed(Duration.zero);
    await controller.selectHost(null);
    remote.complete(
      aiResponse({
        'success': true,
        'directories': ['Old remote'],
      }),
    );
    await pending;
    expect(container.read(provider).path, '~');
    expect(container.read(provider).sshHost, isNull);
    expect(container.read(provider).directories, ['Local folder']);
  });
  testWidgets('SSH 선택 후 원격 폴더를 등록하고 실패는 재시도할 수 있다', (tester) async {
    final scans = <Map<String, dynamic>>[];
    var fail = true;
    final client = AiStreamClient((request) async {
      if (request.url.path.endsWith('/hosts')) {
        return aiResponse({
          'success': true,
          'hosts': ['work'],
        });
      }
      if (request.method == 'POST') {
        scans.add(jsonDecode(request.body) as Map<String, dynamic>);
        return aiResponse(scanResult());
      }
      if (request.url.queryParameters['sshHost'] == 'work' && fail) {
        return aiResponse({
          'success': false,
          'error': 'SSH offline',
        }, status: 503);
      }
      return aiResponse({'success': true, 'directories': []});
    });
    await mountAi(
      tester,
      const ProjectRegistryScreen(connection: fixturePc),
      client,
    );
    await tester.tap(find.text('이 PC의 로컬 폴더'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));
    await tester.tap(find.text('work').last);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.textContaining('PC에 요청하지 못했습니다'), findsOneWidget);
    fail = false;
    await tester.tap(find.text('다시 시도'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('이 폴더에서 프로젝트 등록'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(scans, [
      {'rootPath': '~', 'sshHost': 'work'},
    ]);
    expect(find.text('Remote project'), findsOneWidget);
  });
  testWidgets('등록 삭제는 Git 보존과 태스크 등록 영향 안내 후에만 실행한다', (tester) async {
    var deleted = false;
    final client = AiStreamClient((request) async {
      if (request.method == 'DELETE') {
        deleted = true;
        return aiResponse({'success': true});
      }
      return aiResponse({
        'success': true,
        'board': {
          'projects': [
            {
              'id': 'p1',
              'name': 'Project',
              'repoPath': '/fixture/repo',
              'defaultBranch': 'main',
              'isWorktree': false,
            },
          ],
          'tasks': {},
        },
      });
    });
    await mountAi(
      tester,
      const RegisteredProjectsScreen(connection: fixturePc),
      client,
    );
    await tester.tap(find.byTooltip('프로젝트 등록 삭제'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));
    expect(find.textContaining('Git 저장소와 폴더는 보존'), findsOneWidget);
    expect(deleted, isFalse);
    await tester.tap(
      find.descendant(of: find.byType(AlertDialog), matching: find.text('삭제')),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 200));
    expect(deleted, isTrue);
    expect(find.text('등록된 프로젝트가 없습니다.'), findsOneWidget);
  });
}
