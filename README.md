# bot-command-core

[![Crates.io](https://img.shields.io/badge/dependencies-0-brightgreen)](#)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange)](#)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

A small, framework-agnostic Rust core for chat-bot command handling: parsing,
registry, permissions, cooldowns, and dispatch. **Zero dependencies, std only,
works fully offline.**

It does one job well: take a raw chat message, find the command it refers to,
check whether the sender may run it right now, run the handler, and describe
what to do with the result.

---

## 📸 Preview

![Preview bot-command-core](docs/preview-bot-command-core.png)

Contoh keluaran (dari dokumentasi repo).

## Why framework-agnostic?

Chat platforms all disagree on the details: Discord uses gateway events with
guild roles, Telegram sends updates with admin flags, WhatsApp delivers
webhooks with group metadata. What they share is the shape of the problem:

> *someone typed some text in a channel; figure out which command it is,
> whether they're allowed, whether they're spamming, and what to reply.*

`bot-command-core` implements exactly that middle layer with plain types:

- an adapter converts its platform payload into a [`MessageContext`]
- it maps platform privileges onto a [`Role`]
- it calls the [`Dispatcher`]
- it sends the [`DispatchOutcome`] back to the platform

Nothing in this crate knows about HTTP, JSON, async runtimes, or a specific
platform SDK, so the same core can back a Discord bot today and a WhatsApp bot
tomorrow without rewriting the command logic.

---

## Architecture

```text
                        ┌───────────────────────────────────────────────┐
  Discord / Telegram /  │                  bot-command-core             │
  WhatsApp adapter      │                                               │
        │               │   raw text                                    │
        ▼               │      │                                        │
 ┌─────────────┐        │      ▼                                        │
 │MessageContext│──────▶│  parser::parse(prefix, raw)                  │
 │ user_id     │        │      │  -> Option<ParsedCommand{name,args}>  │
 │ channel_id  │        │      ▼                                        │
 │ raw         │        │  registry::resolve(name | alias)              │
 │ timestamp   │        │      │  case-insensitive                     │
 └─────────────┘        │      ├── not found ──▶ Unknown{suggestion}    │
                        │      ▼                                        │
                        │  permissions: role >= command.permissions()   │
                        │      ├── too low ───▶ PermissionDenied        │
                        │      ▼                                        │
                        │  cooldown: per (user, command), injectable    │
                        │      ├── not ready ─▶ Cooldown{remaining}      │
                        │      ▼                                        │
                        │  command.execute(&ctx, &args)                 │
                        │      │                                        │
                        │      ▼                                        │
                        │  DispatchOutcome { Reply, Cooldown,           │
                        │                     PermissionDenied,         │
                        │                     Unknown, Empty }          │
                        └───────────────────────┬───────────────────────┘
                                                ▼
                                        adapter sends reply
```

Source layout:

```text
src/
├── lib.rs          public API + crate docs
├── context.rs      MessageContext and its builder
├── command.rs      the Command trait
├── registry.rs     CommandRegistry (unique names & aliases)
├── parser.rs       prefix handling, quotes, escapes
├── dispatcher.rs   Dispatcher + DispatchOutcome + cooldowns
├── permissions.rs  Role::{User, Moderator, Admin}
├── error.rs        CommandError
├── suggestion.rs   hand-written Levenshtein for "did you mean...?"
└── bin/demo.rs     runnable demo
tests/
└── integration.rs  end-to-end tests through the public API
```

---

## Quick start

Requires Rust 1.70 or newer.

```bash
cargo test          # run the full suite
cargo run --bin demo
```

Add it to your own project:

```toml
[dependencies]
bot-command-core = { path = "../bot-command-core" }
```

Minimal bot loop:

```rust
use bot_command_core::{
    CommandRegistry, DispatchOutcome, Dispatcher, MessageContext, Role,
};

fn handle(dispatcher: &mut Dispatcher, user: &str, channel: &str, text: &str, now: u64) {
    let ctx = MessageContext::builder(user, channel).raw(text).timestamp(now).build();

    match dispatcher.dispatch_as(&ctx, text, now, Role::User) {
        DispatchOutcome::Reply(reply) => println!("bot -> {reply}"),
        DispatchOutcome::Cooldown { remaining } => println!("bot -> wait {remaining}s"),
        DispatchOutcome::PermissionDenied => println!("bot -> you can't do that"),
        DispatchOutcome::Unknown { suggestion: Some(name) } => {
            println!("bot -> did you mean !{name}?")
        }
        DispatchOutcome::Unknown { suggestion: None } | DispatchOutcome::Empty => {}
    }
}

fn main() {
    let registry = CommandRegistry::new();
    let mut dispatcher = Dispatcher::new(registry);
    handle(&mut dispatcher, "alice", "general", "!ping", 0);
}
```

---

## Implementing a Command

Implement the `Command` trait. Only `name`, `description` and `execute` are
required; everything else has sensible defaults.

```rust
use bot_command_core::{Command, CommandError, MessageContext, Role};

struct Ban;

impl Command for Ban {
    fn name(&self) -> &str { "ban" }

    fn aliases(&self) -> Vec<&str> { vec!["banish"] }

    fn description(&self) -> &str { "Ban a user from the channel" }

    fn cooldown_secs(&self) -> u64 { 10 }

    fn permissions(&self) -> Role { Role::Moderator }

    fn execute(&self, ctx: &MessageContext, args: &[String]) -> Result<String, CommandError> {
        let target = args
            .first()
            .ok_or_else(|| CommandError::InvalidArguments("usage: ban <user> [reason]".into()))?;
        let reason = args.get(1..).map(|r| r.join(" ")).unwrap_or_default();
        // ... call your moderation API here ...
        Ok(format!("banned {target} in {} ({reason})", ctx.channel_id))
    }
}
```

Then register it:

```rust
# use bot_command_core::{CommandRegistry, Command, CommandError, MessageContext};
# struct Ban;
# impl Command for Ban {
#     fn name(&self) -> &str { "ban" }
#     fn description(&self) -> &str { "Ban a user" }
#     fn execute(&self, _c: &MessageContext, _a: &[String]) -> Result<String, CommandError> { Ok(String::new()) }
# }
let mut registry = CommandRegistry::new();
registry.register(Box::new(Ban))?;
# Ok::<(), bot_command_core::RegistryError>(())
```

Registration fails if the name or any alias is already taken (names and
aliases share one namespace), so `!help` can never silently mean two things.

---

## Dispatcher behavior

| Situation | Outcome | Typical adapter action |
|---|---|---|
| Empty message, whitespace, or prefix with no command | `Empty` | Ignore |
| Name/alias not registered, close match exists | `Unknown { suggestion: Some(name) }` | Reply "did you mean `!name`?" |
| Name/alias not registered, nothing close | `Unknown { suggestion: None }` | Reply "unknown command, try `!help`" |
| Sender role below `command.permissions()` | `PermissionDenied` | Reply "you can't do that" |
| Same user + same command inside `cooldown_secs()` | `Cooldown { remaining }` | Reply "wait Ns" |
| Handler returns `Ok(text)` | `Reply(text)` | Send text to the channel |
| Handler returns `Err(CommandError::PermissionDenied)` | `PermissionDenied` | Reply "you can't do that" |
| Handler returns `Err(CommandError::Cooldown(n))` | `Cooldown { remaining: n }` | Reply "wait Ns" |
| Handler returns any other `Err` | `Reply("error: ...")` | Send the formatted error |

Notes:

- Lookup is **case-insensitive**: `!PING`, `!Ping` and `!ping` are the same command.
- Cooldowns are keyed by `(user_id, canonical command name)`, so aliases share
  the cooldown of their command, and one user cannot block another.
- Time is injected (`now_secs`), so tests use a fake clock and results are
  deterministic. The core never reads the system clock.
- The prefix is configurable: `Dispatcher::with_prefix(registry, "/")`.
- Arguments support `"double"` and `'single'` quotes, `\ ` escaped spaces and
  `\"` escaped quotes. Unknown flags such as `--verbose` are passed through to
  the handler untouched.

---

## Testing

```bash
cargo test
```

The suite covers unit tests in every module, the doctests in the public docs,
and `tests/integration.rs` which drives the public API end to end: quoted and
escaped arguments, duplicate name/alias rejection, alias resolution, cooldown
expiry with a fake clock, permission denial, unknown-command suggestions and a
successful command reply.

Because there are no dependencies, tests run offline and need no lockfile
changes beyond the crate itself.

---

## Roadmap

- [ ] `discord-adapter` crate: gateway events -> `MessageContext`, role mapping -> `Role`
- [ ] `whatsapp-adapter` crate: webhook payloads, group admin detection
- [ ] `telegram-adapter` crate: update polling, admin flags
- [ ] Optional `help` command built on `CommandRegistry::list_help`
- [ ] Persistent cooldown store behind a trait (for multi-process bots)
- [ ] Subcommand support (`!config set prefix /`)

The core will stay dependency-free; adapters belong in separate crates.

---

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).
Please read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) first, and report
security issues privately as described in [SECURITY.md](SECURITY.md).

## License

MIT © 2026 EruZerion. See [LICENSE](LICENSE).

[`MessageContext`]: src/context.rs
[`Role`]: src/permissions.rs
[`Dispatcher`]: src/dispatcher.rs
[`DispatchOutcome`]: src/dispatcher.rs
