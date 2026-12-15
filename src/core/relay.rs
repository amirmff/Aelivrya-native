//! HTTP/CONNECT relay for proxy mode.
//!
//! When the VPN client exposes only a local proxy (no TUN adapter), the hotspot still gives
//! clients a network — this relay is what turns a client's "HTTP proxy = 192.168.137.1:8888"
//! setting into traffic that leaves through the VPN.
//!
//! Deliberately small and dependency-free: a thread per connection, straight byte piping, and a
//! stop flag. It is a relay, not a cache or a TLS terminator.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 8888;

#[derive(Default)]
pub struct Stats {
    pub connections: AtomicU32,
    pub failed: AtomicU32,
}

pub struct Relay {
    port: u16,
    stop: Arc<AtomicBool>,
    stats: Arc<Stats>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Relay {
    /// Bind `0.0.0.0:port` and start accepting. Returns once the socket is listening, so a
    /// failure to bind is reported to the caller instead of disappearing into a thread.
    pub fn start(port: u16) -> Result<Self, String> {
        let listener = TcpListener::bind(("0.0.0.0", port))
            .map_err(|e| format!("cannot listen on port {port}: {e}"))?;
        // Port 0 asks the OS for an ephemeral port; report the one actually bound.
        let bound = listener
            .local_addr()
            .map_err(|e| format!("socket address: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("socket setup: {e}"))?;

        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(Stats::default());
        let thread_stop = Arc::clone(&stop);
        let thread_stats = Arc::clone(&stats);

        let thread = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _peer)) => {
                        thread_stats.connections.fetch_add(1, Ordering::Relaxed);
                        let stats = Arc::clone(&thread_stats);
                        std::thread::spawn(move || {
                            if handle(stream).is_err() {
                                stats.failed.fetch_add(1, Ordering::Relaxed);
                            }
                        });
                    }
                    Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            port: bound,
            stop,
            stats,
            thread: Some(thread),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn connections(&self) -> u32 {
        self.stats.connections.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> u32 {
        self.stats.failed.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle(mut client: TcpStream) -> std::io::Result<()> {
    client.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(client.try_clone()?);

    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    if request_line.is_empty() {
        return Ok(());
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();

    // Drain the header block (needed for CONNECT, harmless otherwise).
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        headers.push(line);
    }

    if method.eq_ignore_ascii_case("CONNECT") {
        let upstream = TcpStream::connect(&target)?;
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
        pipe_both(client, reader, upstream);
        return Ok(());
    }

    // Absolute-form request: GET http://host:port/path HTTP/1.1
    let Some(rest) = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("HTTP://"))
    else {
        client.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")?;
        return Ok(());
    };

    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let authority = if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };

    let mut upstream = TcpStream::connect(&authority)?;
    let mut forwarded = format!("{method} {path} {version}\r\n");
    let mut host_seen = false;
    for line in &headers {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("proxy-connection") || lower.starts_with("connection:") {
            continue;
        }
        if lower.starts_with("host:") {
            host_seen = true;
        }
        forwarded.push_str(line);
    }
    if !host_seen {
        forwarded.push_str(&format!("Host: {authority}\r\n"));
    }
    forwarded.push_str("Connection: close\r\n\r\n");

    upstream.write_all(forwarded.as_bytes())?;
    upstream.flush()?;

    // Upload any request body the client is still sending.
    if let Some(length) = content_length(&headers) {
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body)?;
        upstream.write_all(&body)?;
    }

    let mut response = Vec::new();
    upstream.read_to_end(&mut response)?;
    client.write_all(&response)?;
    Ok(())
}

fn content_length(headers: &[String]) -> Option<usize> {
    headers.iter().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        lower
            .strip_prefix("content-length:")
            .and_then(|value| value.trim().parse().ok())
    })
}

fn pipe_both(client: TcpStream, mut reader: BufReader<TcpStream>, upstream: TcpStream) {
    let mut upstream_writer = match upstream.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    };
    let mut upstream_reader = BufReader::new(upstream);
    let mut client_writer = match client.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    };

    let up = std::thread::spawn(move || {
        let mut buffer = [0u8; 16 * 1024];
        while let Ok(read) = reader.read(&mut buffer) {
            if read == 0 || upstream_writer.write_all(&buffer[..read]).is_err() {
                break;
            }
        }
        let _ = upstream_writer.shutdown(std::net::Shutdown::Both);
    });

    let mut buffer = [0u8; 16 * 1024];
    while let Ok(read) = upstream_reader.read(&mut buffer) {
        if read == 0 || client_writer.write_all(&buffer[..read]).is_err() {
            break;
        }
    }
    let _ = client_writer.shutdown(std::net::Shutdown::Both);
    let _ = up.join();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    /// A one-shot HTTP server that answers any request with a known body.
    fn echo_server() -> (u16, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 2048];
                let _ = stream.read(&mut buffer);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
            }
        });
        (port, handle)
    }

    #[test]
    fn forwards_absolute_form_requests() {
        let (target_port, server) = echo_server();
        let mut relay = Relay::start(0).unwrap();
        let relay_port = relay.port();

        let mut client = TcpStream::connect(("127.0.0.1", relay_port)).unwrap();
        let request = format!(
            "GET http://127.0.0.1:{target_port}/x HTTP/1.1\r\nHost: 127.0.0.1:{target_port}\r\n\r\n"
        );
        client.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();

        assert!(response.starts_with("HTTP/1.1 200"), "got: {response}");
        assert!(response.ends_with("hello"), "got: {response}");
        relay.stop();
        let _ = server.join();
    }
}
