//! Typed events and commands crossing the Host link (CHG-142).
//!
//! Events flow one way (worker -> single UI writer) through a bounded queue;
//! commands flow the other way with an explicit [`CommandId`] and a single
//! dispatch point. Nothing here silently drops: queue overflow applies
//! backpressure on the producer or an explicit error to the caller.

use crate::ids::{CommandId, PaneKey, RuntimeEpoch, WorkspaceId, PaneId};

/// Something that happened on the Host, observed through the shared client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// Link is live against a kernel with this runtime incarnation.
    Connected { runtime_epoch: RuntimeEpoch },
    /// A spawned terminal is attached and streaming.
    PaneReady { pane: PaneKey, cols: u16, rows: u16 },
    /// One ordered output batch from the pane's output lease.
    Output { pane: PaneKey, bytes: Vec<u8> },
    /// The lease reported a gap: the consumer must fall back to a snapshot
    /// (resync) instead of trusting the delta stream.
    Lagged { pane: PaneKey },
    /// The pane is gone on the Host side.
    PaneClosed { pane: PaneKey },
    /// Terminal state for a dispatched command. `ok=false` carries the real
    /// error text; failures are never hidden or turned into successes.
    CommandFinished {
        id: CommandId,
        ok: bool,
        error: Option<String>,
    },
    /// Link-level fault that did not fit a command result.
    Fault { context: String, error: String },
    /// The link stopped watching; sessions/pipes are left untouched (detach).
    Detached { reason: String },
}

impl HostEvent {
    /// Approximate queue byte cost; the event queue bounds both count and bytes.
    pub fn approx_bytes(&self) -> usize {
        match self {
            HostEvent::Output { bytes, .. } => bytes.len() + 64,
            _ => 64,
        }
    }
}

/// A UI intent for the Host. Dispatch order equals submission order; every
/// command finishes with a matching [`HostEvent::CommandFinished`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCommand {
    /// Create an independent terminal (product path `create_independent_terminal`)
    /// and attach its output lease.
    SpawnTerminal {
        id: CommandId,
        workspace: WorkspaceId,
        pane: PaneId,
        entry: String,
        cwd: String,
    },
    /// Ordered stdin bytes for the exact workspace-bound pane.
    WriteStdin {
        id: CommandId,
        pane: PaneKey,
        bytes: Vec<u8>,
    },
    /// Resize the exact workspace-bound pane.
    Resize {
        id: CommandId,
        pane: PaneKey,
        cols: u16,
        rows: u16,
    },
    /// Stop watching and release leases; sessions keep running (default
    /// close-UI behavior).
    Detach { id: CommandId },
    /// Explicit user close of one pane: the Kernel really destroys the PTY.
    /// Distinct from [`HostCommand::Detach`] — UI shutdown never does this.
    DestroyPane {
        id: CommandId,
        pane: PaneKey,
    },
}
