use crate::adblock_engine::AdblockState;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use url::Url;

const MAX_DNS_CACHE: usize = 512;
const DNS_CACHE_TTL_SECS: u64 = 180;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelMode {
    DirectDoh,
    Tor,
    CustomProxy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DohProvider {
    Cloudflare,
    Mullvad,
    Quad9,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConfig {
    pub enabled: bool,
    pub mode: TunnelMode,
    pub doh_provider: DohProvider,
    pub custom_proxy_url: String,
    pub tor_port: u16,
    pub block_web_rtc_leak: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: TunnelMode::DirectDoh,
            doh_provider: DohProvider::Mullvad,
            custom_proxy_url: String::new(),
            tor_port: 9050,
            block_web_rtc_leak: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStatus {
    pub config: NetworkConfig,
    pub relay_port: u16,
    pub relay_active: bool,
    pub tor_detected: bool,
    pub doh_queries_handled: u64,
    pub proxied_connections: u64,
    pub last_exit_ip: Option<String>,
    pub last_exit_country: Option<String>,
    pub last_check_error: Option<String>,
}

struct NetworkInner {
    config: NetworkConfig,
    dns_cache: HashMap<String, (IpAddr, Instant)>,
    last_exit_ip: Option<String>,
    last_exit_country: Option<String>,
    last_check_error: Option<String>,
    app_handle: Option<AppHandle>,
}

#[derive(Clone)]
pub struct NetworkState {
    inner: Arc<RwLock<NetworkInner>>,
    relay_port: u16,
    tls_connector: TlsConnector,
    doh_counter: Arc<AtomicU64>,
    conn_counter: Arc<AtomicU64>,
    adblock: AdblockState,
}

impl NetworkState {
    pub fn set_app_handle(&self, app: AppHandle) {
        if let Ok(mut guard) = self.inner.write() {
            guard.app_handle = Some(app);
        }
    }

    pub fn emit_ad_blocked(&self, source: &str) {
        if let Ok(guard) = self.inner.read() {
            if let Some(app) = &guard.app_handle {
                let _ = app.emit("gateway://tab-blocked", source);
            }
        }
    }

    pub fn start_relay(adblock: AdblockState, initial_config: NetworkConfig) -> Self {
        let mut root_store = RootCertStore::empty();
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls_cfg = ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("rustls versions")
        .with_root_certificates(root_store)
        .with_no_client_auth();
        let tls_connector = TlsConnector::from(Arc::new(tls_cfg));

        // Bind synchronously on a free loopback port before WebViews are created
        let std_listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback privacy relay");
        std_listener
            .set_nonblocking(true)
            .expect("set_nonblocking relay");
        let relay_port = std_listener.local_addr().expect("relay local_addr").port();

        let state = Self {
            inner: Arc::new(RwLock::new(NetworkInner {
                config: initial_config,
                dns_cache: HashMap::with_capacity(128),
                last_exit_ip: None,
                last_exit_country: None,
                last_check_error: None,
                app_handle: None,
            })),
            relay_port,
            tls_connector,
            doh_counter: Arc::new(AtomicU64::new(0)),
            conn_counter: Arc::new(AtomicU64::new(0)),
            adblock,
        };

        let relay_state = state.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(listener) = TcpListener::from_std(std_listener) else {
                return;
            };
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let st = relay_state.clone();
                        tokio::spawn(async move {
                            let _ = handle_proxy_client(stream, st).await;
                        });
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                }
            }
        });

        state
    }

    pub fn relay_port(&self) -> u16 {
        self.relay_port
    }

    pub fn block_webrtc_enabled(&self) -> bool {
        self.inner
            .read()
            .map(|g| g.config.enabled && g.config.block_web_rtc_leak)
            .unwrap_or(true)
    }

    pub fn config(&self) -> NetworkConfig {
        self.inner.read().expect("network lock").config.clone()
    }

    pub fn update_config(&self, config: NetworkConfig) -> NetworkStatus {
        if let Ok(mut guard) = self.inner.write() {
            let provider_changed = guard.config.doh_provider != config.doh_provider;
            guard.config = config;
            if provider_changed {
                guard.dns_cache.clear();
            }
            guard.last_check_error = None;
        }
        self.status_sync()
    }

    pub fn status_sync(&self) -> NetworkStatus {
        let guard = self.inner.read().expect("network lock");
        let tor_port = guard.config.tor_port;
        let tor_detected = probe_local_port(tor_port) || probe_local_port(9150);

        NetworkStatus {
            config: guard.config.clone(),
            relay_port: self.relay_port,
            relay_active: true,
            tor_detected,
            doh_queries_handled: self.doh_counter.load(Ordering::Relaxed),
            proxied_connections: self.conn_counter.load(Ordering::Relaxed),
            last_exit_ip: guard.last_exit_ip.clone(),
            last_exit_country: guard.last_exit_country.clone(),
            last_check_error: guard.last_check_error.clone(),
        }
    }

    pub async fn check_exit_ip(&self) -> NetworkStatus {
        let res = self.fetch_ipinfo_over_pipeline().await;
        if let Ok(mut guard) = self.inner.write() {
            match res {
                Ok((ip, country)) => {
                    guard.last_exit_ip = Some(ip);
                    guard.last_exit_country = country;
                    guard.last_check_error = None;
                }
                Err(err) => {
                    guard.last_check_error = Some(err);
                }
            }
        }
        self.status_sync()
    }

    pub async fn fetch_https_text(
        &self,
        host: &str,
        path: &str,
        accept: &str,
        max_bytes: usize,
    ) -> Result<String, String> {
        let stream = self.dial_target(host, 443).await?;
        let sni = ServerName::try_from(host.to_string())
            .map_err(|_| "SNI invalide".to_string())?;
        let mut tls = tokio::time::timeout(
            Duration::from_secs(12),
            self.tls_connector.connect(sni, stream),
        )
        .await
        .map_err(|_| format!("Timeout TLS vers {host}"))?
        .map_err(|e| format!("Erreur TLS vers {host}: {e}"))?;

        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: GATEWAY/0.1\r\nAccept: {accept}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
        );
        tls.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("Écriture requête HTTPS: {e}"))?;

        let mut buf = Vec::with_capacity(16 * 1024);
        let mut chunk = [0u8; 8192];
        loop {
            let n = tokio::time::timeout(Duration::from_secs(15), tls.read(&mut chunk))
                .await
                .map_err(|_| format!("Timeout lecture réponse {host}"))?
                .map_err(|e| format!("Lecture HTTPS {host}: {e}"))?;
            if n == 0 {
                break;
            }
            if buf.len() + n > max_bytes {
                let remain = max_bytes.saturating_sub(buf.len());
                buf.extend_from_slice(&chunk[..remain]);
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }

        let raw = String::from_utf8_lossy(&buf);
        let (headers, body) = raw
            .split_once("\r\n\r\n")
            .ok_or_else(|| format!("Réponse HTTP invalide de {host}"))?;

        let is_chunked = headers
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked");
        if is_chunked {
            Ok(String::from_utf8_lossy(&decode_chunked(body.as_bytes())).into_owned())
        } else {
            Ok(body.to_string())
        }
    }

    async fn fetch_ipinfo_over_pipeline(&self) -> Result<(String, Option<String>), String> {
        let body = self
            .fetch_https_text("ipinfo.io", "/json", "application/json", 64 * 1024)
            .await?;

        let json_slice = if let Some(start) = body.find('{') {
            if let Some(end) = body.rfind('}') {
                &body[start..=end]
            } else {
                &body
            }
        } else {
            &body
        };

        let val: serde_json::Value = serde_json::from_str(json_slice)
            .map_err(|e| format!("Réponse IP JSON illisible: {e}"))?;
        let ip = val
            .get("ip")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Champ IP absent".to_string())?
            .to_string();
        let country = val
            .get("country")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        Ok((ip, country))
    }

    async fn dial_target(&self, host: &str, port: u16) -> Result<TcpStream, String> {
        let cfg = self.config();

        if cfg.enabled {
            match cfg.mode {
                TunnelMode::Tor => {
                    let tor_port = if probe_local_port(cfg.tor_port) {
                        cfg.tor_port
                    } else if probe_local_port(9150) {
                        9150
                    } else {
                        cfg.tor_port
                    };
                    let addr = format!("127.0.0.1:{tor_port}");
                    return dial_via_socks5(&addr, None, host, port).await.map_err(|e| {
                        format!("Tor introuvable sur {addr} ({e}). Lancez Tor ou passez en Direct + DoH.")
                    });
                }
                TunnelMode::CustomProxy => {
                    let proxy_str = cfg.custom_proxy_url.trim().to_string();
                    if proxy_str.is_empty() {
                        return Err("Aucun proxy personnalisé configuré.".to_string());
                    }
                    return dial_via_custom_proxy(&proxy_str, host, port).await;
                }
                TunnelMode::DirectDoh => {
                    if let Ok(ip) = host.parse::<IpAddr>() {
                        return tokio::time::timeout(
                            Duration::from_secs(10),
                            TcpStream::connect(SocketAddr::new(ip, port)),
                        )
                        .await
                        .map_err(|_| "Timeout connexion TCP".to_string())?
                        .map_err(|e| format!("Erreur connexion TCP: {e}"));
                    }
                    let ip = self.resolve_doh_or_fallback(host, cfg.doh_provider).await?;
                    return tokio::time::timeout(
                        Duration::from_secs(10),
                        TcpStream::connect(SocketAddr::new(ip, port)),
                    )
                    .await
                    .map_err(|_| "Timeout connexion TCP".to_string())?
                    .map_err(|e| format!("Erreur connexion TCP: {e}"));
                }
            }
        }

        // Network privacy module disabled -> direct OS resolution
        tokio::time::timeout(Duration::from_secs(10), TcpStream::connect((host, port)))
            .await
            .map_err(|_| "Timeout connexion directe".to_string())?
            .map_err(|e| format!("Erreur connexion directe: {e}"))
    }

    async fn resolve_doh_or_fallback(
        &self,
        host: &str,
        provider: DohProvider,
    ) -> Result<IpAddr, String> {
        let key = host.to_ascii_lowercase();
        if key == "localhost" {
            return Ok(IpAddr::V4(Ipv4Addr::LOCALHOST));
        }

        if let Ok(guard) = self.inner.read() {
            if let Some((ip, expires)) = guard.dns_cache.get(&key) {
                if Instant::now() < *expires {
                    return Ok(*ip);
                }
            }
        }

        match self.query_doh_a(&key, &provider).await {
            Ok(ip) => {
                self.doh_counter.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut guard) = self.inner.write() {
                    if guard.dns_cache.len() >= MAX_DNS_CACHE {
                        guard.dns_cache.clear();
                    }
                    guard.dns_cache.insert(
                        key,
                        (ip, Instant::now() + Duration::from_secs(DNS_CACHE_TTL_SECS)),
                    );
                }
                Ok(ip)
            }
            Err(_) => {
                // Graceful fallback to OS resolver if DoH endpoint is blocked on local network
                let mut addrs = tokio::net::lookup_host((host, 443))
                    .await
                    .map_err(|e| format!("Résolution DNS impossible pour {host}: {e}"))?;
                addrs
                    .next()
                    .map(|sa| sa.ip())
                    .ok_or_else(|| format!("Aucune adresse IP pour {host}"))
            }
        }
    }

    async fn query_doh_a(&self, host: &str, provider: &DohProvider) -> Result<IpAddr, String> {
        let (ip, sni) = match provider {
            DohProvider::Cloudflare => (IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), "cloudflare-dns.com"),
            DohProvider::Mullvad => (IpAddr::V4(Ipv4Addr::new(194, 242, 2, 2)), "dns.mullvad.net"),
            DohProvider::Quad9 => (IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)), "dns.quad9.net"),
        };

        let dns_query = build_dns_a_query(host)?;

        // Prefer RFC 7858 DNS-over-TLS (port 853) — 2-byte length framing works identically
        // across Mullvad, Quad9, and Cloudflare in <30ms without HTTP/2 ALPN mismatches.
        if let Ok(ip_addr) = self.query_dot_a(&dns_query, ip, sni).await {
            return Ok(ip_addr);
        }

        // Fallback to HTTP/1.1 DoH over port 443 (e.g. if firewall blocks port 853)
        let (doh_ip, doh_sni) = match provider {
            DohProvider::Cloudflare => (ip, sni),
            _ => (IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), "cloudflare-dns.com"),
        };
        let tcp = tokio::time::timeout(
            Duration::from_secs(3),
            TcpStream::connect(SocketAddr::new(doh_ip, 443)),
        )
        .await
        .map_err(|_| "Timeout DoH".to_string())?
        .map_err(|e| format!("TCP DoH: {e}"))?;

        let server_name =
            ServerName::try_from(doh_sni.to_string()).map_err(|_| "SNI DoH invalide".to_string())?;
        let mut tls = tokio::time::timeout(
            Duration::from_secs(3),
            self.tls_connector.connect(server_name, tcp),
        )
        .await
        .map_err(|_| "Timeout TLS DoH".to_string())?
        .map_err(|e| format!("TLS DoH: {e}"))?;

        let header = format!(
            "POST /dns-query HTTP/1.1\r\nHost: {doh_sni}\r\nAccept: application/dns-message\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            dns_query.len()
        );
        tls.write_all(header.as_bytes())
            .await
            .map_err(|e| format!("Write DoH: {e}"))?;
        tls.write_all(&dns_query)
            .await
            .map_err(|e| format!("Write body DoH: {e}"))?;

        let mut resp = Vec::with_capacity(1024);
        let _ = tokio::time::timeout(Duration::from_secs(3), tls.read_to_end(&mut resp)).await;

        let sep = resp
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "Réponse DoH tronquée".to_string())?;
        let headers_str = String::from_utf8_lossy(&resp[..sep]).to_ascii_lowercase();
        let body = &resp[sep + 4..];

        let wire = if headers_str.contains("transfer-encoding: chunked") {
            decode_chunked(body)
        } else {
            body.to_vec()
        };

        parse_dns_a_response(&wire)
    }

    async fn query_dot_a(
        &self,
        dns_query: &[u8],
        ip: IpAddr,
        sni: &str,
    ) -> Result<IpAddr, String> {
        let tcp = tokio::time::timeout(
            Duration::from_secs(2),
            TcpStream::connect(SocketAddr::new(ip, 853)),
        )
        .await
        .map_err(|_| "Timeout DoT".to_string())?
        .map_err(|e| format!("TCP DoT: {e}"))?;

        let server_name =
            ServerName::try_from(sni.to_string()).map_err(|_| "SNI DoT invalide".to_string())?;
        let mut tls = tokio::time::timeout(
            Duration::from_secs(2),
            self.tls_connector.connect(server_name, tcp),
        )
        .await
        .map_err(|_| "Timeout TLS DoT".to_string())?
        .map_err(|e| format!("TLS DoT: {e}"))?;

        let len_prefix = (dns_query.len() as u16).to_be_bytes();
        let mut framed = Vec::with_capacity(2 + dns_query.len());
        framed.extend_from_slice(&len_prefix);
        framed.extend_from_slice(dns_query);
        tls.write_all(&framed).await.map_err(|e| e.to_string())?;

        let mut resp_len_buf = [0u8; 2];
        tokio::time::timeout(Duration::from_secs(2), tls.read_exact(&mut resp_len_buf))
            .await
            .map_err(|_| "Timeout lecture longueur DoT".to_string())?
            .map_err(|e| e.to_string())?;
        let resp_len = u16::from_be_bytes(resp_len_buf) as usize;
        if resp_len < 12 || resp_len > 4096 {
            return Err("Longueur réponse DoT invalide".to_string());
        }
        let mut wire = vec![0u8; resp_len];
        tokio::time::timeout(Duration::from_secs(2), tls.read_exact(&mut wire))
            .await
            .map_err(|_| "Timeout lecture corps DoT".to_string())?
            .map_err(|e| e.to_string())?;

        parse_dns_a_response(&wire)
    }
}

