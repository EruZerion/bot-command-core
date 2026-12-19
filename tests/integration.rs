//! End-to-end tests exercising only the public API.

use bot_command_core::parser::{parse, tokenize};
use bot_command_core::{
    Command, CommandError, CommandRegistry, DispatchOutcome, Dispatcher, MessageContext, Role,
    RegistryError,
};

/// A configurable command used across the tests.
struct TestCommand {
    name: &'static str,
    aliases: Vec<&'static str>,
    cooldown: u64,
    required: Role,
}

impl TestCommand {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            aliases: Vec::new(),
            cooldown: 0,
            required: Role::User,
        }
    }

    fn with_aliases(mut self, aliases: Vec<&'static str>) -> Self {
        self.aliases = aliases;
        self
    }

    fn with_cooldown(mut self, secs: u64) -> Self {
        self.cooldown = secs;
        self
    }

    fn requiring(mut self, role: Role) -> Self {
        self.required = role;
        self
    }
}

impl Command for TestCommand {
    fn name(&self) -> &str {
        self.name
    }

    fn aliases(&self) -> Vec<&str> {
        self.aliases.clone()
    }

    fn description(&self) -> &str {
        "a test command"
    }

    fn cooldown_secs(&self) -> u64 {
        self.cooldown
    }

    fn permissions(&self) -> Role {
        self.required
    }

    fn execute(&self, ctx: &MessageContext, args: &[String]) -> Result<String, CommandError> {
        Ok(format!(
            "{} ran for {} with [{}]",
            self.name,
            ctx.user_id,
            args.join("|")
        ))
    }
}

fn ctx(user: &str) -> MessageContext {
    MessageContext::builder(user, "channel-1").build()
}

fn registry_with(cmds: Vec<Box<dyn Command>>) -> CommandRegistry {
    let mut reg = CommandRegistry::new();
    for cmd in cmds {
        reg.register(cmd).expect("registration should succeed");
    }
    reg
}

// ---------------------------------------------------------------- parser ----

#[test]
fn parser_handles_quotes_and_escapes() {
    let parsed = parse("!", r#"!greet "hello world" 'good bye' plain\ text"#).unwrap();
    assert_eq!(parsed.name, "greet");
    assert_eq!(parsed.args, vec!["hello world", "good bye", "plain text"]);
}

#[test]
fn parser_handles_escaped_quotes_inside_quotes() {
    let parsed = parse("!", r#"!say "he said \"hi\"""#).unwrap();
    assert_eq!(parsed.args, vec![r#"he said "hi""#]);
}

#[test]
fn parser_returns_none_for_empty_or_prefix_only_input() {
    assert!(parse("!", "").is_none());
    assert!(parse("!", "   ").is_none());
    assert!(parse("!", "!").is_none());
    assert!(parse("!", "no prefix here").is_none());
}

#[test]
fn parser_keeps_unknown_flags_as_arguments() {
    let parsed = parse("!", "!deploy --dry-run --env prod").unwrap();
    assert_eq!(parsed.name, "deploy");
    assert_eq!(parsed.args, vec!["--dry-run", "--env", "prod"]);
}

#[test]
fn tokenizer_is_usable_on_its_own() {
    assert_eq!(tokenize(r#""a b" c\ d"#), vec!["a b", "c d"]);
}

// -------------------------------------------------------------- registry ----

#[test]
fn duplicate_command_name_is_rejected() {
    let mut reg = CommandRegistry::new();
    reg.register(Box::new(TestCommand::new("ping"))).unwrap();
    let err = reg
        .register(Box::new(TestCommand::new("ping")))
        .unwrap_err();
    assert_eq!(err, RegistryError::DuplicateName("ping".into()));
}

#[test]
fn duplicate_alias_across_commands_is_rejected() {
    let mut reg = CommandRegistry::new();
    reg.register(Box::new(
        TestCommand::new("balance").with_aliases(vec!["bal"]),
    ))
    .unwrap();
    let err = reg
        .register(Box::new(TestCommand::new("billing").with_aliases(vec!["bal"])))
        .unwrap_err();
    assert_eq!(err, RegistryError::DuplicateAlias("bal".into()));
}

#[test]
fn alias_cannot_shadow_another_command_name() {
    let mut reg = CommandRegistry::new();
    reg.register(Box::new(TestCommand::new("help"))).unwrap();
    let err = reg
        .register(Box::new(TestCommand::new("halp").with_aliases(vec!["help"])))
        .unwrap_err();
    assert_eq!(err, RegistryError::DuplicateAlias("help".into()));
}

#[test]
fn registry_resolves_aliases_case_insensitively() {
    let reg = registry_with(vec![Box::new(
        TestCommand::new("balance").with_aliases(vec!["bal", "b"]),
    )]);
    assert_eq!(reg.resolve("balance").unwrap().name(), "balance");
    assert_eq!(reg.resolve("BAL").unwrap().name(), "balance");
    assert_eq!(reg.resolve("B").unwrap().name(), "balance");
    assert!(reg.resolve("billing").is_none());
}

#[test]
fn help_listing_is_sorted() {
    let reg = registry_with(vec![
        Box::new(TestCommand::new("zeta")),
        Box::new(TestCommand::new("alpha").with_aliases(vec!["a"])),
    ]);
    let help = reg.list_help();
    assert_eq!(help[0], "alpha (aliases: a) - a test command");
    assert_eq!(help[1], "zeta - a test command");
}

// ------------------------------------------------------------ dispatcher ----

#[test]
fn successful_command_returns_reply() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(TestCommand::new("hello"))]));
    let message = ctx("alice");
    assert_eq!(
        dispatcher.dispatch(&message, "!hello world", 0),
        DispatchOutcome::Reply("hello ran for alice with [world]".into())
    );
}

#[test]
fn alias_dispatch_reaches_the_same_command() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(
        TestCommand::new("ping").with_aliases(vec!["p"]),
    )]));
    let message = ctx("alice");
    let by_name = dispatcher.dispatch(&message, "!ping", 0);
    let by_alias = dispatcher.dispatch(&message, "!P", 0);
    assert_eq!(by_name, by_alias);
}

