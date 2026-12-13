use crate::port_registry::{
    GlobalPortRegistry, PortBandTag, PortOwnerKind, PortProtocol, PORT_DNS,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::nic_dns::{
    clear_dns_snapshot, list_windows_nic_dns, load_dns_snapshot, save_dns_snapshot, NicDnsAdapter,
    NicDnsSnapshot,
};
use myenv_core::utc_now_rfc3339;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// Maximum retained DNS query log entries in bounded ring buffer.
pub const MAX_EMBEDDED_DNS_LOGS: usize = 200;

/// Canonical filename persisting NIC DNS rollback state under `<DataDir>`.
pub const NIC_DNS_SNAPSHOT_FILENAME: &str = "nic-dns-snapshot.json";

/// Default wildcard TLD served by MyEnv Local Wildcard DNS (`34`).
pub const DEFAULT_DNS_TLD: &str = "test";

const MAX_DNS_PACKET_BYTES: usize = 4096;
const DNS_ANSWER_TTL_SECONDS: u32 = 60;

/// Resolution source tag matching `phase4_ipc_contract.md §3.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsQuerySource {
    WildcardLocal,
    Nxdomain,
    Refused,
}

/// Single DNS query log row (`phase4_ipc_contract.md §3.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsQueryLogEntry {
    pub timestamp_utc: String,
    pub query_name: String,
    pub record_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_ip: Option<String>,
    pub source: DnsQuerySource,
}

/// Live status snapshot returned by `network_dns_status` / `toggle` / `restore` (`phase4_ipc_contract.md §3.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedDnsStatus {
    pub running: bool,
    pub bind_addr: String,
    pub port: u16,
    pub tld: String,
    pub precedence_rule: String,
    pub nic_snapshot_armed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nic_snapshot_captured_at: Option<String>,
    pub adapters: Vec<NicDnsAdapter>,
    pub queries_handled: u64,
    pub recent_queries: Vec<DnsQueryLogEntry>,
}

/// Returns `<DataDir>\nic-dns-snapshot.json`.
pub fn nic_dns_snapshot_path(data_dir: &Path) -> PathBuf {
    data_dir.join(NIC_DNS_SNAPSHOT_FILENAME)
}

/// Validates a wildcard TLD label (e.g. `test`, `local`, `localhost`).
pub fn validate_dns_tld(raw: &str) -> MyEnvResult<String> {
    let trimmed = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    if trimmed.len() < 2
        || trimmed.len() > 32
        || trimmed.starts_with('-')
        || trimmed.ends_with('-')
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid wildcard DNS TLD '{raw}': expected 2..=32 ASCII label characters (e.g. 'test')"),
        ));
    }
    Ok(trimmed)
}

/// Arms `<DataDir>\nic-dns-snapshot.json` by capturing current read-only Windows NIC DNS adapter
/// settings if no snapshot is already armed (preserving the original pre-MyEnv DNS servers!).
pub fn arm_nic_dns_snapshot(data_dir: &Path) -> MyEnvResult<NicDnsSnapshot> {
    let path = nic_dns_snapshot_path(data_dir);
    if let Some(existing) = load_dns_snapshot(&path)? {
        return Ok(existing);
    }
    let snapshot = NicDnsSnapshot::capture_current()?;
    save_dns_snapshot(&path, &snapshot)?;
    Ok(snapshot)
}

/// Loads and clears `<DataDir>\nic-dns-snapshot.json`, returning the pre-MyEnv adapter snapshot
/// for restoration cleanly on stop/shutdown.
pub fn restore_nic_dns_snapshot(data_dir: &Path) -> MyEnvResult<Option<NicDnsSnapshot>> {
    let path = nic_dns_snapshot_path(data_dir);
    let existing = load_dns_snapshot(&path)?;
    if existing.is_some() {
        let _ = clear_dns_snapshot(&path)?;
    }
    Ok(existing)
}

fn precedence_rule_for(tld: &str) -> String {
    format!(
        "Windows hosts entries take precedence over Local Wildcard DNS (*.{tld} -> 127.0.0.1 / ::1); non-matching domains return NXDOMAIN."
    )
}

struct DnsSharedState {
    tld: String,
    queries_handled: AtomicU64,
    recent_queries: Mutex<VecDeque<DnsQueryLogEntry>>,
}

