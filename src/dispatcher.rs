//! Dispatch pipeline: parse -> resolve -> permission -> cooldown -> execute.

use std::collections::HashMap;

use crate::context::MessageContext;
use crate::error::CommandError;
use crate::parser::parse;
use crate::permissions::Role;
use crate::registry::CommandRegistry;
use crate::suggestion::suggest;

/// Maximum edit distance for an "unknown command" suggestion.
pub const MAX_SUGGESTION_DISTANCE: usize = 2;

/// What the bot should do with a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchOutcome {
    /// Send this text back to the channel.
    Reply(String),
    /// The command is cooling down; `remaining` seconds must pass.
    Cooldown {
        /// Seconds left before the same user may run the command again.
        remaining: u64,
    },
    /// The user's role is not high enough.
    PermissionDenied,
    /// No such command. `suggestion` holds the closest name, if any.
    Unknown {
        /// Closest known command name (distance <= 2), if one exists.
        suggestion: Option<String>,
    },
    /// Nothing to do: empty message or prefix without a command.
    Empty,
}

/// Routes raw chat messages to registered commands.
///
/// The dispatcher owns the cooldown state, so one instance should live for the
/// lifetime of the bot. Time is injected via `now_secs` on every call, which
/// keeps it testable with a fake clock and free of `SystemTime` calls.
pub struct Dispatcher {
    registry: CommandRegistry,
    prefix: String,
    /// (user_id, canonical command name) -> last execution timestamp.
    cooldowns: HashMap<(String, String), u64>,
}

impl Dispatcher {
    /// Creates a dispatcher with the default `!` prefix around a registry.
    pub fn new(registry: CommandRegistry) -> Self {
        Self::with_prefix(registry, "!")
    }

    /// Creates a dispatcher that recognizes `prefix` instead of `!`.
    pub fn with_prefix(registry: CommandRegistry, prefix: impl Into<String>) -> Self {
        Self {
            registry,
            prefix: prefix.into(),
            cooldowns: HashMap::new(),
        }
    }

    /// The active command prefix.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Read-only access to the registry (e.g. to list help).
    pub fn registry(&self) -> &CommandRegistry {
        &self.registry
    }

    /// Mutable access to the registry (register more commands at runtime).
    pub fn registry_mut(&mut self) -> &mut CommandRegistry {
        &mut self.registry
    }

    /// Drops all cooldown state.
    pub fn clear_cooldowns(&mut self) {
        self.cooldowns.clear();
    }

    /// Dispatches a message as a regular [`Role::User`].
    ///
    /// `now_secs` is the current Unix time in seconds, injected so tests can
    /// use a fake clock.
    pub fn dispatch(&mut self, ctx: &MessageContext, raw: &str, now_secs: u64) -> DispatchOutcome {
        self.dispatch_as(ctx, raw, now_secs, Role::User)
    }

    /// Dispatches a message for a user with the given [`Role`].
    pub fn dispatch_as(
        &mut self,
        ctx: &MessageContext,
        raw: &str,
        now_secs: u64,
        role: Role,
    ) -> DispatchOutcome {
        let Some(parsed) = parse(&self.prefix, raw) else {
            return DispatchOutcome::Empty;
        };

        let Some(command) = self.registry.resolve(&parsed.name) else {
            return DispatchOutcome::Unknown {
                suggestion: suggest(
                    &parsed.name,
                    self.registry.all_names().iter().map(String::as_str),
                    MAX_SUGGESTION_DISTANCE,
                ),
            };
        };

        if !role.satisfies(command.permissions()) {
            return DispatchOutcome::PermissionDenied;
        }

        let canonical = command.name().to_string();
        let cooldown = command.cooldown_secs();
        if cooldown > 0 {
            let key = (ctx.user_id.clone(), canonical);
            if let Some(&last) = self.cooldowns.get(&key) {
                let ready_at = last.saturating_add(cooldown);
                if now_secs < ready_at {
                    return DispatchOutcome::Cooldown {
                        remaining: ready_at - now_secs,
                    };
                }
            }
            self.cooldowns.insert(key, now_secs);
        }

        match command.execute(ctx, &parsed.args) {
            Ok(reply) => DispatchOutcome::Reply(reply),
            Err(CommandError::PermissionDenied) => DispatchOutcome::PermissionDenied,
            Err(CommandError::Cooldown(remaining)) => DispatchOutcome::Cooldown { remaining },
            Err(err) => DispatchOutcome::Reply(format!("error: {err}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

    struct Stub {
        name: &'static str,
        aliases: Vec<&'static str>,
        cooldown: u64,
        required: Role,
        fail: bool,
    }

    impl Command for Stub {
        fn name(&self) -> &str {
            self.name
        }
        fn aliases(&self) -> Vec<&str> {
            self.aliases.clone()
        }
        fn description(&self) -> &str {
            "stub"
        }
        fn cooldown_secs(&self) -> u64 {
            self.cooldown
        }
        fn permissions(&self) -> Role {
            self.required
        }
        fn execute(&self, _c: &MessageContext, args: &[String]) -> Result<String, CommandError> {
            if self.fail {
                return Err(CommandError::ExecutionFailed("boom".into()));
            }
            Ok(format!("{}:{}", self.name, args.join(",")))
        }
    }

    fn stub(name: &'static str, cooldown: u64, required: Role) -> Box<dyn Command> {
        Box::new(Stub {
            name,
            aliases: vec![],
            cooldown,
            required,
            fail: false,
        })
    }

    fn ctx(user: &str) -> MessageContext {
        MessageContext::builder(user, "chan").build()
    }

    fn dispatcher() -> Dispatcher {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", 0, Role::User)).unwrap();
        reg.register(stub("slow", 10, Role::User)).unwrap();
        reg.register(stub("admin", 0, Role::Admin)).unwrap();
        reg.register(Box::new(Stub {
            name: "balance",
            aliases: vec!["bal"],
            cooldown: 0,
            required: Role::User,
            fail: false,
        }))
        .unwrap();
        Dispatcher::new(reg)
    }

    #[test]
    fn empty_messages_yield_empty() {
        let mut d = dispatcher();
        assert_eq!(d.dispatch(&ctx("u"), "", 0), DispatchOutcome::Empty);
        assert_eq!(d.dispatch(&ctx("u"), "  !  ", 0), DispatchOutcome::Empty);
        assert_eq!(d.dispatch(&ctx("u"), "no prefix", 0), DispatchOutcome::Empty);
    }

    #[test]
    fn successful_command_returns_reply() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!ping", 0),
            DispatchOutcome::Reply("ping:".into())
        );
        assert_eq!(
            d.dispatch(&ctx("u"), "!ping a b", 0),
            DispatchOutcome::Reply("ping:a,b".into())
        );
    }

    #[test]
    fn alias_resolves_to_same_command() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!BAL", 0),
            DispatchOutcome::Reply("balance:".into())
        );
    }

