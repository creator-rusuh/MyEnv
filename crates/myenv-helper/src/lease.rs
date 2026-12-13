use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Default TTL in seconds for an active or queued elevation lease (`ARCHITECTURE.md §3.2`).
pub const DEFAULT_LEASE_TTL_SECS: i64 = 60;

/// Maximum number of concurrent elevated helper operations permitted.
pub const MAX_CONCURRENT_LEASES: usize = 1;

/// Currently active elevation lease granting exclusive access to helper RPC / UAC elevation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevationLease {
    pub lease_id: String,
    pub requester_id: String,
    pub operation: String,
    pub acquired_at_utc: i64,
    pub expires_at_utc: i64,
}

/// Waiting ticket in the FIFO elevation queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedLeaseTicket {
    pub lease_id: String,
    pub requester_id: String,
    pub operation: String,
    pub enqueued_at_utc: i64,
    pub expires_at_utc: i64,
}

/// Outcome returned by [`ElevationLeaseQueue::enqueue_or_acquire`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LeaseAcquireOutcome {
    Acquired {
        lease: ElevationLease,
    },
    Queued {
        ticket: QueuedLeaseTicket,
        position: usize,
    },
}

impl LeaseAcquireOutcome {
    pub fn lease_id(&self) -> &str {
        match self {
            Self::Acquired { lease } => &lease.lease_id,
            Self::Queued { ticket, .. } => &ticket.lease_id,
        }
    }

    pub fn is_acquired(&self) -> bool {
        matches!(self, Self::Acquired { .. })
    }
}

/// Snapshot of the FIFO elevation lease queue suitable for Tauri IPC & UI observability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevationLeaseStatus {
    pub active_lease: Option<ElevationLease>,
    pub queued_count: usize,
    pub queue_ids: Vec<String>,
}

/// Strict FIFO elevation lease queue enforcing `max_concurrent = 1` so overlapping UAC prompts
/// or concurrent hosts/CA/DNS mutations can never race (`ARCHITECTURE.md §3.2`).
#[derive(Debug, Clone)]
pub struct ElevationLeaseQueue {
    lease_ttl_secs: i64,
    active_lease: Option<ElevationLease>,
    queue: VecDeque<QueuedLeaseTicket>,
}

impl Default for ElevationLeaseQueue {
    fn default() -> Self {
        Self::new(DEFAULT_LEASE_TTL_SECS)
    }
}

impl ElevationLeaseQueue {
    /// Creates a new FIFO elevation lease queue with the given TTL (minimum 1 second).
    pub fn new(lease_ttl_secs: i64) -> Self {
        Self {
            lease_ttl_secs: lease_ttl_secs.max(1),
            active_lease: None,
            queue: VecDeque::new(),
        }
    }

    pub fn lease_ttl_secs(&self) -> i64 {
        self.lease_ttl_secs
    }

    pub fn max_concurrent(&self) -> usize {
        MAX_CONCURRENT_LEASES
    }

    pub fn active_lease(&self) -> Option<&ElevationLease> {
        self.active_lease.as_ref()
    }

    /// Acquires the single active elevation lease immediately if idle, or enqueues a FIFO ticket
    /// behind the active holder. Automatically prunes expired leases before evaluating availability.
    pub fn enqueue_or_acquire(
        &mut self,
        requester_id: impl Into<String>,
        operation: impl Into<String>,
        now_utc: i64,
    ) -> LeaseAcquireOutcome {
        self.prune_expired(now_utc);

        let lease_id = new_uuid_v4().to_string();
        let requester_id = requester_id.into();
        let operation = operation.into();
        let expires_at_utc = now_utc.saturating_add(self.lease_ttl_secs);

        if self.active_lease.is_none() && self.queue.is_empty() {
            let lease = ElevationLease {
                lease_id,
                requester_id,
                operation,
                acquired_at_utc: now_utc,
                expires_at_utc,
            };
            self.active_lease = Some(lease.clone());
            LeaseAcquireOutcome::Acquired { lease }
        } else {
            let ticket = QueuedLeaseTicket {
                lease_id,
                requester_id,
                operation,
                enqueued_at_utc: now_utc,
                expires_at_utc,
            };
            self.queue.push_back(ticket.clone());
            LeaseAcquireOutcome::Queued {
                ticket,
                position: self.queue.len(),
            }
        }
    }

