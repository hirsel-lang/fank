//! HTTP/1.1 on the Unix socket: `Content-Length` bodies only, keep-alive, JSON.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

use crate::daemon::{Fcd, Reply, is_vm_id};
use crate::host::Host;

const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;

/// Route one request. The laws call this directly; the server calls it per request.
pub fn route<H: Host>(fcd: &mut Fcd<H>, method: &str, path: &str, body: &[u8]) -> Reply {
    let vm = path.strip_prefix("/v1/vms/");
    match (method, path, vm) {
        ("GET", "/v1/info", _) => fcd.info(),
        ("POST", "/v1/images", _) => fcd.add_image(body),
        ("GET", "/v1/vms", _) => fcd.list_vms(),
        (_, _, Some(id)) if !is_vm_id(id) => error(400, "bad_request", "id is [a-z0-9]{32}"),
        ("GET", _, Some(id)) => fcd.get_vm(id),
        ("PUT", _, Some(id)) => fcd.put_vm(id, body),
        ("DELETE", _, Some(id)) => fcd.delete_vm(id),
        (_, "/v1/info" | "/v1/images" | "/v1/vms", _) | (_, _, Some(_)) => {
            error(405, "method_not_allowed", method)
        }
        _ => error(404, "not_found", path),
    }
}

fn error(status: u16, code: &str, detail: &str) -> Reply {
    Reply {
        status,
        body: serde_json::json!({"error": code, "detail": detail}),
    }
}

/// Serve one connection until the peer closes it or asks to.
pub fn serve<H: Host, S: Read + Write>(fcd: &Arc<Mutex<Fcd<H>>>, stream: S) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    loop {
        let request = match read_request(&mut reader) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let reply = error(400, "bad_request", &e.to_string());
                write_reply(reader.get_mut(), &reply, true)?;
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        let reply = {
            let mut fcd = fcd.lock().unwrap_or_else(|p| p.into_inner());
            route(&mut fcd, &request.method, &request.path, &request.body)
        };
        write_reply(reader.get_mut(), &reply, request.close)?;
        if request.close {
            return Ok(());
        }
    }
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
    close: bool,
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_owned())
}

fn read_request<R: BufRead>(r: &mut R) -> io::Result<Option<Request>> {
    let mut head = 0usize;
    let mut line = String::new();
    if r.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    head += line.len();
    let mut parts = line.trim_end().split(' ');
    let (Some(method), Some(path), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad("malformed request line"));
    };
    if version != "HTTP/1.1" {
        return Err(bad("HTTP/1.1 only"));
    }
    let (method, path) = (method.to_owned(), path.to_owned());
    let mut length = 0usize;
    let mut close = false;
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Err(bad("connection closed in the header"));
        }
        head += line.len();
        if head > MAX_HEAD {
            return Err(bad("header too large"));
        }
        let field = line.trim_end_matches(['\r', '\n']);
        if field.is_empty() {
            break;
        }
        let Some((name, value)) = field.split_once(':') else {
            return Err(bad("malformed header field"));
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse().map_err(|_| bad("bad Content-Length"))?;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(bad("Content-Length bodies only"));
        } else if name.eq_ignore_ascii_case("connection") {
            close = value.eq_ignore_ascii_case("close");
        }
    }
    if length > MAX_BODY {
        return Err(bad("body too large"));
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body)?;
    Ok(Some(Request {
        method,
        path,
        body,
        close,
    }))
}

fn write_reply<W: Write>(w: &mut W, reply: &Reply, close: bool) -> io::Result<()> {
    let body = serde_json::to_vec(&reply.body).unwrap_or_else(|_| b"{}".to_vec());
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}\r\n",
        reply.status,
        reason(reply.status),
        body.len(),
        if close { "Connection: close\r\n" } else { "" },
    );
    w.write_all(head.as_bytes())?;
    w.write_all(&body)?;
    w.flush()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        422 => "Unprocessable Content",
        507 => "Insufficient Storage",
        _ => "Internal Server Error",
    }
}
