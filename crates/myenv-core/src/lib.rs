pub mod config;
pub mod db;
pub mod dispatch;
pub mod error;
pub mod paths;
pub mod platform;

pub use config::Settings;
pub use dispatch::{dispatch_cli_mode, parse_cli_mode, CliMode};
pub use error::{ErrorCode, MyEnvError, MyEnvResult};
pub use paths::{
    detect_cloud_sync_provider, guard_non_cloud_sync_dir, resolve_data_dir, DataDirSource,
    MyEnvPaths, ResolvedDataDir,
};
pub use platform::{NonShellCommand, OsPlatform, WindowsPlatform};

use chrono::{DateTime, Utc};
use rand::RngCore;
use std::time::SystemTime;
use uuid::{Builder, Uuid};

/// Returns the current UTC timestamp using `std::time::SystemTime` (pure Rust, no `raw-dylib`).
pub fn utc_now() -> DateTime<Utc> {
    DateTime::<Utc>::from(SystemTime::now())
}

/// Returns the current UTC timestamp formatted as RFC 3339.
pub fn utc_now_rfc3339() -> String {
    utc_now().to_rfc3339()
}

/// Generates an RFC 4122 random UUID v4 using `rand` OS CSPRNG without `getrandom 0.4` `raw-dylib`.
pub fn new_uuid_v4() -> Uuid {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    Builder::from_random_bytes(bytes).into_uuid()
}