    /// Releases the active lease (promoting the next non-expired FIFO waiter, if any) OR cancels
    /// a queued waiter ticket matching `lease_id`.
    pub fn release(&mut self, lease_id: &str, now_utc: i64) -> MyEnvResult<Option<ElevationLease>> {
        if self
            .active_lease
            .as_ref()
            .is_some_and(|active| active.lease_id == lease_id)
        {
            self.active_lease = None;
            self.prune_expired_queue_only(now_utc);
            return Ok(self.promote_next_fifo(now_utc));
        }

        if let Some(idx) = self.queue.iter().position(|t| t.lease_id == lease_id) {
            self.queue.remove(idx);
            self.prune_expired(now_utc);
            return Ok(None);
        }

        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!("Elevation lease '{lease_id}' was not found or already released"),
        ))
    }

    /// Prunes expired active leases and expired queued tickets at `now_utc`.
    /// If the active lease expired, immediately promotes the next non-expired FIFO waiter.
    /// Returns the list of expired `lease_id`s removed.
    pub fn prune_expired(&mut self, now_utc: i64) -> Vec<String> {
        let mut expired_ids = Vec::new();

        if let Some(active) = &self.active_lease {
            if active.expires_at_utc <= now_utc {
                if let Some(removed) = self.active_lease.take() {
                    expired_ids.push(removed.lease_id);
                }
            }
        }

        expired_ids.extend(self.prune_expired_queue_only(now_utc));

        if self.active_lease.is_none() {
            let _ = self.promote_next_fifo(now_utc);
        }

        expired_ids
    }

    /// Returns a serializable snapshot of the active lease and queued ticket IDs for UI/IPC.
    pub fn snapshot_status(&self) -> ElevationLeaseStatus {
        ElevationLeaseStatus {
            active_lease: self.active_lease.clone(),
            queued_count: self.queue.len(),
            queue_ids: self.queue.iter().map(|t| t.lease_id.clone()).collect(),
        }
    }

    fn prune_expired_queue_only(&mut self, now_utc: i64) -> Vec<String> {
        let mut expired = Vec::new();
        let mut remaining = VecDeque::with_capacity(self.queue.len());
        while let Some(ticket) = self.queue.pop_front() {
            if ticket.expires_at_utc <= now_utc {
                expired.push(ticket.lease_id);
            } else {
                remaining.push_back(ticket);
            }
        }
        self.queue = remaining;
        expired
    }

    fn promote_next_fifo(&mut self, now_utc: i64) -> Option<ElevationLease> {
        let next = self.queue.pop_front()?;
        let promoted = ElevationLease {
            lease_id: next.lease_id,
            requester_id: next.requester_id,
            operation: next.operation,
            acquired_at_utc: now_utc,
            expires_at_utc: now_utc.saturating_add(self.lease_ttl_secs),
        };
        self.active_lease = Some(promoted.clone());
        Some(promoted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_single_concurrency_fifo_order_and_handoff_on_release() {
        let mut queue = ElevationLeaseQueue::default();
        assert_eq!(queue.lease_ttl_secs(), DEFAULT_LEASE_TTL_SECS);
        assert_eq!(queue.max_concurrent(), 1);

        let t0 = 1_765_000_000i64;
        let first = queue.enqueue_or_acquire("site-1", "write_hosts_block", t0);
        assert!(first.is_acquired());
        let first_id = first.lease_id().to_string();

        let second = queue.enqueue_or_acquire("site-2", "install_root_ca", t0 + 1);
        assert!(matches!(
            second,
            LeaseAcquireOutcome::Queued { position: 1, .. }
        ));
        let second_id = second.lease_id().to_string();

        let third = queue.enqueue_or_acquire("site-3", "flush_dns", t0 + 2);
        assert!(matches!(
            third,
            LeaseAcquireOutcome::Queued { position: 2, .. }
        ));
        let third_id = third.lease_id().to_string();

        let snap = queue.snapshot_status();
        assert_eq!(
            snap.active_lease.as_ref().map(|l| l.lease_id.as_str()),
            Some(first_id.as_str())
        );
        assert_eq!(snap.queued_count, 2);
        assert_eq!(snap.queue_ids, vec![second_id.clone(), third_id.clone()]);

        // Releasing first hands off strictly to second (FIFO)
        let promoted_second = queue
            .release(&first_id, t0 + 5)
            .expect("release first should succeed")
            .expect("second should be promoted");
        assert_eq!(promoted_second.lease_id, second_id);
        assert_eq!(promoted_second.requester_id, "site-2");
        assert_eq!(promoted_second.acquired_at_utc, t0 + 5);
        assert_eq!(
            promoted_second.expires_at_utc,
            t0 + 5 + DEFAULT_LEASE_TTL_SECS
        );

        let snap2 = queue.snapshot_status();
        assert_eq!(snap2.queued_count, 1);
        assert_eq!(snap2.queue_ids, vec![third_id.clone()]);

        // Releasing second hands off to third
        let promoted_third = queue
            .release(&second_id, t0 + 10)
            .unwrap()
            .expect("third should be promoted");
        assert_eq!(promoted_third.lease_id, third_id);

        // Releasing third empties the queue
        let none_left = queue.release(&third_id, t0 + 12).unwrap();
        assert!(none_left.is_none());
        let final_snap = queue.snapshot_status();
        assert!(final_snap.active_lease.is_none());
        assert_eq!(final_snap.queued_count, 0);
        assert!(final_snap.queue_ids.is_empty());

        // Double release returns error
        assert_eq!(
            queue.release(&third_id, t0 + 13).unwrap_err().code,
            ErrorCode::ErrHelperRequired
        );
    }

    #[test]
    fn expiry_pruning_promotes_fresh_fifo_waiter_and_drops_stale_tickets() {
        let mut queue = ElevationLeaseQueue::new(30);
        let t0 = 1_765_000_000i64;

        let lease1 = queue.enqueue_or_acquire("req-1", "write_hosts_block", t0);
        let id1 = lease1.lease_id().to_string();

        // Enqueued at t0 + 5 -> expires at t0 + 35
        let stale_waiter = queue.enqueue_or_acquire("req-stale", "flush_dns", t0 + 5);
        let id_stale = stale_waiter.lease_id().to_string();

        // Enqueued at t0 + 25 -> expires at t0 + 55
        let fresh_waiter = queue.enqueue_or_acquire("req-fresh", "install_root_ca", t0 + 25);
        let id_fresh = fresh_waiter.lease_id().to_string();

        // At t0 + 40: lease1 (exp t0+30) and stale_waiter (exp t0+35) both expired;
        // fresh_waiter (exp t0+55) must be promoted automatically!
        let expired = queue.prune_expired(t0 + 40);
        assert_eq!(expired, vec![id1, id_stale]);

        let status = queue.snapshot_status();
        let active = status
            .active_lease
            .expect("fresh waiter should be promoted");
        assert_eq!(active.lease_id, id_fresh);
        assert_eq!(active.requester_id, "req-fresh");
        assert_eq!(active.acquired_at_utc, t0 + 40);
        assert_eq!(active.expires_at_utc, t0 + 70);
        assert_eq!(status.queued_count, 0);
    }
}
