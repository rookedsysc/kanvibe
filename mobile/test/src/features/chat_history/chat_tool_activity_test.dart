import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_history.dart';
import 'package:kanvibe_mobile/src/features/chat_history/domain/chat_tool_run_summary.dart';
import 'package:kanvibe_mobile/src/features/chat_history/presentation/shell_command_highlight.dart';

ChatMessage tool(Map<String, dynamic>? activity, {List<Object>? files}) =>
    ChatMessage.fromJson({
      'role': 'tool',
      'fullText': 'x',
      'toolActivity': ?activity,
      'files': ?files,
    });

void main() {
  group('셸 명령 강조', () {
    List<(String, ShellHighlightClass)> colored(String command) => [
      for (final span in highlightShellCommand(command))
        if (span.highlightClass case final highlightClass?)
          (span.text, highlightClass),
    ];
    String joined(String command) =>
        highlightShellCommand(command).map((span) => span.text).join();
    List<String> commands(String command) => [
      for (final (text, highlightClass) in colored(command))
        if (highlightClass == ShellHighlightClass.command) text,
    ];

    test('명령·옵션·문자열·변수·연산자·주석에 역할을 붙인다', () {
      const command =
          r'git log --oneline | head -5 > "out.txt" && echo $HOME # c';
      expect(colored(command), [
        ('git', ShellHighlightClass.command),
        ('--oneline', ShellHighlightClass.option),
        ('|', ShellHighlightClass.muted),
        ('head', ShellHighlightClass.command),
        ('-5', ShellHighlightClass.option),
        ('>', ShellHighlightClass.muted),
        ('"out.txt"', ShellHighlightClass.string),
        ('&&', ShellHighlightClass.muted),
        ('echo', ShellHighlightClass.command),
        (r'$HOME', ShellHighlightClass.variable),
        ('# c', ShellHighlightClass.muted),
      ]);
      expect(joined(command), command);
    });

    test('감싸기 명령과 대입 뒤의 단어도 명령으로 본다', () {
      expect(commands('FOO=1 sudo env A=b cargo test; cd /tmp'), [
        'sudo',
        'env',
        'cargo',
        'cd',
      ]);
    });

    test('줄과 명령 치환마다 새 명령이 시작한다', () {
      expect(commands('ls\nmake build 2>&1\necho "\$(date)" \$(whoami)'), [
        'ls',
        'make',
        'echo',
        'whoami',
      ]);
    });

    test('닫히지 않은 따옴표와 이스케이프도 원문을 유지한다', () {
      for (final command in [
        'echo "unterminated',
        "echo 'a",
        r'printf a\ b\',
        r'\',
        '한글 경로 "값"',
      ]) {
        expect(joined(command), command);
      }
      expect(highlightShellCommand(''), isEmpty);
    });
  });

  group('도구 활동', () {
    test('종류·대상·명령·결과 위치를 읽고 모르는 종류는 기타로 본다', () {
      final activity = ChatToolActivity.tryParse({
        'kind': 'shell',
        'subject': 'git log',
        'commands': ['git log', 3],
        'outputStart': 10,
      })!;
      expect(activity.kind, ChatToolKind.shell);
      expect(activity.subject, 'git log');
      expect(activity.commands, ['git log']);
      expect(activity.outputStart, 10);
      expect(
        ChatToolActivity.tryParse({'kind': 'mystery'})!.kind,
        ChatToolKind.other,
      );
      expect(ChatToolActivity.tryParse('broken'), isNull);
    });

    test('결과 위치는 UTF-8 바이트 기준이다', () {
      const fullText = '한글 명령\n\n결과';
      final activity = ChatToolActivity(
        kind: ChatToolKind.shell,
        outputStart: utf8.encode('한글 명령\n\n').length,
      );
      expect(activity.outputOf(fullText), '결과');
      expect(
        const ChatToolActivity(
          kind: ChatToolKind.shell,
          outputStart: 999,
        ).outputOf(fullText),
        '',
      );
    });

    test('묶음 요약은 파일을 한 번만 세고 활동이 없는 도구는 기타로 센다', () {
      final summary = ChatToolRunSummary.of([
        tool({
          'kind': 'shell',
          'commands': ['ls', 'pwd'],
        }),
        tool({'kind': 'shell'}),
        tool({'kind': 'edit', 'subject': 'a.rs'}),
        tool(
          {'kind': 'write'},
          files: [
            {'path': 'a.rs', 'change': 'modified'},
            {'path': 'b.rs', 'change': 'created'},
          ],
        ),
        tool({'kind': 'read', 'subject': 'c.rs'}),
        tool({'kind': 'read', 'subject': 'c.rs'}),
        tool({'kind': 'read'}),
        tool({'kind': 'search', 'subject': 'foo'}),
        tool(null),
        ChatMessage.fromJson({'role': 'reasoning', 'text': '생각'}),
      ]);
      expect(summary.commandCount, 3);
      expect(summary.editedFileCount, 2);
      expect(summary.readFileCount, 1);
      expect(summary.searchCount, 1);
      expect(summary.otherToolCount, 2);
    });
  });
}