fn probe_local_port(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
        Duration::from_millis(85),
    )
    .is_ok()
}

async fn handle_proxy_client(mut client: TcpStream, state: NetworkState) -> Result<(), String> {
    let mut buf = Vec::with_capacity(4096);
    let mut temp = [0u8; 2048];
    let header_end = loop {
        let n = client
            .read(&mut temp)
            .await
            .map_err(|e| format!("Read proxy client: {e}"))?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&temp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > 32_768 {
            return Err("En-tête proxy trop long".to_string());
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("HTTP/1.1");
    let leftover = &buf[header_end + 4..];

    state.conn_counter.fetch_add(1, Ordering::Relaxed);

    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target, 443)?;

        // Fast domain-level adblock check before opening any socket/DNS!
        if state.adblock.should_block_host(&host) {
            state.emit_ad_blocked("network");
            let _ = client
                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        }

        match state.dial_target(&host, port).await {
            Ok(mut upstream) => {
                client
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await
                    .map_err(|e| format!("Write 200: {e}"))?;
                if !leftover.is_empty() {
                    upstream
                        .write_all(leftover)
                        .await
                        .map_err(|e| format!("Write leftover: {e}"))?;
                }
                let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
            }
            Err(_) => {
                let _ = client
                    .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            }
        }
        return Ok(());
    }

    // Plain HTTP proxy request
    let Ok(parsed) = Url::parse(target) else {
        let _ = client
            .write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n")
            .await;
        return Ok(());
    };
    let host = parsed.host_str().unwrap_or("").to_string();
    let port = parsed.port_or_known_default().unwrap_or(80);
    if host.is_empty() {
        return Ok(());
    }

    if state
        .adblock
        .should_block_request(target, target, "other")
    {
        state.emit_ad_blocked("network");
        let _ = client
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await;
        return Ok(());
    }

    let mut path_and_query = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    let mut upstream = match state.dial_target(&host, port).await {
        Ok(u) => u,
        Err(_) => {
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        }
    };

    let mut rebuilt = format!("{method} {path_and_query} {version}\r\n");
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("proxy-connection:") || lower.starts_with("proxy-authorization:") {
            continue;
        }
        rebuilt.push_str(line);
        rebuilt.push_str("\r\n");
    }
    rebuilt.push_str("\r\n");

    upstream
        .write_all(rebuilt.as_bytes())
        .await
        .map_err(|e| format!("Write upstream HTTP: {e}"))?;
    if !leftover.is_empty() {
        upstream
            .write_all(leftover)
            .await
            .map_err(|e| format!("Write upstream HTTP body: {e}"))?;
    }
    let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
    Ok(())
}

