/// 채팅 도구 카드의 셸 명령 한 덩어리를 터미널의 구문 강조처럼 칠할 구간으로 나눈다
/// (데스크탑 `kanvibe_markdown::highlight::shell_command`와 같은 규칙).
/// highlight.js bash 규칙은 `echo` 같은 내장 명령만 칠해 `git`·`cargo` 같은 일반 명령이 드러나지 않으므로,
/// 파이프라인마다 첫 단어(실제로 실행되는 명령)를 찾는 작은 토크나이저를 따로 둔다.
library;

/// 칠할 역할. 이름은 highlight 테마의 클래스 이름과 같아 테마 색을 그대로 쓴다
enum ShellHighlightClass {
  command('built_in'),
  option('keyword'),
  string('string'),
  variable('number'),
  muted('comment');

  const ShellHighlightClass(this.themeClassName);
  final String themeClassName;
}

class ShellHighlightSpan {
  const ShellHighlightSpan(this.text, this.highlightClass);
  final String text;
  final ShellHighlightClass? highlightClass;
}

/// 앞에 붙어도 다음 단어가 실제 명령인 감싸기 명령
const _commandWrappers = {
  'sudo',
  'env',
  'time',
  'nohup',
  'exec',
  'command',
  'builtin',
};

/// 두 글자짜리를 먼저 맞춰 보는 연산자
const _operators = ['&&', '||', '>>', '<<', '|', ';', '&', '>', '<', '(', ')'];

final _whitespace = RegExp(r'\s');
final _nameCharacter = RegExp(r'[A-Za-z0-9_]');
final _digit = RegExp(r'[0-9]');

/// 명령 한 덩어리를 칠한 구간으로 나눈다. 모든 구간의 글을 이으면 원문이다.
///
/// 줄바꿈·파이프·`&&`·`;`·`$(` 뒤의 첫 단어를 명령으로 보고, `sudo`·`env` 같은 감싸기 명령과
/// `A=b` 대입 뒤에서는 다음 단어까지 명령 자리로 둔다
List<ShellHighlightSpan> highlightShellCommand(String command) {
  final tokenizer = _ShellTokenizer(command);
  while (tokenizer.position < command.length) {
    tokenizer.readNextToken();
  }
  return tokenizer.spans;
}

class _ShellTokenizer {
  _ShellTokenizer(this.source);

  final String source;
  int position = 0;
  bool isCommandPosition = true;
  final spans = <ShellHighlightSpan>[];

  String get rest => source.substring(position);

  void readNextToken() {
    final rest = this.rest;
    final first = rest[0];
    if (first == '\n') {
      isCommandPosition = true;
      _push(1, null);
    } else if (_whitespace.hasMatch(first)) {
      var length = 1;
      while (length < rest.length &&
          _whitespace.hasMatch(rest[length]) &&
          rest[length] != '\n') {
        length++;
      }
      _push(length, null);
    } else if (first == '#') {
      final end = rest.indexOf('\n');
      _push(end < 0 ? rest.length : end, ShellHighlightClass.muted);
    } else if (first == "'" || first == '"') {
      _push(_quotedLength(rest), ShellHighlightClass.string);
    } else if (rest.startsWith(r'$(')) {
      isCommandPosition = true;
      _push(2, ShellHighlightClass.variable);
    } else if (first == r'$') {
      _push(_variableLength(rest), ShellHighlightClass.variable);
    } else if (_operatorLength(rest) case final length?) {
      isCommandPosition = true;
      _push(length, ShellHighlightClass.muted);
    } else {
      _readWord();
    }
  }

