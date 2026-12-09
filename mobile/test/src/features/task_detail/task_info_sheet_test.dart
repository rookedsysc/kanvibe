import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/board/domain/board_task.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';
import 'package:kanvibe_mobile/src/features/task_detail/presentation/widgets/task_info_sheet.dart';

void main() {
  testWidgets(
    'dock overview shows the description under its label without a memo editor',
    (tester) async {
      var editCount = 0;
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: TaskInfoSheet(
              task: const BoardTask(
                id: 'described',
                title: 'Described task',
                status: TaskStatus.progress,
                description: '설명 본문',
              ),
              isDockPanel: true,
              onEdit: () => editCount++,
            ),
          ),
        ),
      );

      expect(find.text('설명'), findsOneWidget);
      expect(find.text('설명 본문'), findsOneWidget);
      expect(find.byType(TextField), findsNothing);
      expect(find.text('메모 저장'), findsNothing);
      expect(find.text('작업 메모'), findsNothing);

      await tester.tap(find.text('정보 수정'));
      expect(editCount, 1);
    },
  );
}
