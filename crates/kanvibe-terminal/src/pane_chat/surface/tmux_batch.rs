//! 서로 기다릴 필요 없는 tmux 조회를 tmux 호출 한 번으로 묶는다. 원격 작업에서는 조회마다 ssh 왕복이 붙기 때문이다.
//! tmux는 `\;`로 이은 명령을 차례로 실행하고, 앞 명령이 실패하면 뒤 명령을 멈춘 채 실패로 끝나므로 따로 부를 때처럼 오류가 된다.

/// 조회 결과 사이에 끼우는 줄. tmux 형식 문자(`#`)가 없어 그대로 찍힌다
pub(super) const TMUX_SECTION_SEPARATOR: &str = "__KANVIBE_TMUX_SECTION__";

/// 이음매. 테스트 응답기가 묶인 명령을 원래 명령으로 나눌 때도 쓴다
pub(super) fn tmux_batch_joint() -> String {
    format!(" \\; display-message -p {TMUX_SECTION_SEPARATOR} \\; ")
}

/// `tmux `로 시작하는 조회 명령들을 하나로 잇는다
pub(super) fn build_tmux_batch_command(commands: &[&str]) -> String {
    let subcommands: Vec<&str> = commands
        .iter()
        .map(|command| command.strip_prefix("tmux ").unwrap_or(command))
        .collect();
    format!("tmux {}", subcommands.join(&tmux_batch_joint()))
}

/// 묶인 출력을 명령 순서대로 나눈다
pub(super) fn split_tmux_batch_output(output: &str) -> Vec<String> {
    let mut sections = vec![Vec::new()];
    for line in output.split('\n') {
        if line == TMUX_SECTION_SEPARATOR {
            sections.push(Vec::new());
            continue;
        }
        if let Some(section) = sections.last_mut() {
            section.push(line);
        }
    }
    sections.into_iter().map(|lines| lines.join("\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_output_splits_back_into_each_command_including_empty_ones() {
        let output = format!(
            "\n{TMUX_SECTION_SEPARATOR}\n$1\t\n{TMUX_SECTION_SEPARATOR}\n%2\t200\n%3\t300\n"
        );

        let sections = split_tmux_batch_output(&output);

        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].trim(), "");
        assert_eq!(sections[1].trim_end(), "$1");
        assert_eq!(sections[2].trim_end(), "%2\t200\n%3\t300");
    }

    #[test]
    fn batch_command_chains_tmux_subcommands_with_separators() {
        let command = build_tmux_batch_command(&["tmux list-clients", "tmux list-panes -s"]);

        assert_eq!(
            command,
            format!(
                "tmux list-clients \\; display-message -p {TMUX_SECTION_SEPARATOR} \\; list-panes -s"
            )
        );
    }
}