    #[test]
    fn unknown_command_without_close_match() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!zzzzzzzz", 0),
            DispatchOutcome::Unknown { suggestion: None }
        );
    }

    #[test]
    fn unknown_command_suggests_close_name() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!pign", 0),
            DispatchOutcome::Unknown {
                suggestion: Some("ping".into())
            }
        );
    }

    #[test]
    fn permission_denied_for_low_role() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!admin", 0),
            DispatchOutcome::PermissionDenied
        );
        assert_eq!(
            d.dispatch_as(&ctx("u"), "!admin", 0, Role::Moderator),
            DispatchOutcome::PermissionDenied
        );
        assert_eq!(
            d.dispatch_as(&ctx("u"), "!admin", 0, Role::Admin),
            DispatchOutcome::Reply("admin:".into())
        );
    }

    #[test]
    fn cooldown_blocks_then_expires_with_fake_clock() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 100),
            DispatchOutcome::Reply("slow:".into())
        );
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 104),
            DispatchOutcome::Cooldown { remaining: 6 }
        );
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 109),
            DispatchOutcome::Cooldown { remaining: 1 }
        );
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 110),
            DispatchOutcome::Reply("slow:".into())
        );
    }

    #[test]
    fn cooldown_is_per_user() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("alice"), "!slow", 0),
            DispatchOutcome::Reply("slow:".into())
        );
        assert_eq!(
            d.dispatch(&ctx("bob"), "!slow", 1),
            DispatchOutcome::Reply("slow:".into())
        );
        assert!(matches!(
            d.dispatch(&ctx("alice"), "!slow", 2),
            DispatchOutcome::Cooldown { .. }
        ));
    }

    #[test]
    fn cooldown_is_per_command() {
        let mut d = dispatcher();
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 0),
            DispatchOutcome::Reply("slow:".into())
        );
        assert_eq!(
            d.dispatch(&ctx("u"), "!ping", 0),
            DispatchOutcome::Reply("ping:".into())
        );
    }

    #[test]
    fn zero_cooldown_never_blocks() {
        let mut d = dispatcher();
        for now in 0..3 {
            assert_eq!(
                d.dispatch(&ctx("u"), "!ping", now),
                DispatchOutcome::Reply("ping:".into())
            );
        }
    }

    #[test]
    fn clear_cooldowns_resets_state() {
        let mut d = dispatcher();
        d.dispatch(&ctx("u"), "!slow", 0);
        d.clear_cooldowns();
        assert_eq!(
            d.dispatch(&ctx("u"), "!slow", 1),
            DispatchOutcome::Reply("slow:".into())
        );
    }

    #[test]
    fn handler_errors_become_replies() {
        let mut reg = CommandRegistry::new();
        reg.register(Box::new(Stub {
            name: "broken",
            aliases: vec![],
            cooldown: 0,
            required: Role::User,
            fail: true,
        }))
        .unwrap();
        let mut d = Dispatcher::new(reg);
        assert_eq!(
            d.dispatch(&ctx("u"), "!broken", 0),
            DispatchOutcome::Reply("error: execution failed: boom".into())
        );
    }

    #[test]
    fn custom_prefix_is_respected() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", 0, Role::User)).unwrap();
        let mut d = Dispatcher::with_prefix(reg, "/");
        assert_eq!(d.prefix(), "/");
        assert_eq!(
            d.dispatch(&ctx("u"), "/ping", 0),
            DispatchOutcome::Reply("ping:".into())
        );
        assert_eq!(d.dispatch(&ctx("u"), "!ping", 0), DispatchOutcome::Empty);
    }
}
