//! Host-side filtering proxy for host allow-lists (`[network] allow_domains`).
//!
//! The session runs in its own network namespace with only loopback. Inside
//! it, `incog-exec` listens on `127.0.0.1:PROXY_PORT` and passes each
//! connection to this proxy over a unix socket bound into the sandbox. Here,
//! outside the sandbox, the proxy reads one HTTP proxy request (`CONNECT
//! host:port` for HTTPS, SSH and other TLS, or an absolute-form `GET
//! http://host/...`), checks the host and port against the policy, resolves
//! the name and connects. Nothing else leaves the session: no UDP, no DNS, no
//! direct TCP.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Port the in-sandbox forwarder listens on (in the session's own loopback).
pub const PROXY_PORT: u16 = 3128;
/// Where the proxy socket appears inside the sandbox.
pub const SANDBOX_SOCKET: &str = "/run/incog-proxy.sock";
/// Ports allowed through the proxy when the policy lists none.
pub const DEFAULT_PORTS: [u16; 2] = [80, 443];

const MAX_HEAD: usize = 16 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Connections served at once. Each holds a host thread, so code in the
/// session must not be able to open them without bound.
const MAX_CONNECTIONS: usize = 256;

#[derive(Debug, Clone)]
pub struct ProxyRules {
    /// Normalized patterns (see `incog_domain::netrule`).
    pub domains: Vec<String>,
    pub ports: Vec<u16>,
    /// Tests only: permit loopback destinations.
    pub allow_loopback: bool,
}

impl ProxyRules {
    pub fn new(domains: Vec<String>, ports: Option<&[u16]>) -> Self {
        let ports = match ports {
            Some(p) if !p.is_empty() => p.to_vec(),
            _ => DEFAULT_PORTS.to_vec(),
        };
        Self {
            domains,
            ports,
            allow_loopback: false,
        }
    }

    /// Which addresses `host` may connect to, once it passed [`Self::check`].
    fn reach(&self, host: &str) -> Reach {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if self.allow_loopback || bare.parse::<IpAddr>().is_ok() {
            // A listed IP literal is the user's explicit choice (a local
            // registry, say).
            return Reach::Any;
        }
        let exact: Vec<String> = self
            .domains
            .iter()
            .filter(|p| !p.starts_with("*."))
            .cloned()
            .collect();
        if incog_domain::netrule::domain_allowed(&exact, host) {
            // Named on its own (`git.corp.example`): may be an internal host.
            Reach::NotLocal
        } else {
            // Only matched by a wildcard: anyone who controls a name under it
            // could point it at the LAN, so only public addresses.
            Reach::PublicOnly
        }
    }