#[test]
fn empty_input_returns_empty() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(TestCommand::new("ping"))]));
    assert_eq!(dispatcher.dispatch(&ctx("alice"), "", 0), DispatchOutcome::Empty);
    assert_eq!(
        dispatcher.dispatch(&ctx("alice"), "just chatting", 0),
        DispatchOutcome::Empty
    );
}

#[test]
fn cooldown_blocks_and_then_expires_with_fake_clock() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(
        TestCommand::new("slow").with_cooldown(30),
    )]));
    let message = ctx("alice");

    assert!(matches!(
        dispatcher.dispatch(&message, "!slow", 1_000),
        DispatchOutcome::Reply(_)
    ));
    assert_eq!(
        dispatcher.dispatch(&message, "!slow", 1_010),
        DispatchOutcome::Cooldown { remaining: 20 }
    );
    assert_eq!(
        dispatcher.dispatch(&message, "!slow", 1_029),
        DispatchOutcome::Cooldown { remaining: 1 }
    );
    assert!(matches!(
        dispatcher.dispatch(&message, "!slow", 1_030),
        DispatchOutcome::Reply(_)
    ));
}

#[test]
fn cooldown_is_tracked_per_user() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(
        TestCommand::new("slow").with_cooldown(30),
    )]));
    assert!(matches!(
        dispatcher.dispatch(&ctx("alice"), "!slow", 0),
        DispatchOutcome::Reply(_)
    ));
    assert!(matches!(
        dispatcher.dispatch(&ctx("alice"), "!slow", 1),
        DispatchOutcome::Cooldown { .. }
    ));
    assert!(matches!(
        dispatcher.dispatch(&ctx("bob"), "!slow", 1),
        DispatchOutcome::Reply(_)
    ));
}

#[test]
fn permission_denied_below_required_role() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(
        TestCommand::new("purge").requiring(Role::Admin),
    )]));
    let message = ctx("alice");

    assert_eq!(
        dispatcher.dispatch(&message, "!purge", 0),
        DispatchOutcome::PermissionDenied
    );
    assert_eq!(
        dispatcher.dispatch_as(&message, "!purge", 0, Role::Moderator),
        DispatchOutcome::PermissionDenied
    );
    assert!(matches!(
        dispatcher.dispatch_as(&message, "!purge", 0, Role::Admin),
        DispatchOutcome::Reply(_)
    ));
}

#[test]
fn unknown_command_suggests_closest_name() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![
        Box::new(TestCommand::new("help")),
        Box::new(TestCommand::new("balance")),
    ]));
    let message = ctx("alice");

    assert_eq!(
        dispatcher.dispatch(&message, "!hep", 0),
        DispatchOutcome::Unknown {
            suggestion: Some("help".into())
        }
    );
    assert_eq!(
        dispatcher.dispatch(&message, "!quantumflux", 0),
        DispatchOutcome::Unknown { suggestion: None }
    );
}

#[test]
fn unknown_command_matches_against_aliases_too() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(
        TestCommand::new("balance").with_aliases(vec!["bal"]),
    )]));
    assert_eq!(
        dispatcher.dispatch(&ctx("alice"), "!bl", 0),
        DispatchOutcome::Unknown {
            suggestion: Some("bal".into())
        }
    );
}

#[test]
fn custom_prefix_end_to_end() {
    let mut dispatcher = Dispatcher::with_prefix(
        registry_with(vec![Box::new(TestCommand::new("ping"))]),
        "/",
    );
    assert!(matches!(
        dispatcher.dispatch(&ctx("alice"), "/ping", 0),
        DispatchOutcome::Reply(_)
    ));
    assert_eq!(
        dispatcher.dispatch(&ctx("alice"), "!ping", 0),
        DispatchOutcome::Empty
    );
}

#[test]
fn quoted_arguments_reach_the_handler_intact() {
    let mut dispatcher = Dispatcher::new(registry_with(vec![Box::new(TestCommand::new("say"))]));
    assert_eq!(
        dispatcher.dispatch(&ctx("alice"), r#"!say "hello world" 'x y'"#, 0),
        DispatchOutcome::Reply("say ran for alice with [hello world|x y]".into())
    );
}
