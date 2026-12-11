import 'package:flutter_test/flutter_test.dart';

/// 폰의 터미널 줄은 탭과 pane을 한 줄에 두어 옆으로 넘친다. 사용자처럼 밀어서 꺼낸 뒤 누른다
Future<void> tapInTerminalStrip(WidgetTester tester, Finder target) async {
  await tester.ensureVisible(target);
  await tester.pump();
  await tester.tap(target);
}

/// 폰 터미널 줄 끝의 탭 개요 버튼으로 시트를 열고 올라오는 전환이 끝날 때까지 기다린다
Future<void> openTerminalOverview(WidgetTester tester) async {
  await tester.tap(find.bySemanticsIdentifier('terminal-tab-overview'));
  await tester.pumpAndSettle();
}
