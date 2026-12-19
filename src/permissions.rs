//! Minimal role-based permission model.
//!
//! The core deliberately ships the smallest useful model: three ordered roles.
//! Adapters map their platform's permission system (Discord roles, Telegram
//! admin flags, WhatsApp group admins) onto [`Role`] before dispatching.

use std::fmt;

/// The role of the user who sent a message.
///
/// Ordering is meaningful: `User < Moderator < Admin`, so a command that
/// requires `Moderator` also accepts `Admin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Role {
    /// A regular chat participant.
    #[default]
    User,
    /// Can moderate the channel (delete messages, mute users, ...).
    Moderator,
    /// Full control over the bot and the channel.
    Admin,
}

impl Role {
    /// Returns `true` when `self` is at least as privileged as `required`.
    pub fn satisfies(self, required: Role) -> bool {
        self >= required
    }

    /// Lower-case, stable identifier suitable for logs and config files.
    pub fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Moderator => "moderator",
            Role::Admin => "admin",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_are_ordered_from_least_to_most_privileged() {
        assert!(Role::User < Role::Moderator);
        assert!(Role::Moderator < Role::Admin);
    }

    #[test]
    fn satisfies_respects_hierarchy() {
        assert!(Role::Admin.satisfies(Role::Moderator));
        assert!(Role::Moderator.satisfies(Role::Moderator));
        assert!(Role::User.satisfies(Role::User));
        assert!(!Role::User.satisfies(Role::Moderator));
        assert!(!Role::Moderator.satisfies(Role::Admin));
    }

    #[test]
    fn display_and_as_str_agree() {
        assert_eq!(Role::Admin.to_string(), "admin");
        assert_eq!(Role::Moderator.as_str(), "moderator");
        assert_eq!(Role::default(), Role::User);
    }
}
