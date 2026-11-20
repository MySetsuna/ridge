//! Editor crash recovery (CHG-168): the open tabs persist to a schema-
//! versioned recovery file — same-directory temp + rename atomic writes,
//! `.bak` backup, and corrupt originals preserved as `.corrupt-<ts>`.
//! Data is never dropped: a clean exit clears the file explicitly
//! (`clear`), so a crash keeps whatever the last snapshot held.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const RECOVERY_SCHEMA: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveredTab {
    pub path: String,
    pub content: String,
    /// The content as read: keeps the inline diff honest after restore.
    pub base_content: String,
    pub base_sha: String,
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RecoveryFile {
    schema: u32,
    tabs: Vec<RecoveredTab>,
}

pub struct RecoveryStore {
    path: PathBuf,
}

impl RecoveryStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Snapshot the open tabs atomically (temp + rename, `.bak` backup).
    pub fn save(&self, tabs: &[RecoveredTab]) -> Result<(), String> {
        let file = RecoveryFile {
            schema: RECOVERY_SCHEMA,
            tabs: tabs.to_vec(),
        };
        let bytes =
            serde_json::to_vec_pretty(&file).map_err(|error| format!("encode recovery: {error}"))?;
        if self.path.exists() {
            let mut backup = self.path.clone().into_os_string();
            backup.push(".bak");
            std::fs::copy(&self.path, PathBuf::from(backup))
                .map_err(|error| format!("backup recovery: {error}"))?;
        }
        let mut temp = self.path.clone().into_os_string();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, bytes).map_err(|error| format!("write recovery: {error}"))?;
        std::fs::rename(&temp, &self.path)
            .map_err(|error| format!("commit recovery: {error}"))
    }

    /// Load the snapshot. A corrupt file is preserved as `.corrupt-<ts>`
    /// and the load resolves to empty — nothing is destroyed.
    pub fn load(&self) -> Result<Vec<RecoveredTab>, String> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("read recovery: {error}")),
        };
        match serde_json::from_slice::<RecoveryFile>(&bytes) {
            Ok(file) if file.schema == RECOVERY_SCHEMA => Ok(file.tabs),
            _ => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|since| since.as_millis())
                    .unwrap_or(0);
                let mut corrupt = self.path.clone().into_os_string();
                corrupt.push(format!(".corrupt-{stamp}"));
                let _ = std::fs::rename(&self.path, PathBuf::from(corrupt));
                Ok(Vec::new())
            }
        }
    }

    /// Clean-exit clear: the recovery file is removed only here, never by
    /// a crash path.
    pub fn clear(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("clear recovery: {error}")),
        }
    }
}
