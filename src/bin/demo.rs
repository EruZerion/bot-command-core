//! Runnable demo: registers three commands and simulates a chat session.
//!
//! ```text
//! cargo run --bin demo
//! ```

use bot_command_core::{
    Command, CommandError, CommandRegistry, DispatchOutcome, Dispatcher, MessageContext, Role,
};

/// `!ping` - trivial health check.
struct Ping;

impl Command for Ping {
    fn name(&self) -> &str {
        "ping"
    }

    fn aliases(&self) -> Vec<&str> {
        vec!["p"]
    }

    fn description(&self) -> &str {
        "Check that the bot is alive"
    }

    fn execute(&self, _ctx: &MessageContext, _args: &[String]) -> Result<String, CommandError> {
        Ok("pong 🏓".to_string())
    }
}

/// `!roll [sides]` - rolls a die, with a short cooldown.
struct Roll;

impl Command for Roll {
    fn name(&self) -> &str {
        "roll"
    }

    fn description(&self) -> &str {
        "Roll a die (default 6 sides)"
    }

    fn cooldown_secs(&self) -> u64 {
        5
    }

    fn execute(&self, _ctx: &MessageContext, args: &[String]) -> Result<String, CommandError> {
        let sides: u64 = match args.first() {
            None => 6,
            Some(raw) => raw
                .parse()
                .map_err(|_| CommandError::InvalidArguments(format!("'{raw}' is not a number")))?,
        };
        if sides < 2 {
            return Err(CommandError::InvalidArguments(
                "a die needs at least 2 sides".into(),
            ));
        }
        // Deterministic pseudo-roll: no rand crate, no external deps.
        let seed = _ctx
            .timestamp()
            .wrapping_mul(31)
            .wrapping_add(sides.wrapping_mul(17))
            .wrapping_add(_ctx.raw().len() as u64);
        Ok(format!("🎲 rolled {} (1-{sides})", seed % sides + 1))
    }
}

/// `!ban <user> [reason]` - moderator-only example.
struct Ban;

impl Command for Ban {
    fn name(&self) -> &str {
        "ban"
    }

    fn description(&self) -> &str {
        "Ban a user (moderator only)"
    }

    fn permissions(&self) -> Role {
        Role::Moderator
    }

    fn execute(&self, _ctx: &MessageContext, args: &[String]) -> Result<String, CommandError> {
        let target = args
            .first()
            .ok_or_else(|| CommandError::InvalidArguments("usage: ban <user> [reason]".into()))?;
        let reason = if args.len() > 1 {
            args[1..].join(" ")
        } else {
            "no reason given".to_string()
        };
        Ok(format!("🔨 banned {target}: {reason}"))
    }
}

fn main() {
    let mut registry = CommandRegistry::new();
    registry.register(Box::new(Ping)).expect("unique ping");
    registry.register(Box::new(Roll)).expect("unique roll");
    registry.register(Box::new(Ban)).expect("unique ban");

    println!("== registered commands ==");
    for line in registry.list_help() {
        println!("  !{line}");
    }
    println!();

    let mut dispatcher = Dispatcher::new(registry);

    // (raw message, user, role, fake timestamp)
    let messages: &[(&str, &str, Role, u64)] = &[
        ("!ping", "alice", Role::User, 1_000),
        ("!P", "alice", Role::User, 1_001),
        ("!roll 20", "alice", Role::User, 1_002),
        ("!roll 20", "alice", Role::User, 1_004),
        ("!roll 20", "bob", Role::User, 1_004),
        ("!roll abc", "bob", Role::User, 1_010),
        ("!ban spammer advertising", "bob", Role::User, 1_011),
        ("!ban spammer advertising", "mod-dana", Role::Moderator, 1_011),
        ("!bann spammer", "mod-dana", Role::Moderator, 1_012),
        ("!help", "alice", Role::User, 1_013),
        ("hello there", "alice", Role::User, 1_014),
    ];

    println!("== simulated chat ==");
    for (raw, user, role, now) in messages {
        let ctx = MessageContext::builder(*user, "general")
            .raw(*raw)
            .timestamp(*now)
            .build();
        let outcome = dispatcher.dispatch_as(&ctx, raw, *now, *role);
        let rendered = match outcome {
            DispatchOutcome::Reply(text) => format!("Reply          -> {text}"),
            DispatchOutcome::Cooldown { remaining } => {
                format!("Cooldown       -> wait {remaining}s")
            }
            DispatchOutcome::PermissionDenied => "PermissionDenied".to_string(),
            DispatchOutcome::Unknown { suggestion } => match suggestion {
                Some(name) => format!("Unknown        -> did you mean !{name}?"),
                None => "Unknown        -> no close match".to_string(),
            },
            DispatchOutcome::Empty => "Empty          -> ignored".to_string(),
        };
        println!("  [{user:>8} | {role:>9}] {raw:<32} {rendered}");
    }
}