impl DnsSharedState {
    fn record_query(
        &self,
        query_name: String,
        record_type: String,
        resolved_ip: Option<String>,
        source: DnsQuerySource,
    ) {
        self.queries_handled.fetch_add(1, Ordering::Relaxed);
        let entry = DnsQueryLogEntry {
            timestamp_utc: utc_now_rfc3339(),
            query_name,
            record_type,
            resolved_ip,
            source,
        };
        if let Ok(mut guard) = self.recent_queries.lock() {
            if guard.len() >= MAX_EMBEDDED_DNS_LOGS {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }
}

struct RunningDnsHandle {
    bind_addr: String,
    port: u16,
    tld: String,
    shared: Arc<DnsSharedState>,
    shutdown_tx: watch::Sender<bool>,
    udp_task: JoinHandle<()>,
    tcp_task: JoinHandle<()>,
}

/// Pure-Rust async Tokio RFC 1035 Local Wildcard DNS server (UDP + TCP) answering `A -> 127.0.0.1`
/// and `AAAA -> ::1` for `*.<tld>` and `NXDOMAIN` for non-matching domains, paired with
/// `<DataDir>\nic-dns-snapshot.json` rollback tracking.
pub struct EmbeddedDnsServer {
    data_dir: PathBuf,
    inner: Mutex<Option<RunningDnsHandle>>,
    last_config: Mutex<(String, u16)>,
}

impl std::fmt::Debug for EmbeddedDnsServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let st = self.status();
        f.debug_struct("EmbeddedDnsServer")
            .field("running", &st.running)
            .field("bind_addr", &st.bind_addr)
            .field("port", &st.port)
            .field("tld", &st.tld)
            .finish()
    }
}

