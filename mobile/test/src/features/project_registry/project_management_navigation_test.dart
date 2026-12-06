import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/board_screen.dart';
import 'package:kanvibe_mobile/src/features/notifications/presentation/notification_center_screen.dart';
import 'package:kanvibe_mobile/src/features/project_registry/presentation/registered_projects_screen.dart';

import '../../../support/fake_desktop.dart';

void main() {
  for (final destination in ['칸반', '리스트']) {
    testWidgets('$destination에서 프로젝트 관리를 열고 알림을 닫으면 같은 화면으로 돌아간다', (
      tester,
    ) async {
      await tester.binding.setSurfaceSize(phoneSize);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      final client = FakeDesktopClient(
        board: {
          'projects': [
            {'id': 'p1', 'name': 'kanvibe', 'repoPath': '/qa/kanvibe'},
          ],
          'tasks': {
            'todo': [
              {
                'id': 't1',
                'title': '탐색 복귀 확인',
                'status': 'todo',
                'projectId': 'p1',
              },
            ],
          },
        },
      );
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: phoneSize),
      );
      await tester.pumpAndSettle();
      if (destination == '리스트') {
        await tester.tap(find.byKey(const ValueKey('nav-list')));
        await tester.pumpAndSettle();
      }
      final header = find.descendant(
        of: find.byType(AppBar),
        matching: find.text(destination),
      );
      expect(header, findsOneWidget);
      await tester.tap(find.byType(DrawerButton));
      await tester.pumpAndSettle();
      final manage = find.text('프로젝트 관리');
      await tester.ensureVisible(manage);
      await tester.tap(manage);
      await tester.pumpAndSettle();
      expect(find.byType(RegisteredProjectsScreen), findsOneWidget);
      await tester.tap(find.byTooltip('알림'));
      await tester.pumpAndSettle();
      expect(find.byType(NotificationCenterScreen), findsOneWidget);
      await tester.tap(find.byType(CloseButton));
      await tester.pumpAndSettle();
      expect(find.byType(NotificationCenterScreen), findsNothing);
      expect(find.byType(RegisteredProjectsScreen), findsOneWidget);
      await tester.tap(find.byType(BackButton));
      await tester.pumpAndSettle();
      expect(header, findsOneWidget);
      expect(find.text('탐색 복귀 확인'), findsOneWidget);
    });
  }
}