    fn check(&self, host: &str, port: u16) -> Result<(), String> {
        if !incog_domain::netrule::domain_allowed(&self.domains, host) {
            return Err("host is not in allow_domains".into());
        }
        if !self.ports.contains(&port) {
            return Err(format!("port {port} is not in allow_tcp_ports"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reach {
    Any,
    /// Not this machine, link-local (cloud metadata) or multicast.
    NotLocal,
    /// Also not private, shared (CGNAT) or unique-local ranges.
    PublicOnly,
}

/// A running proxy. Dropping it stops accepting and removes the socket.
pub struct NetProxy {
    dir: Option<tempfile::TempDir>,
    socket: PathBuf,
    stop: Arc<AtomicBool>,
    blocked: Arc<Mutex<Vec<String>>>,
}

impl NetProxy {
    /// Listens on a socket in a fresh owner-only directory under `parent`
    /// (`$XDG_RUNTIME_DIR` when unset).
    pub fn start(rules: ProxyRules, parent: Option<&Path>) -> std::io::Result<Self> {
        let parent = parent
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let dir = tempfile::Builder::new()
            .prefix("incog-net-")
            .tempdir_in(parent)?;
        let socket = dir.path().join("proxy.sock");
        let listener = UnixListener::bind(&socket)?;
        let stop = Arc::new(AtomicBool::new(false));
        let blocked = Arc::new(Mutex::new(Vec::new()));
        let rules = Arc::new(rules);
        let active = Arc::new(AtomicUsize::new(0));
        {
            let (stop, blocked) = (stop.clone(), blocked.clone());
            std::thread::Builder::new()
                .name("incog-netproxy".into())
                .spawn(move || {
                    for conn in listener.incoming() {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let Ok(mut conn) = conn else { continue };
                        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                            active.fetch_sub(1, Ordering::SeqCst);
                            let _ = respond(
                                &mut conn,
                                503,
                                "incog proxy: too many connections from this session",
                            );
                            continue;
                        }
                        let (rules, blocked, slot) =
                            (rules.clone(), blocked.clone(), active.clone());
                        let spawned = std::thread::Builder::new()
                            .name("incog-netproxy-conn".into())
                            .spawn(move || {
                                serve(conn, &rules, &blocked);
                                slot.fetch_sub(1, Ordering::SeqCst);
                            });
                        if spawned.is_err() {
                            active.fetch_sub(1, Ordering::SeqCst);
                        }
                    }
                })?;
        }
        Ok(Self {
            dir: Some(dir),
            socket,
            stop,
            blocked,
        })
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket
    }

    /// `host:port` destinations refused so far, oldest first, without repeats.
    pub fn blocked(&self) -> Vec<String> {
        self.blocked.lock().map(|b| b.clone()).unwrap_or_default()
    }
}

impl Drop for NetProxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wake the accept loop so it sees `stop`.
        let _ = UnixStream::connect(&self.socket);
        if let Some(dir) = self.dir.take() {
            let _ = dir.close();
        }
    }
}

fn note_blocked(blocked: &Mutex<Vec<String>>, what: String) {
    if let Ok(mut list) = blocked.lock() {
        if !list.contains(&what) && list.len() < 64 {
            list.push(what);
        }
    }
}

/// One proxied connection.
fn serve(client: UnixStream, rules: &ProxyRules, blocked: &Mutex<Vec<String>>) {
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(match client.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    let mut out = client;
    let head = match read_head(&mut reader) {
        Ok(h) => h,
        Err(e) => {
            let _ = respond(&mut out, 400, &format!("incog proxy: {e}"));
            return;
        }
    };
    let request = match parse_request(&head) {
        Ok(r) => r,
        Err(e) => {
            let _ = respond(&mut out, 400, &format!("incog proxy: {e}"));
            return;
        }
    };
    let dest = format!("{}:{}", request.host, request.port);
    if let Err(why) = rules.check(&request.host, request.port) {
        note_blocked(blocked, dest.clone());
        let _ = respond(
            &mut out,
            403,
            &format!("incog: {dest} blocked by the session policy ({why})"),
        );
        return;
    }
    let upstream = match connect(&request.host, request.port, rules.reach(&request.host)) {
        Ok(s) => s,
        Err(e) => {
            if e.starts_with("refused") {
                note_blocked(blocked, dest.clone());
            }
            let _ = respond(&mut out, 502, &format!("incog: cannot reach {dest}: {e}"));
            return;
        }
    };
    let _ = out.set_read_timeout(None);
    let mut upstream_w = match upstream.try_clone() {
        Ok(u) => u,
        Err(_) => return,
    };
    if request.connect {
        if out
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .is_err()
        {
            return;
        }
    } else if upstream_w.write_all(&request.forward_head).is_err() {
        return;
    }
    // Bytes the client sent after the head (TLS hello, request body).
    let pending = reader.buffer().to_vec();
    if !pending.is_empty() && upstream_w.write_all(&pending).is_err() {
        return;
    }
    let client_r = reader.into_inner();
    pump(client_r, out, upstream, upstream_w);
}

/// Copies both ways until each side closes.
fn pump(client_r: UnixStream, client_w: UnixStream, up_r: TcpStream, up_w: TcpStream) {
    let to_up = std::thread::spawn(move || {
        let (mut r, mut w) = (client_r, up_w);
        let _ = std::io::copy(&mut r, &mut w);
        let _ = w.shutdown(Shutdown::Write);
    });
    let (mut r, mut w) = (up_r, client_w);
    let _ = std::io::copy(&mut r, &mut w);
    let _ = w.shutdown(Shutdown::Write);
    let _ = to_up.join();
}

fn read_head(reader: &mut impl BufRead) -> Result<Vec<u8>, String> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader
            .take((MAX_HEAD - head.len()) as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed before the request".into());
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEAD {
            return Err("request head too large".into());
        }
        if line == b"\r\n" || line == b"\n" {
            return Ok(head);
        }
    }
}

#[derive(Debug, PartialEq)]
struct Request {
    connect: bool,
    host: String,
    port: u16,
    /// Absolute-form requests: the head to send upstream (origin-form, one
    /// request per connection).
    forward_head: Vec<u8>,
}

fn parse_request(head: &[u8]) -> Result<Request, String> {
    let text = std::str::from_utf8(head).map_err(|_| "request head is not UTF-8")?;
    let mut lines = text.split("\r\n").flat_map(|l| l.split('\n'));
    let first = lines.next().unwrap_or_default();
    let mut parts = first.split_whitespace();
    let (method, target, version) = match (parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v)) => (m, t, v),
        _ => return Err(format!("bad request line {first:?}")),
    };
    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(target, None)?;
        return Ok(Request {
            connect: true,
            host,
            port,
            forward_head: Vec::new(),
        });
    }
    let rest = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("HTTP://"))
        .ok_or("only CONNECT and http:// requests go through the incog proxy")?;
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = split_host_port(authority, Some(80))?;
    let path = if path.starts_with('?') {
        format!("/{path}")
    } else {
        path.to_string()
    };
    let mut forward = format!("{method} {path} {version}\r\n");
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let name = line.split(':').next().unwrap_or("").trim();
        if [
            "proxy-connection",
            "proxy-authorization",
            "connection",
            "keep-alive",
        ]
        .iter()
        .any(|h| name.eq_ignore_ascii_case(h))
        {
            continue;
        }
        forward.push_str(line);
        forward.push_str("\r\n");
    }
    forward.push_str("Connection: close\r\n\r\n");
    Ok(Request {
        connect: false,
        host,
        port,
        forward_head: forward.into_bytes(),
    })
}