fn split_host_port(authority: &str, default_port: u16) -> Result<(String, u16), String> {
    if let Some(rest) = authority.strip_prefix('[') {
        if let Some((ip6, port_str)) = rest.split_once("]:") {
            let port = port_str.parse::<u16>().unwrap_or(default_port);
            return Ok((ip6.to_string(), port));
        }
    }
    if let Some((h, p)) = authority.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Ok((h.to_string(), port));
        }
    }
    Ok((authority.to_string(), default_port))
}

async fn dial_via_custom_proxy(
    proxy_url: &str,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, String> {
    let normalized = if proxy_url.contains("://") {
        proxy_url.to_string()
    } else {
        format!("socks5://{proxy_url}")
    };
    let parsed = Url::parse(&normalized).map_err(|e| format!("URL proxy invalide: {e}"))?;
    let p_host = parsed
        .host_str()
        .ok_or_else(|| "Hôte proxy manquant".to_string())?;
    let default_port = if parsed.scheme() == "http" || parsed.scheme() == "https" {
        8080
    } else {
        1080
    };
    let p_port = parsed.port().unwrap_or(default_port);
    let proxy_addr = format!("{p_host}:{p_port}");

    let auth = if !parsed.username().is_empty() {
        Some((
            parsed.username().to_string(),
            parsed.password().unwrap_or("").to_string(),
        ))
    } else {
        None
    };

    match parsed.scheme() {
        "socks5" | "socks5h" => dial_via_socks5(&proxy_addr, auth, target_host, target_port).await,
        "http" => dial_via_http_proxy(&proxy_addr, auth, target_host, target_port).await,
        other => Err(format!("Protocole proxy non supporté: {other}")),
    }
}

async fn dial_via_socks5(
    proxy_addr: &str,
    auth: Option<(String, String)>,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, String> {
    let mut stream = tokio::time::timeout(Duration::from_secs(6), TcpStream::connect(proxy_addr))
        .await
        .map_err(|_| "Timeout connexion SOCKS5".to_string())?
        .map_err(|e| format!("Connexion SOCKS5: {e}"))?;

    if auth.is_some() {
        stream
            .write_all(&[0x05, 0x02, 0x00, 0x02])
            .await
            .map_err(|e| e.to_string())?;
    } else {
        stream
            .write_all(&[0x05, 0x01, 0x00])
            .await
            .map_err(|e| e.to_string())?;
    }

    let mut greeting = [0u8; 2];
    stream
        .read_exact(&mut greeting)
        .await
        .map_err(|e| format!("Handshake SOCKS5: {e}"))?;
    if greeting[0] != 0x05 {
        return Err("Protocole SOCKS5 invalide".to_string());
    }

    if greeting[1] == 0x02 {
        let (user, pass) = auth.ok_or_else(|| "Proxy SOCKS5 exige un mot de passe".to_string())?;
        let ub = user.as_bytes();
        let pb = pass.as_bytes();
        if ub.len() > 255 || pb.len() > 255 {
            return Err("Identifiants SOCKS5 trop longs".to_string());
        }
        let mut auth_pkt = Vec::with_capacity(3 + ub.len() + pb.len());
        auth_pkt.push(0x01);
        auth_pkt.push(ub.len() as u8);
        auth_pkt.extend_from_slice(ub);
        auth_pkt.push(pb.len() as u8);
        auth_pkt.extend_from_slice(pb);
        stream.write_all(&auth_pkt).await.map_err(|e| e.to_string())?;

        let mut auth_resp = [0u8; 2];
        stream
            .read_exact(&mut auth_resp)
            .await
            .map_err(|e| e.to_string())?;
        if auth_resp[1] != 0x00 {
            return Err("Authentification SOCKS5 refusée".to_string());
        }
    } else if greeting[1] != 0x00 {
        return Err("Méthode d'authentification SOCKS5 refusée".to_string());
    }

    // Remote DNS resolution inside SOCKS5 tunnel (ATYP 0x03)
    let hb = target_host.as_bytes();
    if hb.len() > 255 {
        return Err("Nom d'hôte trop long pour SOCKS5".to_string());
    }
    let mut req = Vec::with_capacity(7 + hb.len());
    req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, hb.len() as u8]);
    req.extend_from_slice(hb);
    req.extend_from_slice(&target_port.to_be_bytes());
    stream.write_all(&req).await.map_err(|e| e.to_string())?;

    let mut hdr = [0u8; 4];
    stream
        .read_exact(&mut hdr)
        .await
        .map_err(|e| format!("Réponse CONNECT SOCKS5: {e}"))?;
    if hdr[1] != 0x00 {
        return Err(format!("Échec tunnel SOCKS5 (code {})", hdr[1]));
    }

    // Drain bound address bytes cleanly
    match hdr[3] {
        0x01 => {
            let mut skip = [0u8; 6];
            stream.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await.map_err(|e| e.to_string())?;
            let mut skip = vec![0u8; len[0] as usize + 2];
            stream.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        0x04 => {
            let mut skip = [0u8; 18];
            stream.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        _ => return Err("ATYP SOCKS5 inconnu".to_string()),
    }

    Ok(stream)
}

async fn dial_via_http_proxy(
    proxy_addr: &str,
    auth: Option<(String, String)>,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, String> {
    let mut stream = tokio::time::timeout(Duration::from_secs(6), TcpStream::connect(proxy_addr))
        .await
        .map_err(|_| "Timeout connexion proxy HTTP".to_string())?
        .map_err(|e| format!("Connexion proxy HTTP: {e}"))?;

    let mut req = format!(
        "CONNECT {target_host}:{target_port} HTTP/1.1\r\nHost: {target_host}:{target_port}\r\n"
    );
    if let Some((u, p)) = auth {
        let token = B64.encode(format!("{u}:{p}"));
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;

    let mut resp = Vec::with_capacity(512);
    let mut b = [0u8; 1];
    while resp.len() < 4096 {
        stream.read_exact(&mut b).await.map_err(|e| e.to_string())?;
        resp.push(b[0]);
        if resp.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let first_line = String::from_utf8_lossy(&resp)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    if !first_line.contains(" 200 ") {
        return Err(format!("Proxy HTTP a refusé la connexion: {first_line}"));
    }
    Ok(stream)
}

fn build_dns_a_query(host: &str) -> Result<Vec<u8>, String> {
    let mut pkt = Vec::with_capacity(64);
    // Transaction ID, Standard Query + RD=1, QDCOUNT=1
    pkt.extend_from_slice(&[0x13, 0x37, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    for label in host.trim_end_matches('.').split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return Err("Label DNS invalide".to_string());
        }
        pkt.push(bytes.len() as u8);
        pkt.extend_from_slice(bytes);
    }
    pkt.push(0x00); // root
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]); // QTYPE=A, QCLASS=IN
    Ok(pkt)
}

fn parse_dns_a_response(wire: &[u8]) -> Result<IpAddr, String> {
    if wire.len() < 12 {
        return Err("Réponse DNS trop courte".to_string());
    }
    let qdcount = u16::from_be_bytes([wire[4], wire[5]]);
    let ancount = u16::from_be_bytes([wire[6], wire[7]]);
    if ancount == 0 {
        return Err("Aucune réponse DNS A".to_string());
    }

    let mut pos = 12usize;
    for _ in 0..qdcount {
        pos = skip_dns_name(wire, pos)?;
        pos = pos.checked_add(4).ok_or("DNS overflow")?;
    }

    for _ in 0..ancount {
        if pos >= wire.len() {
            break;
        }
        pos = skip_dns_name(wire, pos)?;
        if pos + 10 > wire.len() {
            break;
        }
        let rtype = u16::from_be_bytes([wire[pos], wire[pos + 1]]);
        let rdlength = u16::from_be_bytes([wire[pos + 8], wire[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlength > wire.len() {
            break;
        }
        if rtype == 1 && rdlength == 4 {
            return Ok(IpAddr::V4(Ipv4Addr::new(
                wire[pos],
                wire[pos + 1],
                wire[pos + 2],
                wire[pos + 3],
            )));
        }
        pos += rdlength;
    }

    Err("Enregistrement A introuvable".to_string())
}

fn skip_dns_name(wire: &[u8], mut pos: usize) -> Result<usize, String> {
    loop {
        if pos >= wire.len() {
            return Err("Nom DNS hors limites".to_string());
        }
        let len = wire[pos];
        if len == 0 {
            return Ok(pos + 1);
        }
        if (len & 0xC0) == 0xC0 {
            return Ok(pos + 2);
        }
        pos += 1 + (len as usize);
    }
}

fn decode_chunked(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let Some(rel_end) = data[i..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let hex_str = String::from_utf8_lossy(&data[i..i + rel_end]);
        let size_hex = hex_str.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        if chunk_len == 0 {
            break;
        }
        i += rel_end + 2;
        if i + chunk_len > data.len() {
            break;
        }
        out.extend_from_slice(&data[i..i + chunk_len]);
        i += chunk_len + 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_dns_a_wire_packets() {
        let q = build_dns_a_query("duckduckgo.com").expect("query");
        assert!(q.len() > 16);

        // Synthetic DNS A response for 52.142.124.215
        let mut resp = q.clone();
        resp[2] = 0x81;
        resp[3] = 0x80;
        resp[7] = 0x01; // ANCOUNT = 1
        resp.extend_from_slice(&[
            0xC0, 0x0C, // pointer to QNAME
            0x00, 0x01, // TYPE A
            0x00, 0x01, // CLASS IN
            0x00, 0x00, 0x00, 0x3C, // TTL 60s
            0x00, 0x04, // RDLENGTH 4
            52, 142, 124, 215,
        ]);

        let ip = parse_dns_a_response(&resp).expect("parse A");
        assert_eq!(ip, IpAddr::V4(Ipv4Addr::new(52, 142, 124, 215)));
    }

    #[test]
    fn splits_ipv4_and_ipv6_authorities() {
        assert_eq!(
            split_host_port("example.com:8443", 443).unwrap(),
            ("example.com".to_string(), 8443)
        );
        assert_eq!(
            split_host_port("[2606:4700:4700::1111]:443", 443).unwrap(),
            ("2606:4700:4700::1111".to_string(), 443)
        );
    }
}
