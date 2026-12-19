//! The [`Command`] trait every bot command implements.

use crate::context::MessageContext;
use crate::error::CommandError;
use crate::permissions::Role;

/// A single chat-bot command.
///
/// Implementations are registered in a [`crate::registry::CommandRegistry`] as
/// `Box<dyn Command>` and executed by the [`crate::dispatcher::Dispatcher`].
///
/// ```rust
/// use bot_command_core::{Command, CommandError, MessageContext, Role};
///
/// struct Ping;
///
/// impl Command for Ping {
///     fn name(&self) -> &str { "ping" }
///     fn description(&self) -> &str { "Replies with pong" }
///
///     fn execute(&self, _ctx: &MessageContext, _args: &[String]) -> Result<String, CommandError> {
///         Ok("pong".to_string())
///     }
/// }
///
/// let ping = Ping;
/// assert_eq!(ping.name(), "ping");
/// assert_eq!(ping.permissions(), Role::User);
/// assert!(ping.aliases().is_empty());
/// ```
pub trait Command: Send + Sync {
    /// Primary name used to invoke the command, without the prefix (e.g. `"ban"`).
    fn name(&self) -> &str;

    /// Alternative names, also without the prefix (e.g. `["kick", "k"]`).
    ///
    /// Aliases must be unique across the whole registry, not just within one command.
    fn aliases(&self) -> Vec<&str> {
        Vec::new()
    }

    /// One-line help text shown by `help`.
    fn description(&self) -> &str;

    /// Seconds a single user must wait before running this command again.
    ///
    /// `0` disables the cooldown.
    fn cooldown_secs(&self) -> u64 {
        0
    }

    /// Minimum role required to run the command.
    fn permissions(&self) -> Role {
        Role::User
    }

    /// Runs the command with already-parsed arguments.
    ///
    /// `args` never contains the command name itself. On success return the
    /// reply text; on failure return a [`CommandError`].
    fn execute(&self, ctx: &MessageContext, args: &[String]) -> Result<String, CommandError>;

    /// Short usage hint, e.g. `"ban <user> [reason]"`.
    fn usage(&self) -> String {
        if self.aliases().is_empty() {
            format!("{}", self.name())
        } else {
            format!("{} (aliases: {})", self.name(), self.aliases().join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo {
        cooldown: u64,
        required: Role,
    }

    impl Command for Echo {
        fn name(&self) -> &str {
            "echo"
        }

        fn aliases(&self) -> Vec<&str> {
            vec!["say", "repeat"]
        }

        fn description(&self) -> &str {
            "Repeats the arguments"
        }

        fn cooldown_secs(&self) -> u64 {
            self.cooldown
        }

        fn permissions(&self) -> Role {
            self.required
        }

        fn execute(&self, _ctx: &MessageContext, args: &[String]) -> Result<String, CommandError> {
            if args.is_empty() {
                return Err(CommandError::InvalidArguments("nothing to echo".into()));
            }
            Ok(args.join(" "))
        }
    }

    fn ctx() -> MessageContext {
        MessageContext::builder("u", "c").raw("!echo hi").build()
    }

    #[test]
    fn defaults_apply_when_not_overridden() {
        struct Minimal;
        impl Command for Minimal {
            fn name(&self) -> &str {
                "minimal"
            }
            fn description(&self) -> &str {
                "does nothing"
            }
            fn execute(&self, _c: &MessageContext, _a: &[String]) -> Result<String, CommandError> {
                Ok(String::new())
            }
        }
        let m = Minimal;
        assert!(m.aliases().is_empty());
        assert_eq!(m.cooldown_secs(), 0);
        assert_eq!(m.permissions(), Role::User);
        assert_eq!(m.usage(), "minimal");
    }

    #[test]
    fn overrides_are_visible_through_trait_object() {
        let cmd: Box<dyn Command> = Box::new(Echo {
            cooldown: 15,
            required: Role::Moderator,
        });
        assert_eq!(cmd.name(), "echo");
        assert_eq!(cmd.aliases(), vec!["say", "repeat"]);
        assert_eq!(cmd.cooldown_secs(), 15);
        assert_eq!(cmd.permissions(), Role::Moderator);
        assert_eq!(cmd.usage(), "echo (aliases: say, repeat)");
    }

    #[test]
    fn execute_returns_reply_or_error() {
        let cmd = Echo {
            cooldown: 0,
            required: Role::User,
        };
        assert_eq!(
            cmd.execute(&ctx(), &["a".into(), "b".into()]).unwrap(),
            "a b"
        );
        assert_eq!(
            cmd.execute(&ctx(), &[]).unwrap_err(),
            CommandError::InvalidArguments("nothing to echo".into())
        );
    }
}