  /// 따옴표·변수·연산자가 아닌 낱말. 명령 자리면 명령, `-`로 시작하면 옵션이다
  void _readWord() {
    final length = _wordLength(rest);
    final word = rest.substring(0, length);
    final equals = word.indexOf('=');
    final isAssignment =
        equals > 0 &&
        word
            .substring(0, equals)
            .split('')
            .every((character) => _nameCharacter.hasMatch(character));
    final ShellHighlightClass? highlightClass;
    if (isCommandPosition && isAssignment) {
      highlightClass = null;
    } else if (isCommandPosition) {
      isCommandPosition = _commandWrappers.contains(word);
      highlightClass = ShellHighlightClass.command;
    } else if (word.startsWith('-')) {
      highlightClass = ShellHighlightClass.option;
    } else {
      highlightClass = null;
    }
    _push(length, highlightClass);
  }

  /// 앞 구간과 역할이 같으면 이어 붙여 구간 수를 줄인다
  void _push(int length, ShellHighlightClass? highlightClass) {
    final clamped = length.clamp(1, rest.length);
    final text = rest.substring(0, clamped);
    if (spans.isNotEmpty &&
        spans.last.highlightClass == null &&
        highlightClass == null) {
      spans[spans.length - 1] = ShellHighlightSpan(
        spans.last.text + text,
        null,
      );
    } else {
      spans.add(ShellHighlightSpan(text, highlightClass));
    }
    position += clamped;
  }
}

/// 여는 따옴표부터 닫는 따옴표까지. 닫히지 않으면 끝까지 문자열로 본다. 작은따옴표 안에서는 `\`가 이스케이프가 아니다
int _quotedLength(String rest) {
  final quote = rest[0];
  var index = 1;
  while (index < rest.length) {
    final character = rest[index];
    if (character == r'\' && quote == '"') {
      index += 2;
      continue;
    }
    if (character == quote) return index + 1;
    index++;
  }
  return rest.length;
}

/// `$NAME`, `${…}`, `$?`·`$1` 같은 특수 변수
int _variableLength(String rest) {
  final afterDollar = rest.substring(1);
  if (afterDollar.startsWith('{')) {
    final end = afterDollar.indexOf('}');
    return end < 0 ? rest.length : end + 2;
  }
  var nameLength = 0;
  while (nameLength < afterDollar.length &&
      _nameCharacter.hasMatch(afterDollar[nameLength])) {
    nameLength++;
  }
  if (nameLength > 0) return 1 + nameLength;
  if (afterDollar.isNotEmpty && r'?!#$@*-'.contains(afterDollar[0])) return 2;
  return 1;
}

/// 연산자와 `2>&1`·`2>`처럼 앞에 파일 번호가 붙은 리다이렉션
int? _operatorLength(String rest) {
  var digitLength = 0;
  while (digitLength < rest.length && _digit.hasMatch(rest[digitLength])) {
    digitLength++;
  }
  final afterDigits = rest.substring(digitLength);
  if (digitLength > 0 &&
      !(afterDigits.startsWith('>') || afterDigits.startsWith('<'))) {
    return null;
  }
  final operator = _operators
      .where((operator) => afterDigits.startsWith(operator))
      .firstOrNull;
  if (operator == null) return null;
  var length = digitLength + operator.length;
  final afterOperator = rest.substring(length);
  if (operator.startsWith('>') && afterOperator.startsWith('&')) {
    var targetLength = 0;
    while (1 + targetLength < afterOperator.length &&
        RegExp(r'[0-9-]').hasMatch(afterOperator[1 + targetLength])) {
      targetLength++;
    }
    length += 1 + targetLength;
  }
  return length;
}

/// 공백·따옴표·연산자·`$`가 나오기 전까지. `\` 뒤 글자는 낱말에 포함한다
int _wordLength(String rest) {
  var index = 0;
  while (index < rest.length) {
    final character = rest[index];
    final isBoundary =
        _whitespace.hasMatch(character) ||
        const [
          "'",
          '"',
          r'$',
          '|',
          '&',
          ';',
          '<',
          '>',
          '(',
          ')',
        ].contains(character);
    if (isBoundary && index > 0) return index;
    index += character == r'\' ? 2 : 1;
  }
  return rest.length;
}
