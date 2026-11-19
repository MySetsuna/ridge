//! Strong typed identity for the Rust+egui client runtime (CHG-142).
//!
//! A bare [`PaneId`] and the workspace-bound [`PaneKey`] are distinct types on
//! purpose: every command that reaches the Host must name its exact
//! workspace/pane binding, and unbound ids must not silently coerce into
//! bound ones.

use std::fmt;
use uuid::Uuid;

macro_rules! uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        pub struct $name(pub Uuid);
        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

uuid_id!(
    /// Exact workspace identity as owned by the Kernel Host.
    WorkspaceId
);
uuid_id!(
    /// Bare pane identity; not bound to a workspace until wrapped in [`PaneKey`].
    PaneId
);

/// Workspace-bound pane key. Commands that act on a pane carry this, never a
/// bare [`PaneId`], so a recycled/guessed pane id can never cross workspaces.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PaneKey {
    pub workspace: WorkspaceId,
    pub pane: PaneId,
}

impl PaneKey {
    pub fn new(workspace: WorkspaceId, pane: PaneId) -> Self {
        Self { workspace, pane }
    }
}

impl fmt::Display for PaneKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.workspace, self.pane)
    }
}

/// Host runtime incarnation (kernel-published UUID string); events or
/// creations carrying an older epoch are stale and must reconcile first.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct RuntimeEpoch(pub String);
impl fmt::Display for RuntimeEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

macro_rules! u64_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name(pub u64);
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

u64_id!(
    /// Subscription generation; stale callbacks must not reach a newer view.
    SubscriptionGeneration
);
u64_id!(
    /// GPU resource generation; textures/atlas entries outlive their owner.
    GpuGeneration
);
u64_id!(
    /// Idempotency/ordering id carried by every dispatched command.
    CommandId
);
