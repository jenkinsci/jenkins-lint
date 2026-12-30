//! The quotes of an `sh` script, as the shell reads them.

/// Stands for a Groovy placeholder in a script given to `single_quoted`.
pub const PLACEHOLDER: char = '\u{1}';

/// A text in single quotes, where the shell expands nothing.
pub struct Quoted {
    /// Where the text starts and ends in the script, in characters.
    pub from: usize,
    pub to: usize,
    /// Its command, up to the quote.
    pub command: String,
}

/// The texts in single quotes in a script. A script with a here-document
/// has none: the shell reads those lines whatever their quotes.
pub fn single_quoted(script: &[char]) -> Vec<Quoted> {
    enum In {
        Nothing,
        Single(usize),
        Double,
    }
    /// What a `$(...)` or a pair of backticks is in, and what closes it.
    struct Outer {
        state: In,
        command: usize,
        close: char,
        parens: usize,
    }
    let mut out = Vec::new();
    if script.windows(2).any(|w| w == ['<', '<']) {
        return out;
    }
    let mut outer: Vec<Outer> = Vec::new();
    let (mut state, mut command, mut i) = (In::Nothing, 0, 0);
    while i < script.len() {
        let c = script[i];
        let quoted = matches!(state, In::Single(_));
        if !quoted && c == '\\' {
            i += 2;
            continue;
        }
        if let Some(o) = outer.last_mut() {
            let bare = matches!(state, In::Nothing);
            let closes = if o.close == '`' {
                !quoted && c == '`'
            } else {
                bare && c == ')' && o.parens == 0
            };
            if closes {
                (state, command) = outer.pop().map(|o| (o.state, o.command)).unwrap();
                i += 1;
                continue;
            }
            match c {
                '(' if bare => o.parens += 1,
                ')' if bare => o.parens = o.parens.saturating_sub(1),
                _ => {}
            }
        }
        // A command substitution has quotes of its own, in double quotes too.
        let dollar = c == '$' && script.get(i + 1) == Some(&'(');
        if !quoted && (dollar || c == '`') {
            outer.push(Outer {
                state: std::mem::replace(&mut state, In::Nothing),
                command,
                close: if dollar { ')' } else { '`' },
                parens: 0,
            });
            i += if dollar { 2 } else { 1 };
            command = i;
            continue;
        }
        match (&state, c) {
            (In::Nothing, '\'') => state = In::Single(i + 1),
            (In::Nothing, '"') => state = In::Double,
            (In::Nothing, '#') if i == 0 || script[i - 1].is_whitespace() => {
                i += script[i..].iter().position(|c| *c == '\n').unwrap_or(script.len() - i);
                continue;
            }
            (In::Nothing, '\n' | ';' | '|' | '&' | '(') => command = i + 1,
            (In::Double, '"') => state = In::Nothing,
            (In::Single(from), '\'') => {
                out.push(Quoted {
                    from: *from,
                    to: i,
                    command: script[command..from - 1].iter().collect(),
                });
                state = In::Nothing;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

fn has_word(command: &str, words: &[&str]) -> bool {
    command
        .split_whitespace()
        .any(|w| words.contains(&w.rsplit('/').next().unwrap_or(w)))
}

/// Whether a command runs its arguments as a script again, as in
/// `bash -c '...'` and `ssh host '...'`.
pub fn runs_scripts(command: &str) -> bool {
    has_word(
        command,
        &[
            "sh",
            "bash",
            "dash",
            "zsh",
            "ksh",
            "ssh",
            "eval",
            "trap",
            "su",
            "watch",
            "tmux",
            "pwsh",
            "powershell",
        ],
    )
}

/// Whether a command gives `$` a meaning of its own in its arguments, as
/// `sed` does, or fills in `${NAME}` itself, as `npm config set` does.
pub fn reads_dollars(command: &str) -> bool {
    const WORDS: &[&str] = &[
        "envsubst", "jq", "yq", "sed", "awk", "gawk", "perl", "grep", "egrep", "fgrep", "rg", "make", "npm", "yarn", "pnpm",
    ];
    has_word(command, WORDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quoted(script: &str) -> Vec<(String, String)> {
        let chars: Vec<char> = script.chars().collect();
        single_quoted(&chars)
            .into_iter()
            .map(|q| (q.command.trim().to_string(), chars[q.from..q.to].iter().collect()))
            .collect()
    }

    fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
        want.iter().map(|(c, t)| (c.to_string(), t.to_string())).collect()
    }

    #[test]
    fn finds_single_quoted_texts() {
        assert_eq!(quoted("deploy --to 'a b' x"), pairs(&[("deploy --to", "a b")]));
        assert_eq!(quoted("a 'x'; b 'y' && c 'z'"), pairs(&[("a", "x"), ("b", "y"), ("c", "z")]));
        assert_eq!(quoted("make\ndeploy X='1'"), pairs(&[("deploy X=", "1")]));
    }

    #[test]
    fn other_quotes_are_text() {
        assert_eq!(quoted(r#"echo "it's '$X'" 'y'"#), pairs(&[(r#"echo "it's '$X'""#, "y")]));
        assert_eq!(quoted(r"echo \'$X\' 'y'"), pairs(&[(r"echo \'$X\'", "y")]));
        assert_eq!(quoted(r#"echo "a \" 'b'" 'c'"#), pairs(&[(r#"echo "a \" 'b'""#, "c")]));
        assert_eq!(quoted("echo 'a\\' 'b'"), pairs(&[("echo", "a\\"), ("echo 'a\\'", "b")]));
    }

    #[test]
    fn command_substitutions_have_their_own_quotes() {
        assert_eq!(
            quoted(r#"echo "$(basename "'$X'")" 'y'"#),
            pairs(&[(r#"echo "$(basename "'$X'")""#, "y")])
        );
        assert_eq!(quoted(r#"echo "$(lookup '$X')""#), pairs(&[("lookup", "$X")]));
        assert_eq!(quoted("echo \"`lookup '$X'`\""), pairs(&[("lookup", "$X")]));
        assert_eq!(
            quoted(r#"echo "$((1 + 2)) '$X'" '$Y'"#),
            pairs(&[(r#"echo "$((1 + 2)) '$X'""#, "$Y")])
        );
        assert_eq!(quoted(r#"echo "$(echo "a $(echo '$X') b")""#), pairs(&[("echo", "$X")]));
        assert_eq!(
            quoted("a=$(lookup 'x') deploy 'y'"),
            pairs(&[("lookup", "x"), ("a=$(lookup 'x') deploy", "y")])
        );
    }

    #[test]
    fn comments_and_here_documents_have_none() {
        assert_eq!(quoted("make # it's 'x'\necho 'y'"), pairs(&[("echo", "y")]));
        assert_eq!(quoted("echo a#'b'"), pairs(&[("echo a#", "b")]));
        assert_eq!(quoted("cat <<EOF\nname: 'x'\nEOF"), pairs(&[]));
    }

    #[test]
    fn commands_that_read_the_text_again() {
        for c in [
            "bash -c",
            "docker exec app /bin/sh -c",
            "ssh deploy@host",
            "trap",
            "sudo su - app -c",
        ] {
            assert!(runs_scripts(c), "{c}");
        }
        for c in ["./deploy.sh --version", "docker login -u", "echo", "bashful"] {
            assert!(!runs_scripts(c), "{c}");
        }
        assert!(reads_dollars("sed -i"));
        assert!(reads_dollars("npm config set //registry.npmjs.org/:_authToken"));
        assert!(reads_dollars("make push TAG="));
        assert!(reads_dollars("/usr/bin/envsubst"));
        assert!(!reads_dollars("git config user.email"));
    }
}