fn split_host_port(authority: &str, default_port: Option<u16>) -> Result<(String, u16), String> {
    let bad = || format!("bad host {authority:?}");
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (h, after) = rest.split_once(']').ok_or_else(bad)?;
        (h, after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h, Some(p)),
            _ => (authority, None),
        }
    };
    let port = match port {
        Some(p) => p.parse::<u16>().map_err(|_| bad())?,
        None => default_port.ok_or_else(|| format!("{authority:?} needs a port"))?,
    };
    if host.is_empty() || port == 0 {
        return Err(bad());
    }
    Ok((host.to_string(), port))
}

/// IPv4 inside an IPv6 address: mapped (`::ffff:a.b.c.d`) or the NAT64
/// well-known prefix (`64:ff9b::a.b.c.d`).
fn unwrap_v4(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return IpAddr::V4(v4);
            }
            let s = v6.segments();
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                let o = v6.octets();
                return IpAddr::V4(std::net::Ipv4Addr::new(o[12], o[13], o[14], o[15]));
            }
            ip
        }
        v4 => v4,
    }
}

/// This machine, link-local (cloud metadata, `169.254.169.254`), multicast,
/// broadcast: never reached through a name.
fn local_address(ip: IpAddr) -> bool {
    match unwrap_v4(ip) {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.octets()[0] == 0
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_multicast()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Private networks: RFC 1918, shared address space (CGNAT, Tailscale) and
/// IPv6 unique-local addresses.
fn private_address(ip: IpAddr) -> bool {
    match unwrap_v4(ip) {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private() || (o[0] == 100 && (o[1] & 0xc0) == 64)
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

fn refused(ip: IpAddr, reach: Reach) -> Option<&'static str> {
    match reach {
        Reach::Any => None,
        _ if local_address(ip) => Some("a loopback or link-local address"),
        Reach::PublicOnly if private_address(ip) => {
            Some("a private-network address (list the exact host name to allow it)")
        }
        _ => None,
    }
}

fn connect(host: &str, port: u16, reach: Reach) -> Result<TcpStream, String> {
    let addrs: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("cannot resolve: {e}"))?
        .collect();
    let mut why = None;
    let usable: Vec<SocketAddr> = addrs
        .iter()
        .copied()
        .filter(|a| match refused(a.ip(), reach) {
            Some(w) => {
                why = Some(w);
                false
            }
            None => true,
        })
        .collect();
    if usable.is_empty() {
        return Err(match why {
            Some(w) => format!("refused: resolves to {w}"),
            None => "no addresses".into(),
        });
    }
    let mut last = String::new();
    for addr in usable {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn respond(out: &mut UnixStream, code: u16, message: &str) -> std::io::Result<()> {
    let reason = match code {
        400 => "Bad Request",
        403 => "Forbidden",
        503 => "Service Unavailable",
        _ => "Bad Gateway",
    };
    let body = format!("{message}\n");
    write!(
        out,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

// ---------- inside the sandbox (run by incog-exec) ----------

/// Starts the in-sandbox forwarder: a child process that accepts on
/// `127.0.0.1:PROXY_PORT` (the session's own loopback) and passes each
/// connection to `socket`. Called before hardening; the child dies with the
/// session.
pub fn spawn_forwarder(socket: &Path) -> Result<(), String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", PROXY_PORT))
        .map_err(|e| format!("cannot listen on 127.0.0.1:{PROXY_PORT}: {e}"))?;
    // SAFETY: incog-exec is single-threaded here; the child only uses std I/O.
    match unsafe { libc::fork() } {
        -1 => Err(format!("fork: {}", std::io::Error::last_os_error())),
        0 => {
            unsafe {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
                if null >= 0 {
                    for fd in 0..3 {
                        libc::dup2(null, fd);
                    }
                }
                libc::setsid();
            }
            for conn in listener.incoming() {
                let Ok(conn) = conn else { continue };
                let socket = socket.to_path_buf();
                std::thread::spawn(move || {
                    if let Ok(up) = UnixStream::connect(&socket) {
                        bridge(conn, up);
                    }
                });
            }
            unsafe { libc::_exit(0) }
        }
        _ => {
            drop(listener);
            Ok(())
        }
    }
}

fn bridge(tcp: TcpStream, unix: UnixStream) {
    let (Ok(tcp_w), Ok(unix_w)) = (tcp.try_clone(), unix.try_clone()) else {
        return;
    };
    let t = std::thread::spawn(move || {
        let (mut r, mut w) = (tcp, unix_w);
        let _ = std::io::copy(&mut r, &mut w);
        let _ = w.shutdown(Shutdown::Write);
    });
    let (mut r, mut w) = (unix, tcp_w);
    let _ = std::io::copy(&mut r, &mut w);
    let _ = w.shutdown(Shutdown::Write);
    let _ = t.join();
}

/// `incog-exec --connect HOST PORT`: an SSH `ProxyCommand`. Opens a tunnel
/// through the proxy and copies stdin/stdout through it.
pub fn connect_stdio(socket: &Path, host: &str, port: &str) -> Result<(), String> {
    let mut up = UnixStream::connect(socket).map_err(|e| format!("incog proxy: {e}"))?;
    let authority = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    write!(
        up,
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
    )
    .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(up.try_clone().map_err(|e| e.to_string())?);
    let head = read_head(&mut reader)?;
    let status = String::from_utf8_lossy(&head);
    if !status.starts_with("HTTP/1.1 200") {
        let mut body = String::new();
        let _ = reader.read_to_string(&mut body);
        return Err(body.trim().to_string());
    }
    let pending = reader.buffer().to_vec();
    let mut stdout = std::io::stdout();
    if !pending.is_empty() {
        stdout.write_all(&pending).map_err(|e| e.to_string())?;
        let _ = stdout.flush();
    }
    let mut up_w = up.try_clone().map_err(|e| e.to_string())?;
    let t = std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin(), &mut up_w);
        let _ = up_w.shutdown(Shutdown::Write);
    });
    let mut r = reader.into_inner();
    let mut buf = [0u8; 16 * 1024];
    loop {
        match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if stdout.write_all(&buf[..n]).is_err() {
                    break;
                }
                let _ = stdout.flush();
            }
        }
    }
    drop(t);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn connect_and_absolute_requests_parse() {
        let r = parse_request(b"CONNECT github.com:443 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert!(r.connect && r.host == "github.com" && r.port == 443);
        let r = parse_request(b"CONNECT [::1]:22 HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!((r.host.as_str(), r.port), ("::1", 22));
        let r = parse_request(
            b"GET http://u:p@example.com/a?b=1 HTTP/1.1\r\nHost: example.com\r\nProxy-Connection: keep-alive\r\nAccept: */*\r\n\r\n",
        )
        .unwrap();
        assert!(!r.connect && r.host == "example.com" && r.port == 80);
        let head = String::from_utf8(r.forward_head).unwrap();
        assert_eq!(
            head,
            "GET /a?b=1 HTTP/1.1\r\nHost: example.com\r\nAccept: */*\r\nConnection: close\r\n\r\n"
        );
        let r = parse_request(b"GET http://example.com:8080?q HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(r.port, 8080);
        assert!(String::from_utf8(r.forward_head)
            .unwrap()
            .starts_with("GET /?q HTTP/1.1"));
        assert!(parse_request(b"GET /relative HTTP/1.1\r\n\r\n").is_err());
        assert!(parse_request(b"CONNECT github.com HTTP/1.1\r\n\r\n").is_err());
    }

    #[test]
    fn loopback_and_metadata_addresses_are_refused() {
        for ip in [
            "127.0.0.1",
            "127.1.2.3",
            "0.0.0.0",
            "0.1.2.3",
            "169.254.169.254",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::7f00:1",
        ] {
            let ip = ip.parse().unwrap();
            assert!(refused(ip, Reach::NotLocal).is_some(), "{ip}");
            assert!(refused(ip, Reach::PublicOnly).is_some(), "{ip}");
            assert!(refused(ip, Reach::Any).is_none(), "{ip}");
        }
        for ip in [
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "100.127.255.255",
            "fd12::1",
            "fc00::1",
            "::ffff:192.168.1.1",
        ] {
            let ip = ip.parse().unwrap();
            assert!(refused(ip, Reach::PublicOnly).is_some(), "{ip}");
            assert!(refused(ip, Reach::NotLocal).is_none(), "{ip}");
        }
        for ip in [
            "140.82.112.3",
            "172.32.0.1",
            "100.128.0.1",
            "2606:4700::1111",
        ] {
            let ip = ip.parse().unwrap();
            assert!(refused(ip, Reach::PublicOnly).is_none(), "{ip}");
        }
    }

    #[test]
    fn hostile_request_heads_never_panic_or_misroute() {
        // Each parses to exactly this host (the one checked is the one dialled)
        // or is rejected.
        let cases: &[(&str, Option<&str>)] = &[
            (
                "CONNECT github.com:443 HTTP/1.1\r\n\r\n",
                Some("github.com"),
            ),
            (
                "connect github.com:443 HTTP/1.1\r\n\r\n",
                Some("github.com"),
            ),
            (
                "GET http://github.com@127.0.0.1/ HTTP/1.1\r\n\r\n",
                Some("127.0.0.1"),
            ),
            (
                "GET http://127.0.0.1#@github.com/ HTTP/1.1\r\n\r\n",
                Some("github.com"),
            ),
            (
                "GET http://github.com:80@evil.example:80/ HTTP/1.1\r\n\r\n",
                Some("evil.example"),
            ),
            ("GET http://[::1]:80/ HTTP/1.1\r\n\r\n", Some("::1")),
            ("CONNECT [::1 HTTP/1.1\r\n\r\n", None),
            ("CONNECT github.com HTTP/1.1\r\n\r\n", None),
            ("CONNECT github.com:0 HTTP/1.1\r\n\r\n", None),
            ("CONNECT github.com:99999 HTTP/1.1\r\n\r\n", None),
            ("CONNECT :443 HTTP/1.1\r\n\r\n", None),
            ("CONNECT a:b:443 HTTP/1.1\r\n\r\n", None),
            ("GET https://github.com/ HTTP/1.1\r\n\r\n", None),
            ("GET /relative HTTP/1.1\r\nHost: github.com\r\n\r\n", None),
            ("GET http:///x HTTP/1.1\r\n\r\n", None),
            ("\r\n\r\n", None),
            ("CONNECT\r\n\r\n", None),
        ];
        for (head, want) in cases {
            match (parse_request(head.as_bytes()), want) {
                (Ok(r), Some(h)) => assert_eq!(r.host, *h, "{head:?}"),
                (Err(_), None) => {}
                (got, _) => panic!("{head:?}: {got:?}"),
            }
        }
        // Random bytes, and random mutations of a valid head.
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let seed = b"GET http://a.example:80/p?q HTTP/1.1\r\nHost: a\r\n\r\n".to_vec();
        for i in 0..50_000 {
            let mut buf = if i % 2 == 0 {
                (0..(next() % 96))
                    .map(|_| next() as u8)
                    .collect::<Vec<u8>>()
            } else {
                seed.clone()
            };
            for _ in 0..(next() % 6) {
                if buf.is_empty() {
                    break;
                }
                let at = (next() as usize) % buf.len();
                buf[at] = b"[]:@#/?% \r\n\0.x9"[(next() as usize) % 15];
            }
            if let Ok(r) = parse_request(&buf) {
                assert!(!r.host.is_empty() && r.port != 0);
                assert!(
                    !r.host.contains(['/', '@', ' ', '\r', '\n']),
                    "{:?}",
                    r.host
                );
            }
        }
    }

    #[test]
    fn wildcard_matches_only_reach_public_addresses() {
        let r = ProxyRules::new(
            vec![
                "git.corp.example".into(),
                "*.example.org".into(),
                "10.0.0.5".into(),
            ],
            None,
        );
        assert_eq!(r.reach("git.corp.example"), Reach::NotLocal);
        assert_eq!(r.reach("a.example.org"), Reach::PublicOnly);
        assert_eq!(r.reach("10.0.0.5"), Reach::Any);
        assert_eq!(r.reach("[::1]"), Reach::Any);
    }

    #[test]
    fn connections_beyond_the_cap_are_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let proxy = NetProxy::start(rules(1), Some(dir.path())).unwrap();
        // Idle connections that never send a request hold their slot.
        let held: Vec<UnixStream> = (0..MAX_CONNECTIONS)
            .map(|_| UnixStream::connect(proxy.socket_path()).unwrap())
            .collect();
        std::thread::sleep(Duration::from_millis(300));
        let got = ask(&proxy, "CONNECT 127.0.0.1:1 HTTP/1.1\r\n\r\n");
        assert!(got.starts_with("HTTP/1.1 503"), "{got}");
        drop(held);
        std::thread::sleep(Duration::from_millis(300));
        let got = ask(&proxy, "CONNECT example.net:1 HTTP/1.1\r\n\r\n");
        assert!(got.starts_with("HTTP/1.1 403"), "{got}");
    }

    /// An HTTP server that answers every request with what it received.
    fn echo_server() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(conn.try_clone().unwrap());
                    let head = read_head(&mut reader).unwrap();
                    let mut conn = conn;
                    let _ = write!(
                        conn,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                        head.len()
                    );
                    let _ = conn.write_all(&head);
                });
            }
        });
        port
    }

    fn rules(port: u16) -> ProxyRules {
        // A listed IP literal may be loopback; no test-only switch needed.
        ProxyRules::new(vec!["127.0.0.1".into()], Some(&[port]))
    }

    fn ask(proxy: &NetProxy, request: &str) -> String {
        let mut s = UnixStream::connect(proxy.socket_path()).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn proxy_forwards_allowed_and_blocks_the_rest() {
        let port = echo_server();
        let dir = tempfile::TempDir::new().unwrap();
        let proxy = NetProxy::start(rules(port), Some(dir.path())).unwrap();

        let got = ask(
            &proxy,
            &format!("GET http://127.0.0.1:{port}/hello HTTP/1.1\r\nHost: x\r\n\r\n"),
        );
        assert!(got.starts_with("HTTP/1.1 200 OK"), "{got}");
        assert!(got.contains("GET /hello HTTP/1.1"), "{got}");
        assert!(got.contains("Connection: close"), "{got}");

        let got = ask(
            &proxy,
            &format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\nGET /tunnel HTTP/1.1\r\n\r\n"),
        );
        assert!(
            got.starts_with("HTTP/1.1 200 Connection established"),
            "{got}"
        );
        assert!(got.contains("GET /tunnel"), "{got}");

        let got = ask(&proxy, "CONNECT example.com:443 HTTP/1.1\r\n\r\n");
        assert!(got.starts_with("HTTP/1.1 403"), "{got}");
        assert!(got.contains("not in allow_domains"), "{got}");
        let got = ask(
            &proxy,
            &format!("CONNECT 127.0.0.1:{} HTTP/1.1\r\n\r\n", port ^ 1),
        );
        assert!(got.contains("not in allow_tcp_ports"), "{got}");
        assert_eq!(
            proxy.blocked(),
            vec![
                "example.com:443".to_string(),
                format!("127.0.0.1:{}", port ^ 1)
            ]
        );
    }

    #[test]
    fn allowed_names_resolving_to_loopback_are_refused() {
        let port = echo_server();
        let dir = tempfile::TempDir::new().unwrap();
        let rules = ProxyRules::new(vec!["localhost".into()], Some(&[port]));
        let proxy = NetProxy::start(rules, Some(dir.path())).unwrap();
        let got = ask(
            &proxy,
            &format!("CONNECT localhost:{port} HTTP/1.1\r\n\r\n"),
        );
        assert!(got.starts_with("HTTP/1.1 502"), "{got}");
        assert!(got.contains("loopback"), "{got}");
    }

    #[test]
    fn dropping_the_proxy_removes_its_socket() {
        let dir = tempfile::TempDir::new().unwrap();
        let proxy = NetProxy::start(rules(1), Some(dir.path())).unwrap();
        let socket = proxy.socket_path().to_path_buf();
        assert!(socket.exists());
        drop(proxy);
        assert!(!socket.exists());
    }
}
