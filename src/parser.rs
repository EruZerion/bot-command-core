//! Message parsing: prefix stripping and shell-like argument splitting.

/// A parsed message: the command name plus its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    /// Command name as typed (without the prefix). Case is preserved; the
    /// registry resolves it case-insensitively.
    pub name: String,
    /// Arguments after the name. Flags such as `--verbose` stay here as-is.
    pub args: Vec<String>,
}

/// Parses a raw message into a command name and arguments.
///
/// Rules:
/// - the message must start with `prefix` (after leading whitespace is trimmed)
/// - `"double quoted"` and `'single quoted'` arguments may contain spaces
/// - `\ ` escapes a space inside an unquoted argument (`hello\ world`)
/// - a backslash also escapes quotes, and `\\` produces a literal backslash
/// - unterminated quotes are tolerated: the rest of the input becomes the argument
/// - empty or prefix-only input returns `None`
/// - unknown flags (`--flag`) are kept as ordinary arguments
///
/// ```
/// use bot_command_core::parser::parse;
///
/// let parsed = parse("!", r#"!echo "hello world" foo\ bar --verbose"#).unwrap();
/// assert_eq!(parsed.name, "echo");
/// assert_eq!(parsed.args, vec!["hello world", "foo bar", "--verbose"]);
/// assert!(parse("!", "   ").is_none());
/// ```
pub fn parse(prefix: &str, input: &str) -> Option<ParsedCommand> {
    if prefix.is_empty() {
        return None;
    }
    let trimmed = input.trim();
    let rest = trimmed.strip_prefix(prefix)?;
    let tokens = tokenize(rest);
    let mut iter = tokens.into_iter();
    let name = iter.next()?;
    Some(ParsedCommand {
        name,
        args: iter.collect(),
    })
}

/// Splits input into tokens honoring quotes and backslash escapes.
///
/// Exposed separately because some adapters want to tokenize their own
/// sub-syntax (e.g. `!timer 10m "take a break"`) without the prefix logic.
pub fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' => {
                in_token = true;
                let quote = c;
                // Consume until the matching quote; an unterminated quote
                // simply swallows the rest of the input.
                let mut closed = false;
                while let Some(inner) = chars.next() {
                    if inner == quote {
                        closed = true;
                        break;
                    }
                    if inner == '\\' {
                        if let Some(next) = chars.next() {
                            current.push(next);
                            continue;
                        }
                    }
                    current.push(inner);
                }
                if !closed {
                    // Unterminated quote: keep what we collected.
                    break;
                }
            }
            '\\' => {
                in_token = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                } else {
                    current.push('\\');
                }
            }
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
                // Collapse runs of whitespace.
                while chars.peek().is_some_and(|n| n.is_whitespace()) {
                    chars.next();
                }
            }
            c => {
                in_token = true;
                current.push(c);
            }
        }
    }

    if in_token {
        tokens.push(current);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_returns_none() {
        assert_eq!(parse("!", ""), None);
        assert_eq!(parse("!", "   "), None);
        assert_eq!(parse("!", "!"), None);
        assert_eq!(parse("!", "!   "), None);
    }

    #[test]
    fn input_without_prefix_returns_none() {
        assert_eq!(parse("!", "hello"), None);
        assert_eq!(parse("!", "?help"), None);
    }

    #[test]
    fn leading_whitespace_before_prefix_is_allowed() {
        let parsed = parse("!", "   !ping").unwrap();
        assert_eq!(parsed.name, "ping");
        assert!(parsed.args.is_empty());
    }

    #[test]
    fn simple_command_with_args() {
        let parsed = parse("!", "!ban user42 spam").unwrap();
        assert_eq!(parsed.name, "ban");
        assert_eq!(parsed.args, vec!["user42", "spam"]);
    }

    #[test]
    fn double_quoted_argument_keeps_spaces() {
        let parsed = parse("!", r#"!say "hello world""#).unwrap();
        assert_eq!(parsed.args, vec!["hello world"]);
    }

    #[test]
    fn single_quoted_argument_keeps_spaces() {
        let parsed = parse("!", "!say 'hello world'").unwrap();
        assert_eq!(parsed.args, vec!["hello world"]);
    }

    #[test]
    fn escaped_space_joins_words() {
        let parsed = parse("!", r"!say hello\ world").unwrap();
        assert_eq!(parsed.args, vec!["hello world"]);
    }

    #[test]
    fn escaped_quote_inside_quotes() {
        let parsed = parse("!", r#"!say "she said \"hi\"""#).unwrap();
        assert_eq!(parsed.args, vec![r#"she said "hi""#]);
    }

    #[test]
    fn mixed_quotes_and_escapes() {
        let parsed = parse("!", r#"!cmd "a b" 'c d' e\ f g"#).unwrap();
        assert_eq!(parsed.name, "cmd");
        assert_eq!(parsed.args, vec!["a b", "c d", "e f", "g"]);
    }

    #[test]
    fn unknown_flags_stay_as_args() {
        let parsed = parse("!", "!deploy --env prod -v").unwrap();
        assert_eq!(parsed.args, vec!["--env", "prod", "-v"]);
    }

    #[test]
    fn unterminated_quote_swallows_rest() {
        let parsed = parse("!", r#"!say "not closed"#).unwrap();
        assert_eq!(parsed.args, vec!["not closed"]);
    }

    #[test]
    fn empty_quoted_argument_is_preserved() {
        let parsed = parse("!", r#"!say "" x"#).unwrap();
        assert_eq!(parsed.args, vec!["", "x"]);
    }

    #[test]
    fn tokenize_handles_trailing_backslash() {
        assert_eq!(tokenize(r"a\"), vec!["a\\"]);
    }

    #[test]
    fn multiple_spaces_collapse() {
        let parsed = parse("!", "!cmd   a     b").unwrap();
        assert_eq!(parsed.args, vec!["a", "b"]);
    }

    #[test]
    fn empty_prefix_is_rejected() {
        assert_eq!(parse("", "!ping"), None);
    }
}
