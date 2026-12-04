import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/board/presentation/board_screen.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/task_detail_screen.dart';

import '../../../support/fake_desktop.dart';

void main() {
  for (final width in [320.0, 390.0, 760.0, 1024.0, 1440.0]) {
    testWidgets('리스트 검색 결과와 실제 작업 상세의 분할 기준 $width', (tester) async {
      final size = Size(width, 844);
      await tester.binding.setSurfaceSize(size);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      final client = FakeDesktopClient(
        board: {
          'projects': [
            {'id': 'p', 'name': '프로젝트'},
          ],
          'tasks': {
            'todo': [
              {
                'id': 'a',
                'title': '첫 번째',
                'status': 'todo',
                'branchName': 'feat/other',
                'projectId': 'p',
              },
              {
                'id': 'b',
                'title': '두 번째',
                'status': 'todo',
                'branchName': 'fix/target',
                'projectId': 'p',
              },
            ],
          },
        },
      );
      await tester.pumpWidget(
        wrapWithApp(const BoardScreen(), client: client, size: size),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('nav-list')));
      await tester.pumpAndSettle();
      final query = find.byKey(const ValueKey('list-task-query'));
      await tester.enterText(query, 'fix/target');
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey('list-task-a')), findsNothing);
      await tester.tap(find.byKey(const ValueKey('list-task-b')));
      await tester.pumpAndSettle();
      final details = tester.widget<TaskDetailScreen>(
        find.byType(TaskDetailScreen),
      );
      expect(details.task.id, 'b');
      if (width < 768) {
        expect(query, findsNothing);
        await tester.binding.handlePopRoute();
        await tester.pumpAndSettle();
        expect(tester.widget<TextField>(query).controller!.text, 'fix/target');
        expect(find.byKey(const ValueKey('list-task-b')), findsOneWidget);
      } else {
        expect(query, findsOneWidget);
        expect(details.embedded, isTrue);
        expect(
          tester.getRect(query).right,
          lessThan(tester.getRect(find.byType(TaskDetailScreen)).left),
        );
      }
    });
  }
}