impl EmbeddedDnsServer {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            inner: Mutex::new(None),
            last_config: Mutex::new((DEFAULT_DNS_TLD.to_string(), PORT_DNS)),
        }
    }

    pub fn status(&self) -> EmbeddedDnsStatus {
        let snapshot = load_dns_snapshot(&nic_dns_snapshot_path(&self.data_dir))
            .ok()
            .flatten();
        let nic_snapshot_armed = snapshot.is_some();
        let nic_snapshot_captured_at = snapshot.as_ref().map(|s| s.captured_at_utc.clone());
        let adapters = snapshot
            .map(|s| s.adapters)
            .unwrap_or_else(|| list_windows_nic_dns().unwrap_or_default());

        if let Ok(guard) = self.inner.lock() {
            if let Some(handle) = guard.as_ref() {
                let queries_handled = handle.shared.queries_handled.load(Ordering::Relaxed);
                let recent_queries = handle
                    .shared
                    .recent_queries
                    .lock()
                    .map(|q| q.iter().cloned().collect())
                    .unwrap_or_default();
                return EmbeddedDnsStatus {
                    running: true,
                    bind_addr: handle.bind_addr.clone(),
                    port: handle.port,
                    tld: handle.tld.clone(),
                    precedence_rule: precedence_rule_for(&handle.tld),
                    nic_snapshot_armed,
                    nic_snapshot_captured_at,
                    adapters,
                    queries_handled,
                    recent_queries,
                };
            }
        }

        let (tld, port) = self
            .last_config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| (DEFAULT_DNS_TLD.to_string(), PORT_DNS));
        EmbeddedDnsStatus {
            running: false,
            bind_addr: format!("127.0.0.1:{port}"),
            port,
            tld: tld.clone(),
            precedence_rule: precedence_rule_for(&tld),
            nic_snapshot_armed,
            nic_snapshot_captured_at,
            adapters,
            queries_handled: 0,
            recent_queries: Vec::new(),
        }
    }

    /// Starts UDP + TCP RFC 1035 listeners strictly on `127.0.0.1:<port>` (supports `port == 0`
    /// for ephemeral test binding) and optionally arms `<DataDir>\nic-dns-snapshot.json`.
    pub async fn start(
        &self,
        tld: &str,
        port: u16,
        arm_snapshot: bool,
        mut port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedDnsStatus> {
        let valid_tld = validate_dns_tld(tld)?;
        let _ = self.stop(false, port_registry.as_deref_mut()).await;

        if port > 0 {
            if let Some(reg) = port_registry.as_deref_mut() {
                reg.reserve(
                    port,
                    PortProtocol::Udp,
                    PortOwnerKind::BuiltinService,
                    "dns",
                    PortBandTag::Core,
                    false,
                )?;
                if let Err(err) = reg.reserve(
                    port,
                    PortProtocol::Tcp,
                    PortOwnerKind::BuiltinService,
                    "dns",
                    PortBandTag::Core,
                    false,
                ) {
                    reg.release_owner(PortOwnerKind::BuiltinService, "dns");
                    return Err(err);
                }
            }
        }

        let (udp_socket, tcp_listener, bound_port) = match bind_udp_and_tcp_loopback(port).await {
            Ok(pair) => pair,
            Err(err) => {
                if let Some(reg) = port_registry {
                    reg.release_owner(PortOwnerKind::BuiltinService, "dns");
                }
                return Err(err);
            }
        };

        if arm_snapshot {
            let _ = arm_nic_dns_snapshot(&self.data_dir)?;
        }

        let shared = Arc::new(DnsSharedState {
            tld: valid_tld.clone(),
            queries_handled: AtomicU64::new(0),
            recent_queries: Mutex::new(VecDeque::with_capacity(MAX_EMBEDDED_DNS_LOGS)),
        });

        let (shutdown_tx, mut udp_shutdown) = watch::channel(false);
        let mut tcp_shutdown = shutdown_tx.subscribe();

        let udp_shared = Arc::clone(&shared);
        let udp_task = tokio::spawn(async move {
            let mut buf = vec![0u8; MAX_DNS_PACKET_BYTES];
            loop {
                tokio::select! {
                    _ = udp_shutdown.changed() => {
                        if *udp_shutdown.borrow() {
                            break;
                        }
                    }
                    recv_res = udp_socket.recv_from(&mut buf) => {
                        let Ok((len, peer)) = recv_res else {
                            break;
                        };
                        if let Some(resp) = handle_dns_wire_packet(&buf[..len], &udp_shared) {
                            let _ = udp_socket.send_to(&resp, peer).await;
                        }
                    }
                }
            }
        });

        let tcp_shared = Arc::clone(&shared);
        let tcp_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = tcp_shutdown.changed() => {
                        if *tcp_shutdown.borrow() {
                            break;
                        }
                    }
                    accept_res = tcp_listener.accept() => {
                        let Ok((stream, _peer)) = accept_res else {
                            break;
                        };
                        let conn_shared = Arc::clone(&tcp_shared);
                        tokio::spawn(async move {
                            handle_dns_tcp_stream(stream, conn_shared).await;
                        });
                    }
                }
            }
        });

        if let Ok(mut cfg) = self.last_config.lock() {
            *cfg = (valid_tld.clone(), bound_port);
        }
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(RunningDnsHandle {
                bind_addr: format!("127.0.0.1:{bound_port}"),
                port: bound_port,
                tld: valid_tld,
                shared,
                shutdown_tx,
                udp_task,
                tcp_task,
            });
        }

        Ok(self.status())
    }

    /// Stops the UDP + TCP DNS listeners, releases port reservations, and optionally restores/clears
    /// the armed `<DataDir>\nic-dns-snapshot.json`.
    pub async fn stop(
        &self,
        clear_snapshot: bool,
        port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedDnsStatus> {
        let taken = self.inner.lock().ok().and_then(|mut g| g.take());
        if let Some(handle) = taken {
            let _ = handle.shutdown_tx.send(true);
            let _ = tokio::time::timeout(Duration::from_secs(3), handle.udp_task).await;
            let _ = tokio::time::timeout(Duration::from_secs(3), handle.tcp_task).await;
        }
        if let Some(reg) = port_registry {
            reg.release_owner(PortOwnerKind::BuiltinService, "dns");
        }
        if clear_snapshot {
            let _ = restore_nic_dns_snapshot(&self.data_dir)?;
        }
        Ok(self.status())
    }

    /// Restores and clears the persisted NIC DNS snapshot and returns updated status.
    pub fn restore_nic_dns(&self) -> MyEnvResult<EmbeddedDnsStatus> {
        let _ = restore_nic_dns_snapshot(&self.data_dir)?;
        Ok(self.status())
    }

    pub fn signal_stop_sync(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.shutdown_tx.send(true);
                handle.udp_task.abort();
                handle.tcp_task.abort();
            }
        }
    }
}

