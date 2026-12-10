//! 셸 문법이 필요 없는 로컬 명령을 `sh -c` 없이 바로 띄우기 위한 판정.
//!
//! `tmux list-panes -t 'work' -F '#{pane_id}'`처럼 낱말과 작은따옴표, 역슬래시 한 글자 이스케이프(tmux의 `\;`)만 쓴 명령은
//! 셸이 하는 일이 낱말 나누기와 PATH 찾기뿐이다. 그 둘을 여기서 똑같이 하면 명령마다 셸 프로세스 하나를 덜 띄운다.
//! 변수·리디렉션·파이프·glob·큰따옴표처럼 셸이 해석할 글자가 하나라도 있거나, 첫 낱말이 셸 내장 명령이거나,
//! PATH에서 실행 파일을 찾지 못하면 `None`이고 호출자는 그대로 `sh -c`로 돌린다. 그래서 결과가 셸과 달라질 수 있는 명령은
//! 이 길로 오지 않는다.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// 바로 띄울 명령. `argument_zero`는 셸이 넘기던 대로 입력한 이름 그대로다
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlainCommand {
    pub program: PathBuf,
    pub argument_zero: String,
    pub arguments: Vec<String>,
}

/// 셸 내장 명령과 예약어. 같은 이름의 실행 파일이 있어도 셸에서는 내장 명령이 돌아 동작이 다를 수 있다
const SHELL_BUILTIN_NAMES: &[&str] = &[
    ".", ":", "[", "alias", "bg", "break", "case", "cd", "command", "continue", "do", "done",
    "echo", "elif", "else", "esac", "eval", "exec", "exit", "export", "false", "fc", "fg", "fi",
    "for", "getopts", "hash", "if", "in", "jobs", "kill", "local", "printf", "pwd", "read",
    "readonly", "return", "set", "shift", "test", "then", "times", "trap", "true", "type",
    "ulimit", "umask", "unalias", "unset", "until", "wait", "while",
];

/// 따옴표 밖에서 셸이 따로 해석하지 않는 글자
fn is_plain_character(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(
            character,
            '_' | '-' | '.' | '/' | ':' | '@' | '%' | '+' | '=' | ',' | '^'
        )
}

/// 명령을 낱말로 나눈다. 셸이 해석할 글자가 있으면 `None`이다
pub(super) fn split_plain_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut characters = command.chars();
    while let Some(character) = characters.next() {
        match character {
            ' ' | '\t' => words.extend(word.take()),
            '\'' => {
                let current = word.get_or_insert_with(String::new);
                loop {
                    match characters.next()? {
                        '\'' => break,
                        quoted => current.push(quoted),
                    }
                }
            }
            '\\' => match characters.next()? {
                '\n' => return None,
                escaped => word.get_or_insert_with(String::new).push(escaped),
            },
            plain if is_plain_character(plain) => word.get_or_insert_with(String::new).push(plain),
            _ => return None,
        }
    }
    words.extend(word);
    Some(words)
}

fn is_executable_file(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// 셸처럼 PATH의 앞 폴더부터 실행 파일을 찾는다. 빈 PATH 항목(현재 폴더)은 보지 않고 셸에 맡긴다
fn find_program(name: &str, path_variable: Option<&str>) -> Option<PathBuf> {
    if name.contains('/') {
        let program = PathBuf::from(name);
        return is_executable_file(&program).then_some(program);
    }
    path_variable?
        .split(':')
        .filter(|directory| !directory.is_empty())
        .map(|directory| Path::new(directory).join(name))
        .find(|candidate| is_executable_file(candidate))
}

/// 셸 없이 띄워도 셸과 같은 결과가 나는 명령이면 띄울 실행 파일과 인자를 돌려준다
pub(super) fn parse_plain_command(
    command: &str,
    path_variable: Option<&str>,
) -> Option<PlainCommand> {
    let mut words = split_plain_words(command)?.into_iter();
    let name = words.next()?;
    let is_assignment = name.contains('=');
    if is_assignment || SHELL_BUILTIN_NAMES.contains(&name.as_str()) {
        return None;
    }
    let program = find_program(&name, path_variable)?;
    Some(PlainCommand {
        program,
        argument_zero: name,
        arguments: words.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_single_quotes_and_escaped_tmux_separators() {
        let words = split_plain_words(
            "tmux display-message -p -t '%5' '#{cursor_x}\t#{cursor_y}' \\; capture-pane -ep",
        );

        assert_eq!(
            words,
            Some(
                [
                    "tmux",
                    "display-message",
                    "-p",
                    "-t",
                    "%5",
                    "#{cursor_x}\t#{cursor_y}",
                    ";",
                    "capture-pane",
                    "-ep"
                ]
                .map(String::from)
                .to_vec()
            )
        );
    }

    #[test]
    fn joins_quoted_pieces_into_one_word_like_the_shell() {
        assert_eq!(
            split_plain_words("sh -c 'it'\\''s' ''"),
            Some(["sh", "-c", "it's", ""].map(String::from).to_vec())
        );
    }

    #[test]
    fn leaves_shell_syntax_to_the_shell() {
        let commands = [
            "tmux a && tmux b",
            "ps -o tty= -p 1 | tr -d ' '",
            "cat /proc/$pid/stat",
            "stty size 2>/dev/null",
            "ls *.rs",
            "echo \"quoted\"",
            "cd ~",
            "first\nsecond",
            "a; b",
            "unterminated 'quote",
            "line \\\ncontinued",
        ];

        for command in commands {
            assert_eq!(split_plain_words(command), None, "{command}");
        }
    }

    #[test]
    fn leaves_builtins_assignments_and_unknown_programs_to_the_shell() {
        let path = Some("/usr/bin:/bin");

        for command in [
            "exec sleep 5",
            "printf '%s' x",
            "test -r /proc",
            "LC_ALL=C ps",
            "no-such-kanvibe-program",
        ] {
            assert_eq!(parse_plain_command(command, path), None, "{command}");
        }
    }

    #[test]
    fn finds_the_program_on_the_given_path_and_keeps_the_typed_name() {
        let command =
            parse_plain_command("sh -c 'exit 0'", Some("/nonexistent:/bin:/usr/bin")).unwrap();

        assert!(command.program.ends_with("sh"));
        assert_eq!(command.argument_zero, "sh");
        assert_eq!(command.arguments, ["-c", "exit 0"]);
    }
}
