pub mod downloader;
pub mod driver;
pub mod manifest;
pub mod port_inspector;
pub mod port_registry;
pub mod supervisor;

pub use downloader::{
    extract_zip_atomic_swap, extract_zip_atomic_swap_with_limits, sanitize_url_for_display,
    validate_sha256_hex, verify_file_sha256, ChecksumReport, DownloadControl, DownloadManager,
    DownloadProgress, DownloadProxyConfig, DownloadState, ZipExtractionLimits,
    DEFAULT_ZIP_MAX_ENTRIES, DEFAULT_ZIP_MAX_ENTRY_BYTES, DEFAULT_ZIP_MAX_TOTAL_BYTES,
};
pub use driver::{NonShellExecSpec, PlatformSupport, ServiceCategory, ServiceDriver};
pub use manifest::{
    BundledToolEntry, ServiceManifest, ServiceManifestEntry, EXPECTED_BUNDLED_TOOL_COUNT,
    EXPECTED_BUILTIN_MODULE_COUNT,
};
pub use port_inspector::{
    diagnose_port_conflicts, inspect_http_sys_suspects, inspect_live_tcp_ports, LivePortOwner,
    PortConflictDiagnosis,
};
pub use port_registry::{
    GlobalPortRegistry, PortAllocation, PortBandTag, PortOwnerKind, PortProtocol,
};
pub use supervisor::{is_pid_running, ProcessSupervisor, SupervisedProcessInfo};