impl Drop for EmbeddedDnsServer {
    fn drop(&mut self) {
        self.signal_stop_sync();
    }
}

async fn bind_udp_and_tcp_loopback(port: u16) -> MyEnvResult<(UdpSocket, TcpListener, u16)> {
    let attempts = if port == 0 { 5 } else { 1 };
    let mut last_err = String::new();
    for _ in 0..attempts {
        let udp = match UdpSocket::bind(SocketAddr::from(([127, 0, 0, 1], port))).await {
            Ok(sock) => sock,
            Err(e) => {
                last_err = format!("UDP bind failed on 127.0.0.1:{port}: {e}");
                continue;
            }
        };
        let bound_port = udp
            .local_addr()
            .map_err(|e| MyEnvError::from_io("Failed reading DNS UDP local_addr", e))?
            .port();
        match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], bound_port))).await {
            Ok(tcp) => return Ok((udp, tcp, bound_port)),
            Err(e) => {
                last_err = format!("TCP bind failed on 127.0.0.1:{bound_port}: {e}");
                continue;
            }
        }
    }
    Err(MyEnvError::new(
        ErrorCode::ErrPortInUse,
        format!("Failed binding Embedded DNS Server on 127.0.0.1:{port} ({last_err})"),
    ))
}

async fn handle_dns_tcp_stream(mut stream: TcpStream, shared: Arc<DnsSharedState>) {
    let mut len_prefix = [0u8; 2];
    if tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut len_prefix))
        .await
        .is_err()
    {
        return;
    }
    let msg_len = u16::from_be_bytes(len_prefix) as usize;
    if !(12..=MAX_DNS_PACKET_BYTES).contains(&msg_len) {
        return;
    }
    let mut buf = vec![0u8; msg_len];
    if tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut buf))
        .await
        .is_err()
    {
        return;
    }
    if let Some(resp) = handle_dns_wire_packet(&buf, &shared) {
        if let Ok(resp_len) = u16::try_from(resp.len()) {
            let _ = stream.write_all(&resp_len.to_be_bytes()).await;
            let _ = stream.write_all(&resp).await;
            let _ = stream.shutdown().await;
        }
    }
}

/// Evaluates whether a DNS query name matches `*.<tld>` or exact `<tld>` (case-insensitive).
pub fn matches_wildcard_tld(qname: &str, tld: &str) -> bool {
    let norm_name = qname.trim().trim_end_matches('.').to_ascii_lowercase();
    let norm_tld = tld.trim().trim_start_matches('.').to_ascii_lowercase();
    if norm_name.is_empty() || norm_tld.is_empty() {
        return false;
    }
    norm_name == norm_tld || norm_name.ends_with(&format!(".{norm_tld}"))
}

