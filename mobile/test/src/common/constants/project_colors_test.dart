import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/common/constants/project_colors.dart';
import 'package:kanvibe_mobile/src/features/board/data/board_snapshot.dart';
import 'package:kanvibe_mobile/src/features/board/domain/task_status.dart';

void main() {
  test('프로젝트 지정 색상을 상태 변경 후에도 유지한다', () {
    final snapshot = BoardSnapshot.fromJson({
      'projects': [
        {'id': 'p', 'name': 'Project', 'color': '#123456'},
      ],
      'tasks': {
        'todo': [
          {'id': 't', 'title': 'Task', 'status': 'todo', 'projectId': 'p'},
        ],
      },
    });
    final task = snapshot.tasksIn(TaskStatus.todo).single;
    expect(task.projectColor, '#123456');
    expect(task.withStatus(TaskStatus.done).projectColor, '#123456');
    expect(
      projectColor(task.projectName!, task.projectColor),
      const Color(0xFF123456),
    );
  });
  test('데스크탑 기본 팔레트와 밝고 어두운 배경의 대비를 따른다', () {
    expect(projectColor('A', null), const Color(0xFF93C5FD));
    expect(projectColor('A', 'invalid'), const Color(0xFF93C5FD));
    expect(projectTextColor(Colors.white), const Color(0xFF111827));
    expect(projectTextColor(Colors.black), Colors.white);
  });

  group('프로젝트 이름 글자색', () {
    const presets = [
      '#F9A8D4',
      '#93C5FD',
      '#86EFAC',
      '#C4B5FD',
      '#FDBA74',
      '#FDE047',
      '#5EEAD4',
      '#A5B4FC',
    ];
    double contrast(Color a, Color b) {
      final lighter = math.max(a.computeLuminance(), b.computeLuminance());
      final darker = math.min(a.computeLuminance(), b.computeLuminance());
      return (lighter + 0.05) / (darker + 0.05);
    }

    test('어두운 배경에서는 프로젝트 색을 그대로 쓴다', () {
      for (final color in presets) {
        for (final background in const [Color(0xFF111216), Color(0xFF1B1C20)]) {
          expect(
            projectNameColor('p', color, background),
            projectColor('p', color),
          );
        }
      }
    });

    test('밝은 배경에서는 파스텔 색을 대비 4.5:1까지 어둡게 한다', () {
      for (final color in presets) {
        for (final background in const [Colors.white, Color(0xFFF7F8FA)]) {
          final readable = projectNameColor('p', color, background);
          expect(readable, isNot(projectColor('p', color)), reason: color);
          expect(contrast(readable, background), greaterThanOrEqualTo(4.5));
        }
      }
    });

    test('어둡게 해도 색 계열을 유지하고 이미 어두운 색은 그대로 둔다', () {
      final yellow = projectNameColor('p', '#FDE047', Colors.white);
      expect(yellow.r > yellow.b && yellow.g > yellow.b, isTrue);
      expect(
        projectNameColor('p', '#1D4ED8', Colors.white),
        const Color(0xFF1D4ED8),
      );
    });
  });
}
