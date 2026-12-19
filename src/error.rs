//! Error types returned by command handlers.

use std::error::Error;
use std::fmt;

/// An error produced while executing a command.
///
/// Handlers return `Result<String, CommandError>`; the dispatcher formats the
/// error into a user-facing reply instead of crashing the bot loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// The command was called with bad or missing arguments.
    InvalidArguments(String),
    /// The caller is not allowed to run the command.
    PermissionDenied,
    /// The command hit a cooldown and cannot run yet.
    Cooldown(u64),
    /// Something failed inside the handler (I/O, upstream API, ...).
    ExecutionFailed(String),
    /// The command exists but is not usable in this deployment.
    Unavailable(String),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::InvalidArguments(msg) => {
                write!(f, "invalid arguments: {msg}")
            }
            CommandError::PermissionDenied => write!(f, "permission denied"),
            CommandError::Cooldown(secs) => {
                write!(f, "command on cooldown, try again in {secs}s")
            }
            CommandError::ExecutionFailed(msg) => write!(f, "execution failed: {msg}"),
            CommandError::Unavailable(msg) => write!(f, "command unavailable: {msg}"),
        }
    }
}

impl Error for CommandError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_messages_are_human_readable() {
        assert_eq!(
            CommandError::InvalidArguments("missing target".into()).to_string(),
            "invalid arguments: missing target"
        );
        assert_eq!(
            CommandError::PermissionDenied.to_string(),
            "permission denied"
        );
        assert_eq!(
            CommandError::Cooldown(12).to_string(),
            "command on cooldown, try again in 12s"
        );
        assert_eq!(
            CommandError::ExecutionFailed("timeout".into()).to_string(),
            "execution failed: timeout"
        );
        assert_eq!(
            CommandError::Unavailable("maintenance".into()).to_string(),
            "command unavailable: maintenance"
        );
    }

    #[test]
    fn errors_are_std_error_trait_objects() {
        let err: Box<dyn Error> = Box::new(CommandError::PermissionDenied);
        assert_eq!(err.to_string(), "permission denied");
    }

    #[test]
    fn errors_support_equality_for_test_assertions() {
        assert_eq!(CommandError::Cooldown(3), CommandError::Cooldown(3));
        assert_ne!(CommandError::Cooldown(3), CommandError::Cooldown(4));
    }
}