/// Parses an RFC 1035 DNS wire query and synthesizes the wire response packet.
fn handle_dns_wire_packet(req: &[u8], shared: &DnsSharedState) -> Option<Vec<u8>> {
    if req.len() < 12 {
        return None;
    }

    let id_hi = req[0];
    let id_lo = req[1];
    let req_flags = u16::from_be_bytes([req[2], req[3]]);
    let qr = (req_flags >> 15) & 0x01;
    if qr != 0 {
        // Ignore response packets
        return None;
    }
    let opcode = (req_flags >> 11) & 0x0F;
    let rd_bit = req_flags & 0x0100;
    let qdcount = u16::from_be_bytes([req[4], req[5]]);
    if qdcount == 0 {
        return None;
    }

    let (qname, name_end) = parse_dns_qname(req, 12)?;
    if name_end + 4 > req.len() {
        return None;
    }
    let qtype = u16::from_be_bytes([req[name_end], req[name_end + 1]]);
    let qclass = u16::from_be_bytes([req[name_end + 2], req[name_end + 3]]);
    let question_end = name_end + 4;
    let record_type = qtype_label(qtype);

    let (rcode, answers, resolved_ip, source): (u16, Vec<Vec<u8>>, Option<String>, DnsQuerySource) =
        if opcode != 0 || qclass != 1 {
            (5, Vec::new(), None, DnsQuerySource::Refused)
        } else if matches_wildcard_tld(&qname, &shared.tld) {
            match qtype {
                1 => (
                    0,
                    vec![build_a_loopback_answer()],
                    Some("127.0.0.1".to_string()),
                    DnsQuerySource::WildcardLocal,
                ),
                28 => (
                    0,
                    vec![build_aaaa_loopback_answer()],
                    Some("::1".to_string()),
                    DnsQuerySource::WildcardLocal,
                ),
                255 => (
                    0,
                    vec![build_a_loopback_answer(), build_aaaa_loopback_answer()],
                    Some("127.0.0.1".to_string()),
                    DnsQuerySource::WildcardLocal,
                ),
                _ => (0, Vec::new(), None, DnsQuerySource::WildcardLocal),
            }
        } else {
            (3, Vec::new(), None, DnsQuerySource::Nxdomain)
        };

    shared.record_query(qname, record_type, resolved_ip, source);

    let resp_flags: u16 = 0x8400 | rd_bit | (rcode & 0x000F);
    let ancount = answers.len() as u16;
    let mut out = Vec::with_capacity(question_end + answers.len() * 28);
    out.push(id_hi);
    out.push(id_lo);
    out.extend_from_slice(&resp_flags.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT = 1
    out.extend_from_slice(&ancount.to_be_bytes()); // ANCOUNT
    out.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    out.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    out.extend_from_slice(&req[12..question_end]);
    for ans in answers {
        out.extend_from_slice(&ans);
    }
    Some(out)
}

fn parse_dns_qname(packet: &[u8], start: usize) -> Option<(String, usize)> {
    let mut idx = start;
    let mut labels = Vec::new();
    let mut total_len = 0usize;

    loop {
        if idx >= packet.len() {
            return None;
        }
        let len_byte = packet[idx];
        if len_byte == 0 {
            idx += 1;
            break;
        }
        // Reject pointer compression inside question name
        if (len_byte & 0xC0) != 0 {
            return None;
        }
        let label_len = len_byte as usize;
        if label_len > 63 || idx + 1 + label_len > packet.len() {
            return None;
        }
        total_len += label_len + 1;
        if total_len > 255 {
            return None;
        }
        let label_bytes = &packet[idx + 1..idx + 1 + label_len];
        let label = std::str::from_utf8(label_bytes).ok()?;
        labels.push(label.to_ascii_lowercase());
        idx += 1 + label_len;
    }

    Some((labels.join("."), idx))
}

fn qtype_label(qtype: u16) -> String {
    match qtype {
        1 => "A".to_string(),
        2 => "NS".to_string(),
        5 => "CNAME".to_string(),
        6 => "SOA".to_string(),
        12 => "PTR".to_string(),
        15 => "MX".to_string(),
        16 => "TXT".to_string(),
        28 => "AAAA".to_string(),
        33 => "SRV".to_string(),
        65 => "HTTPS".to_string(),
        255 => "ANY".to_string(),
        other => format!("TYPE{other}"),
    }
}

fn build_a_loopback_answer() -> Vec<u8> {
    let mut rr = Vec::with_capacity(16);
    rr.extend_from_slice(&[0xC0, 0x0C]); // Name pointer to QNAME at offset 12
    rr.extend_from_slice(&1u16.to_be_bytes()); // TYPE = A
    rr.extend_from_slice(&1u16.to_be_bytes()); // CLASS = IN
    rr.extend_from_slice(&DNS_ANSWER_TTL_SECONDS.to_be_bytes());
    rr.extend_from_slice(&4u16.to_be_bytes()); // RDLENGTH = 4
    rr.extend_from_slice(&[127, 0, 0, 1]);
    rr
}

fn build_aaaa_loopback_answer() -> Vec<u8> {
    let mut rr = Vec::with_capacity(28);
    rr.extend_from_slice(&[0xC0, 0x0C]); // Name pointer to QNAME at offset 12
    rr.extend_from_slice(&28u16.to_be_bytes()); // TYPE = AAAA
    rr.extend_from_slice(&1u16.to_be_bytes()); // CLASS = IN
    rr.extend_from_slice(&DNS_ANSWER_TTL_SECONDS.to_be_bytes());
    rr.extend_from_slice(&16u16.to_be_bytes()); // RDLENGTH = 16
    rr.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    rr
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::new_uuid_v4;
    use std::env;
    use std::fs;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn build_dns_query(tx_id: u16, domain: &str, qtype: u16) -> Vec<u8> {
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&tx_id.to_be_bytes());
        pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // Standard query, RD=1
        pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT=1
        pkt.extend_from_slice(&0u16.to_be_bytes());
        pkt.extend_from_slice(&0u16.to_be_bytes());
        pkt.extend_from_slice(&0u16.to_be_bytes());
        for label in domain.split('.') {
            pkt.push(label.len() as u8);
            pkt.extend_from_slice(label.as_bytes());
        }
        pkt.push(0);
        pkt.extend_from_slice(&qtype.to_be_bytes());
        pkt.extend_from_slice(&1u16.to_be_bytes()); // IN
        pkt
    }

    #[tokio::test]
    async fn embedded_dns_answers_a_aaaa_for_wildcard_tld_and_nxdomain_for_other_domains() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-dns-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let server = EmbeddedDnsServer::new(dir.0.clone());
        let st = server.start("test", 0, true, None).await.unwrap();
        assert!(st.running);
        assert!(st.port > 0);
        assert!(st.nic_snapshot_armed);
        assert!(nic_dns_snapshot_path(&dir.0).is_file());

        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let target = SocketAddr::from(([127, 0, 0, 1], st.port));

        // 1. A query for shop.test -> 127.0.0.1 (RCODE=0, ANCOUNT=1)
        let q_a = build_dns_query(0x1234, "shop.test", 1);
        client.send_to(&q_a, target).await.unwrap();
        let mut buf = [0u8; 512];
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        assert_eq!(&buf[0..2], &[0x12, 0x34]);
        assert_eq!(buf[3] & 0x0F, 0); // NOERROR
        assert_eq!(u16::from_be_bytes([buf[6], buf[7]]), 1); // ANCOUNT=1
        assert_eq!(&buf[n - 4..n], &[127, 0, 0, 1]);

        // 2. AAAA query for shop.test -> ::1 (RCODE=0, ANCOUNT=1)
        let q_aaaa = build_dns_query(0x5678, "shop.test", 28);
        client.send_to(&q_aaaa, target).await.unwrap();
        let (n2, _) = client.recv_from(&mut buf).await.unwrap();
        assert_eq!(&buf[0..2], &[0x56, 0x78]);
        assert_eq!(buf[3] & 0x0F, 0); // NOERROR
        assert_eq!(u16::from_be_bytes([buf[6], buf[7]]), 1);
        assert_eq!(
            &buf[n2 - 16..n2],
            &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]
        );

        // 3. A query for example.com -> NXDOMAIN (RCODE=3, ANCOUNT=0)
        let q_nx = build_dns_query(0x9ABC, "example.com", 1);
        client.send_to(&q_nx, target).await.unwrap();
        let (_n3, _) = client.recv_from(&mut buf).await.unwrap();
        assert_eq!(&buf[0..2], &[0x9A, 0xBC]);
        assert_eq!(buf[3] & 0x0F, 3); // NXDOMAIN
        assert_eq!(u16::from_be_bytes([buf[6], buf[7]]), 0);

        // 4. TCP DNS framing for api.shop.test -> 127.0.0.1
        let q_tcp = build_dns_query(0xBEEF, "api.shop.test", 1);
        let mut tcp = TcpStream::connect(target).await.unwrap();
        tcp.write_all(&(q_tcp.len() as u16).to_be_bytes())
            .await
            .unwrap();
        tcp.write_all(&q_tcp).await.unwrap();
        let mut len_hdr = [0u8; 2];
        tcp.read_exact(&mut len_hdr).await.unwrap();
        let tcp_resp_len = u16::from_be_bytes(len_hdr) as usize;
        let mut tcp_resp = vec![0u8; tcp_resp_len];
        tcp.read_exact(&mut tcp_resp).await.unwrap();
        assert_eq!(tcp_resp[3] & 0x0F, 0);
        assert_eq!(&tcp_resp[tcp_resp_len - 4..tcp_resp_len], &[127, 0, 0, 1]);

        let status_after = server.status();
        assert_eq!(status_after.queries_handled, 4);
        assert_eq!(status_after.recent_queries.len(), 4);

        // Stop & clear snapshot cleanly
        let stopped = server.stop(true, None).await.unwrap();
        assert!(!stopped.running);
        assert!(!stopped.nic_snapshot_armed);
        assert!(!nic_dns_snapshot_path(&dir.0).exists());
    }
}
