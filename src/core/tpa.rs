//! In-memory teleport requests (`/tpa`, `/tphere`) with chat-button ids.
//!
//! Requests never reach the database: they live for `timeout` seconds and
//! answer "expired" afterwards.

use std::collections::BTreeSet;

/// Who moves when a request is accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TpaKind {
    /// `/tpa`: the requester teleports to the target.
    ToTarget,
    /// `/tphere`: the target teleports to the requester.
    Here,
}

/// One pending request.
#[derive(Clone, Debug, PartialEq)]
pub struct TpaRequest {
    /// The short id the chat buttons carry.
    pub id: String,
    pub kind: TpaKind,
    /// The requester's UUID key.
    pub from: String,
    pub from_name: String,
    /// The target's UUID key.
    pub to: String,
    pub to_name: String,
    /// Unix seconds when the request expires.
    pub expires: i64,
}

impl TpaRequest {
    /// Who teleports when this request is accepted.
    pub fn mover(&self) -> &str {
        match self.kind {
            TpaKind::ToTarget => &self.from,
            TpaKind::Here => &self.to,
        }
    }
}

/// The board of pending requests.
#[derive(Debug, Default)]
pub struct TpaBoard {
    requests: Vec<TpaRequest>,
    counter: u64,
}

impl TpaBoard {
    /// Opens a request, or refuses with a readable line (self-request, the
    /// target already has a pending request from this player).
    pub fn open(
        &mut self,
        kind: TpaKind,
        from: &str,
        from_name: &str,
        to: &str,
        to_name: &str,
        now: i64,
        timeout: i64,
    ) -> Result<String, String> {
        if from == to {
            return Err("you cannot teleport to yourself".to_owned());
        }
        self.purge(now);
        if self
            .requests
            .iter()
            .any(|r| r.from == from && r.to == to && r.kind == kind)
        {
            return Err("you already have a pending request to that player".to_owned());
        }
        self.counter = self.counter.wrapping_add(1);
        let id = format!("{:x}", now.wrapping_mul(31).wrapping_add(self.counter as i64));
        let id = short_token(&id);
        self.requests.push(TpaRequest {
            id: id.clone(),
            kind,
            from: from.to_owned(),
            from_name: from_name.to_owned(),
            to: to.to_owned(),
            to_name: to_name.to_owned(),
            expires: now + timeout.max(1),
        });
        Ok(id)
    }

    /// Accepts a request by id; answers the request when `by` is its target.
    pub fn accept(&mut self, id: &str, by: &str, now: i64) -> Option<TpaRequest> {
        self.resolve(id, by, true, now)
    }

    /// Denies a request by id.
    pub fn deny(&mut self, id: &str, by: &str, now: i64) -> Option<TpaRequest> {
        self.resolve(id, by, false, now)
    }

    fn resolve(&mut self, id: &str, by: &str, accepted: bool, now: i64) -> Option<TpaRequest> {
        self.purge(now);
        let index = self
            .requests
            .iter()
            .position(|r| r.id == id && r.to == by)?;
        let request = self.requests.remove(index);
        let _ = accepted;
        Some(request)
    }

    /// Drops expired requests.
    pub fn purge(&mut self, now: i64) {
        self.requests.retain(|r| r.expires > now);
    }

    /// Pending requests where `uuid` is the target (their buttons).
    pub fn pending_for(&self, uuid: &str, now: i64) -> Vec<&TpaRequest> {
        self.requests
            .iter()
            .filter(|r| r.to == uuid && r.expires > now)
            .collect()
    }

    /// How many requests a player currently has out.
    pub fn pending_from(&self, uuid: &str, now: i64) -> usize {
        self.requests
            .iter()
            .filter(|r| r.from == uuid && r.expires > now)
            .count()
    }

    /// Every currently valid target of `uuid`'s requests (used by tests).
    pub fn pending_targets(&self, uuid: &str, now: i64) -> BTreeSet<String> {
        self.requests
            .iter()
            .filter(|r| r.from == uuid && r.expires > now)
            .map(|r| r.to.clone())
            .collect()
    }
}

/// The first 6 hex digits, which is plenty for a short-lived button id.
fn short_token(hex: &str) -> String {
    hex.chars().take(6).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> TpaBoard {
        TpaBoard::default()
    }

    #[test]
    fn request_lifecycle() {
        let mut board = board();
        let id = board
            .open(TpaKind::ToTarget, "u1", "Steve", "u2", "Alex", 1000, 60)
            .unwrap();
        assert_eq!(board.pending_from("u1", 1000), 1);
        assert_eq!(board.pending_for("u2", 1000).len(), 1);
        let request = board.accept(&id, "u2", 1010).unwrap();
        assert_eq!(request.mover(), "u1");
        assert!(board.pending_for("u2", 1010).is_empty());
    }

    #[test]
    fn only_the_target_resolves() {
        let mut board = board();
        let id = board
            .open(TpaKind::Here, "u1", "Steve", "u2", "Alex", 1000, 60)
            .unwrap();
        assert!(board.accept(&id, "u3", 1001).is_none());
        assert_eq!(board.pending_from("u1", 1001), 1);
        let request = board.deny(&id, "u2", 1002).unwrap();
        assert_eq!(request.mover(), "u2");
    }

    #[test]
    fn requests_expire() {
        let mut board = board();
        let id = board
            .open(TpaKind::ToTarget, "u1", "Steve", "u2", "Alex", 1000, 60)
            .unwrap();
        assert!(board.accept(&id, "u2", 1061).is_none());
    }

    #[test]
    fn self_requests_refuse_and_duplicates_stop() {
        let mut board = board();
        assert!(board.open(TpaKind::ToTarget, "u1", "S", "u1", "S", 0, 60).is_err());
        board.open(TpaKind::ToTarget, "u1", "S", "u2", "A", 0, 60).unwrap();
        assert!(board
            .open(TpaKind::ToTarget, "u1", "S", "u2", "A", 1, 60)
            .is_err());
        // The other direction is a different request.
        board.open(TpaKind::ToTarget, "u2", "A", "u1", "S", 1, 60).unwrap();
        // And /tphere to the same pair is independent.
        board.open(TpaKind::Here, "u1", "S", "u2", "A", 2, 60).unwrap();
    }
}
