//! # bot-command-core
//!
//! A small, dependency-free core for chat-bot command handling.
//!
//! It does one job well: take a raw chat message, find the command it refers
//! to, check permissions and cooldowns, run the handler, and describe what to
//! do with the result. Platform adapters (Discord, WhatsApp, Telegram) only
//! need to translate their payload into a [`MessageContext`] and send the
//! [`DispatchOutcome`] back.
//!
//! ## Pipeline
//!
//! ```text
//! raw text ──► parser::parse ──► registry::resolve ──► permissions ──► cooldown ──► execute
//!                                                                            │
//!                                                              DispatchOutcome ◄┘
//! ```
//!
//! ## Example
//!
//! ```
//! use bot_command_core::{
//!     Command, CommandError, CommandRegistry, Dispatcher, DispatchOutcome,
//!     MessageContext, Role,
//! };
//!
//! struct Ping;
//! impl Command for Ping {
//!     fn name(&self) -> &str { "ping" }
//!     fn description(&self) -> &str { "Replies with pong" }
//!     fn execute(&self, _ctx: &MessageContext, _args: &[String]) -> Result<String, CommandError> {
//!         Ok("pong".into())
//!     }
//! }
//!
//! let mut registry = CommandRegistry::new();
//! registry.register(Box::new(Ping)).unwrap();
//!
//! let mut dispatcher = Dispatcher::new(registry);
//! let ctx = MessageContext::builder("user-1", "channel-1").raw("!ping").build();
//! assert_eq!(
//!     dispatcher.dispatch(&ctx, "!ping", 0),
//!     DispatchOutcome::Reply("pong".into())
//! );
//! assert_eq!(dispatcher.dispatch(&ctx, "!pign", 0), DispatchOutcome::Unknown {
//!     suggestion: Some("ping".into()),
//! });
//! let _ = Role::User;
//! ```
//!
//! ## Modules
//!
//! - [`context`] – [`MessageContext`] and its builder
//! - [`command`] – the [`Command`] trait
//! - [`registry`] – [`CommandRegistry`] with unique names and aliases
//! - [`parser`] – prefix stripping and quoted/escaped argument splitting
//! - [`dispatcher`] – [`Dispatcher`] and [`DispatchOutcome`]
//! - [`permissions`] – the ordered [`Role`] enum
//! - [`error`] – [`CommandError`]
//! - [`suggestion`] – hand-written Levenshtein distance for "did you mean ...?"

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod command;
pub mod context;
pub mod dispatcher;
pub mod error;
pub mod parser;
pub mod permissions;
pub mod registry;
pub mod suggestion;

pub use command::Command;
pub use context::{MessageContext, MessageContextBuilder};
pub use dispatcher::{DispatchOutcome, Dispatcher, MAX_SUGGESTION_DISTANCE};
pub use error::CommandError;
pub use parser::{parse, tokenize, ParsedCommand};
pub use permissions::Role;
pub use registry::{CommandRegistry, RegistryError};
pub use suggestion::{levenshtein, suggest};
