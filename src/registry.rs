//! Command registry: unique names and aliases, case-insensitive lookup.

use std::collections::HashMap;
use std::fmt;

use crate::command::Command;

/// Errors returned when a command cannot be registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// Another command already owns this name (or alias).
    DuplicateName(String),
    /// Another command already uses this alias (or name).
    DuplicateAlias(String),
    /// A command lists the same alias twice, or an alias equals its own name.
    SelfConflictingAlias {
        /// The command name that declared the alias.
        command: String,
        /// The alias that collides.
        alias: String,
    },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::DuplicateName(name) => {
                write!(f, "duplicate command name: '{name}'")
            }
            RegistryError::DuplicateAlias(alias) => {
                write!(f, "duplicate command alias: '{alias}'")
            }
            RegistryError::SelfConflictingAlias { command, alias } => write!(
                f,
                "command '{command}' declares conflicting alias '{alias}'"
            ),
        }
    }
}

impl std::error::Error for RegistryError {}

/// Holds every registered command and resolves names or aliases to handlers.
///
/// Lookup is case-insensitive (`!PING`, `!Ping` and `!ping` are the same command)
/// and both names and aliases share one namespace, so no two commands can ever
/// answer to the same word.
#[derive(Default)]
pub struct CommandRegistry {
    commands: Vec<Box<dyn Command>>,
    /// lowercased name/alias -> index into `commands`
    index: HashMap<String, usize>,
}

impl fmt::Debug for CommandRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandRegistry")
            .field("commands", &self.commands.len())
            .finish()
    }
}

