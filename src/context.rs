//! Message context passed to every command handler.

/// Everything a handler needs to know about the incoming message.
///
/// Adapters build a `MessageContext` from their platform payload (Discord
/// gateway event, Telegram update, WhatsApp webhook) so handlers never depend
/// on a specific API shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageContext {
    /// Stable identifier of the sender (platform user id as a string).
    pub user_id: String,
    /// Channel, chat or group the message came from.
    pub channel_id: String,
    /// The raw message text exactly as received, prefix included.
    pub raw: String,
    /// Unix timestamp (seconds) of when the message was sent.
    pub timestamp: u64,
}

impl MessageContext {
    /// Starts building a context with the two identifiers that are always required.
    pub fn builder(user_id: impl Into<String>, channel_id: impl Into<String>) -> MessageContextBuilder {
        MessageContextBuilder {
            user_id: user_id.into(),
            channel_id: channel_id.into(),
            raw: String::new(),
            timestamp: 0,
        }
    }

    /// Raw text of the message, prefix included.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Sender identifier.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    /// Channel identifier.
    pub fn channel_id(&self) -> &str {
        &self.channel_id
    }

    /// Message timestamp in seconds since the Unix epoch.
    pub fn timestamp(&self) -> u64 {
        self.timestamp
    }
}

/// Fluent builder for [`MessageContext`].
#[derive(Debug, Clone)]
pub struct MessageContextBuilder {
    user_id: String,
    channel_id: String,
    raw: String,
    timestamp: u64,
}

impl MessageContextBuilder {
    /// Sets the raw message text.
    pub fn raw(mut self, raw: impl Into<String>) -> Self {
        self.raw = raw.into();
        self
    }

    /// Sets the Unix timestamp in seconds.
    pub fn timestamp(mut self, timestamp: u64) -> Self {
        self.timestamp = timestamp;
        self
    }

    /// Builds the final context.
    pub fn build(self) -> MessageContext {
        MessageContext {
            user_id: self.user_id,
            channel_id: self.channel_id,
            raw: self.raw,
            timestamp: self.timestamp,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_every_field() {
        let ctx = MessageContext::builder("u1", "c1")
            .raw("!ping")
            .timestamp(1_700_000_000)
            .build();

        assert_eq!(ctx.user_id, "u1");
        assert_eq!(ctx.channel_id, "c1");
        assert_eq!(ctx.raw, "!ping");
        assert_eq!(ctx.timestamp, 1_700_000_000);
    }

    #[test]
    fn builder_defaults_raw_and_timestamp() {
        let ctx = MessageContext::builder("u2", "c2").build();
        assert_eq!(ctx.raw(), "");
        assert_eq!(ctx.timestamp(), 0);
    }

    #[test]
    fn accessors_return_stored_values() {
        let ctx = MessageContext::builder("user-7", "chan-9")
            .raw("hello")
            .timestamp(42)
            .build();
        assert_eq!(ctx.user_id(), "user-7");
        assert_eq!(ctx.channel_id(), "chan-9");
        assert_eq!(ctx.raw(), "hello");
        assert_eq!(ctx.timestamp(), 42);
    }
}
