//! Shared typed Rust client for the Ridge kernel Host link (CHG-142).
//!
//! Architecture contract (L3-EGUI-CLIENT-RUNTIME): the Kernel/KernelHost stays
//! the sole owner of PTY, workspace, history and Host business state. Every
//! new Rust presentation entry (native egui, later the web client) talks to it
//! through this crate — strong typed ids, typed events through a bounded
//! (count + bytes) queue, ordered commands with [`ids::CommandId`], and a
//! single owned background link that cancels and joins on drop without ever
//! destroying Host sessions (detach by default).

pub mod events;
pub mod host_link;
pub mod ids;
#[cfg(not(target_arch = "wasm32"))]
pub mod probe;
pub mod transport;

pub use events::{HostCommand, HostEvent};
pub use host_link::HostLink;
pub use ids::{
    CommandId, GpuGeneration, PaneId, PaneKey, RuntimeEpoch, SubscriptionGeneration, WorkspaceId,
};
#[cfg(not(target_arch = "wasm32"))]
pub use probe::{boot_inprocess, OwnedKernel, SelfCheckReport};
pub use transport::{CoopLink, DisconnectedLink, KernelTransport, LinkPort, PollOutcome};

/// The kernel-side client contract (endpoint discovery, HTTP commands, output
/// leases) re-exported so presentation crates depend on `ridge-client` only.
/// Native-only for now; the web build wires its browser transport later.
#[cfg(not(target_arch = "wasm32"))]
pub use ridge_kernel::client as kernel_client;
#[cfg(not(target_arch = "wasm32"))]
pub use ridge_kernel::registry::KernelEndpoint;