impl CommandRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a command, rejecting duplicate names and aliases.
    ///
    /// Names and aliases live in the same namespace: an alias may not equal
    /// another command's name, nor another command's alias.
    pub fn register(&mut self, command: Box<dyn Command>) -> Result<(), RegistryError> {
        let name = command.name().to_string();
        if name.trim().is_empty() {
            return Err(RegistryError::DuplicateName(name));
        }
        let name_key = normalize(&name);
        if self.index.contains_key(&name_key) {
            return Err(RegistryError::DuplicateName(name));
        }

        let aliases: Vec<String> = command.aliases().into_iter().map(str::to_string).collect();
        let mut seen: Vec<String> = vec![name_key.clone()];
        for alias in &aliases {
            let alias_key = normalize(alias);
            if seen.contains(&alias_key) {
                return Err(RegistryError::SelfConflictingAlias {
                    command: name,
                    alias: alias.clone(),
                });
            }
            if self.index.contains_key(&alias_key) {
                return Err(RegistryError::DuplicateAlias(alias.clone()));
            }
            seen.push(alias_key);
        }

        let idx = self.commands.len();
        for key in seen {
            self.index.insert(key, idx);
        }
        self.commands.push(command);
        Ok(())
    }

    /// Resolves a name or alias (case-insensitive) to its command.
    pub fn resolve(&self, name: &str) -> Option<&dyn Command> {
        self.index
            .get(&normalize(name))
            .map(|&idx| self.commands[idx].as_ref())
    }

    /// Number of registered commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Returns `true` when no command is registered.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Iterates over registered commands in registration order.
    pub fn commands(&self) -> impl Iterator<Item = &dyn Command> {
        self.commands.iter().map(|c| c.as_ref())
    }

    /// Every invokable name and alias, lowercased and sorted (used for suggestions).
    pub fn all_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.index.keys().cloned().collect();
        names.sort();
        names
    }

    /// Help lines for every command, sorted alphabetically by name.
    ///
    /// Format: `name (aliases: a, b) - description`.
    pub fn list_help(&self) -> Vec<String> {
        let mut lines: Vec<(String, String)> = self
            .commands
            .iter()
            .map(|cmd| {
                let aliases = cmd.aliases();
                let suffix = if aliases.is_empty() {
                    String::new()
                } else {
                    format!(" (aliases: {})", aliases.join(", "))
                };
                (
                    cmd.name().to_lowercase(),
                    format!("{}{} - {}", cmd.name(), suffix, cmd.description()),
                )
            })
            .collect();
        lines.sort_by(|a, b| a.0.cmp(&b.0));
        lines.into_iter().map(|(_, line)| line).collect()
    }
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::MessageContext;
    use crate::error::CommandError;

    struct Stub {
        name: &'static str,
        aliases: Vec<&'static str>,
        description: &'static str,
    }

    impl Command for Stub {
        fn name(&self) -> &str {
            self.name
        }
        fn aliases(&self) -> Vec<&str> {
            self.aliases.clone()
        }
        fn description(&self) -> &str {
            self.description
        }
        fn execute(&self, _c: &MessageContext, _a: &[String]) -> Result<String, CommandError> {
            Ok(format!("{} ran", self.name))
        }
    }

    fn stub(name: &'static str, aliases: Vec<&'static str>, description: &'static str) -> Box<dyn Command> {
        Box::new(Stub {
            name,
            aliases,
            description,
        })
    }

    #[test]
    fn register_and_resolve_by_name() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", vec![], "Ping the bot")).unwrap();
        assert_eq!(reg.len(), 1);
        assert!(!reg.is_empty());
        assert_eq!(reg.resolve("ping").unwrap().name(), "ping");
    }

    #[test]
    fn resolve_is_case_insensitive() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("Ping", vec!["p"], "Ping the bot")).unwrap();
        assert!(reg.resolve("ping").is_some());
        assert!(reg.resolve("PING").is_some());
        assert!(reg.resolve("P").is_some());
    }

    #[test]
    fn resolve_by_alias() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("balance", vec!["bal", "b"], "Show balance"))
            .unwrap();
        assert_eq!(reg.resolve("bal").unwrap().name(), "balance");
        assert_eq!(reg.resolve("B").unwrap().name(), "balance");
    }

    #[test]
    fn unknown_name_resolves_to_none() {
        let reg = CommandRegistry::new();
        assert!(reg.resolve("nope").is_none());
    }

    #[test]
    fn duplicate_name_is_rejected() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", vec![], "first")).unwrap();
        let err = reg.register(stub("ping", vec![], "second")).unwrap_err();
        assert_eq!(err, RegistryError::DuplicateName("ping".into()));
        assert_eq!(reg.len(), 1, "failed registration must not insert");
    }

    #[test]
    fn duplicate_name_is_case_insensitive() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", vec![], "first")).unwrap();
        let err = reg.register(stub("PING", vec![], "second")).unwrap_err();
        assert_eq!(err, RegistryError::DuplicateName("PING".into()));
    }

    #[test]
    fn duplicate_alias_across_commands_is_rejected() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("balance", vec!["bal"], "Show balance"))
            .unwrap();
        let err = reg
            .register(stub("billing", vec!["bal"], "Show billing"))
            .unwrap_err();
        assert_eq!(err, RegistryError::DuplicateAlias("bal".into()));
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn alias_colliding_with_existing_name_is_rejected() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("help", vec![], "Show help")).unwrap();
        let err = reg.register(stub("halp", vec!["help"], "Alias clash")).unwrap_err();
        assert_eq!(err, RegistryError::DuplicateAlias("help".into()));
    }

    #[test]
    fn name_colliding_with_existing_alias_is_rejected() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("balance", vec!["bal"], "Show balance"))
            .unwrap();
        let err = reg.register(stub("bal", vec![], "Clash")).unwrap_err();
        assert_eq!(err, RegistryError::DuplicateName("bal".into()));
    }

    #[test]
    fn alias_equal_to_own_name_is_rejected() {
        let mut reg = CommandRegistry::new();
        let err = reg.register(stub("say", vec!["say"], "Echo")).unwrap_err();
        assert_eq!(
            err,
            RegistryError::SelfConflictingAlias {
                command: "say".into(),
                alias: "say".into()
            }
        );
    }

    #[test]
    fn repeated_alias_within_one_command_is_rejected() {
        let mut reg = CommandRegistry::new();
        let err = reg.register(stub("say", vec!["s", "s"], "Echo")).unwrap_err();
        assert_eq!(
            err,
            RegistryError::SelfConflictingAlias {
                command: "say".into(),
                alias: "s".into()
            }
        );
    }

    #[test]
    fn failed_registration_leaves_no_partial_index_entries() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ok", vec!["o"], "Fine")).unwrap();
        // Second alias collides, so neither the name nor the first alias may be indexed.
        assert!(reg.register(stub("bad", vec!["b", "o"], "Broken")).is_err());
        assert!(reg.resolve("bad").is_none());
        assert!(reg.resolve("b").is_none());
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn list_help_is_sorted_by_name() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("zebra", vec![], "Last")).unwrap();
        reg.register(stub("alpha", vec!["a"], "First")).unwrap();
        reg.register(stub("middle", vec![], "Middle")).unwrap();

        let help = reg.list_help();
        assert_eq!(
            help,
            vec![
                "alpha (aliases: a) - First".to_string(),
                "middle - Middle".to_string(),
                "zebra - Last".to_string(),
            ]
        );
    }

    #[test]
    fn all_names_contains_names_and_aliases_sorted() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("ping", vec!["p"], "Ping")).unwrap();
        assert_eq!(reg.all_names(), vec!["p".to_string(), "ping".to_string()]);
    }

    #[test]
    fn commands_iterates_in_registration_order() {
        let mut reg = CommandRegistry::new();
        reg.register(stub("b", vec![], "B")).unwrap();
        reg.register(stub("a", vec![], "A")).unwrap();
        let names: Vec<&str> = reg.commands().map(|c| c.name()).collect();
        assert_eq!(names, vec!["b", "a"]);
    }

    #[test]
    fn registry_error_display() {
        assert_eq!(
            RegistryError::DuplicateName("x".into()).to_string(),
            "duplicate command name: 'x'"
        );
        assert_eq!(
            RegistryError::DuplicateAlias("y".into()).to_string(),
            "duplicate command alias: 'y'"
        );
    }

    #[test]
    fn empty_name_is_rejected() {
        let mut reg = CommandRegistry::new();
        assert!(reg.register(stub("  ", vec![], "blank")).is_err());
    }
}
