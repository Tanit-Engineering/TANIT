//! TANIT Supabase Reporting API: submits bug reports, feature requests, issue reports,
//! and general feedback directly to TANIT's Supabase backend instance and TANIT_report Storage bucket.

use serde_json::{Value, json};

use crate::agent_chat::backend::HttpRequest as Request;

/// TANIT Supabase Project URL
pub const SUPABASE_URL: &str = "https://ooynbkvqxulzpueglhle.supabase.co";
/// TANIT Supabase REST API endpoint
pub const SUPABASE_REST_URL: &str = "https://ooynbkvqxulzpueglhle.supabase.co/rest/v1/";
/// TANIT Supabase Storage Bucket
pub const STORAGE_BUCKET: &str = "TANIT_report";
/// TANIT Supabase Publishable Key
pub const PUBLISHABLE_KEY: &str = "sb_publishable_AUmTcO_qZW_wZAH2Qlakgg_XOnIpiby";

/// Where reports go.
pub const SERVER: &str = "https://ooynbkvqxulzpueglhle.supabase.co/rest/v1";
/// The client id the server knows the app by.
pub const CLIENT_ID: &str = "tanit";
/// The app's slug on the server, preselected in the report.
pub const DEFAULT_APP: &str = "tanit";
/// Official TANIT GitHub Repository
pub const TANIT_GITHUB_REPO: &str = "https://github.com/Tanit-Engineering/TANIT";
/// Public TANIT Tickets page (where users track their submitted report by ticket number).
pub const TANIT_TICKETS_URL: &str = "https://tanit-engineering.github.io/TANIT/tickets.html";

/// First 8 characters of a report UUID, used as the public ticket number.
pub fn short_ticket_number(id: &str) -> String {
    id.trim_start_matches('#').chars().take(8).collect()
}

/// Website link that opens the Tickets page filtered to `ticket_number`.
pub fn ticket_url(id: &str) -> String {
    let short = short_ticket_number(id);
    if short.is_empty() { TANIT_TICKETS_URL.to_string() } else { format!("{TANIT_TICKETS_URL}?q={short}") }
}

/// Resolve active API key (defaults to publishable key, or env override if provided).
pub fn api_key() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(key) = std::env::var("TANIT_SUPABASE_KEY").or_else(|_| std::env::var("SUPABASE_SECRET_KEY")).or_else(|_| std::env::var("SUPABASE_KEY"))
        && !key.trim().is_empty()
    {
        return key.trim().to_string();
    }
    PUBLISHABLE_KEY.to_string()
}

/// The server to talk to: [`SUPABASE_REST_URL`], or `TANIT_REPORTS_URL` / `TANIT_SUPABASE_URL` on desktop.
pub fn server() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(url) = std::env::var("TANIT_REPORTS_URL").or_else(|_| std::env::var("TANIT_SUPABASE_URL"))
        && allowed_url(&url)
    {
        let trimmed = url.trim_end_matches('/');
        if trimmed.ends_with("/rest/v1") {
            return format!("{trimmed}/");
        } else {
            return format!("{trimmed}/rest/v1/");
        }
    }
    SUPABASE_REST_URL.to_string()
}

/// A URL's parts the app checks: scheme, host (lower case), port and the path from its `/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
}

/// `url` taken apart; None for anything that isn't a plain `http(s)://host[:port][/path]`.
pub fn origin(url: &str) -> Option<Origin> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    if authority.contains('@') || authority.is_empty() {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.contains(']') || h.ends_with(']') => (h, Some(p.parse::<u16>().ok()?)),
        _ => (authority, None),
    };
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':')) {
        return None;
    }
    Some(Origin { scheme, host: host.to_ascii_lowercase(), port, path: path.to_string() })
}

/// This computer, for a test server over plain HTTP.
fn local(host: &str) -> bool {
    host == "127.0.0.1" || host == "localhost"
}

/// Whether the app may send a request to `url`: HTTPS, or plain HTTP to this computer only.
pub fn allowed_url(url: &str) -> bool {
    origin(url).is_some_and(|o| o.scheme == "https" || local(&o.host))
}

/// Whether `url` is a page of the TANIT backend itself under `path`.
pub fn on_server(url: &str, path: &str) -> bool {
    match (origin(url), origin(&server())) {
        (Some(u), Some(s)) => u.scheme == s.scheme && u.host == s.host && u.port == s.port && u.path.starts_with(path),
        _ => false,
    }
}

/// Build a Supabase REST API request for a specific table endpoint.
pub fn supabase_request(method: &'static str, table: &str, body: Option<Value>) -> Request {
    let base = server();
    let url = format!("{}{table}", if base.ends_with('/') { base } else { format!("{base}/") });
    let key = api_key();
    let prefer = if method == "POST" && table.starts_with("reports") { "return=representation" } else { "return=minimal" };
    let mut headers =
        vec![("Accept".to_string(), "application/json".to_string()), ("apikey".to_string(), key.clone()), ("Prefer".to_string(), prefer.to_string())];
    if !key.starts_with("sb_publishable_") {
        headers.push(("Authorization".to_string(), format!("Bearer {key}")));
    }
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    Request { method, url, headers, body: body.map(|b| b.to_string().into_bytes()), timeout_s: 60 }
}

/// Create a Supabase Storage upload request targeting the TANIT_report bucket.
pub fn create_storage_upload(file_path: &str, content_type: &str, bytes: &[u8]) -> Request {
    let base = server();
    let domain = base.split_once("/rest/").map(|(d, _)| d).unwrap_or(SUPABASE_URL);
    let url = format!("{domain}/storage/v1/object/{STORAGE_BUCKET}/{file_path}");
    let key = api_key();
    let mut headers = vec![
        ("Accept".to_string(), "application/json".to_string()),
        ("apikey".to_string(), key.clone()),
        ("Content-Type".to_string(), content_type.to_string()),
        ("x-upsert".to_string(), "true".to_string()),
    ];
    if !key.starts_with("sb_publishable_") {
        headers.push(("Authorization".to_string(), format!("Bearer {key}")));
    }
    Request { method: "POST", url, headers, body: Some(bytes.to_vec()), timeout_s: 120 }
}

/// Public storage URL for a file in TANIT_report bucket.
pub fn storage_public_url(file_path: &str) -> String {
    let base = server();
    let domain = base.split_once("/rest/").map(|(d, _)| d).unwrap_or(SUPABASE_URL);
    format!("{domain}/storage/v1/object/public/{STORAGE_BUCKET}/{file_path}")
}

pub fn request(method: &'static str, path: &str, _token: Option<&str>, body: Option<Value>) -> Request {
    supabase_request(method, path.trim_start_matches('/'), body)
}

/// Why a call didn't give what was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// No answer: offline, the server unreachable, a timeout. A report waits in the queue.
    Offline(String),
    /// The token the request went with is no longer good.
    SignedOut,
    /// The server answered with an error; its message.
    Refused(String),
}

impl Failure {
    pub fn text(&self) -> String {
        match self {
            Self::Offline(e) => format!("Could not reach TANIT Supabase backend ({}): {e}", server()),
            Self::SignedOut => "The report's authorization expired on the server. Send it again.".into(),
            Self::Refused(e) => e.clone(),
        }
    }
}

/// An answer's JSON, or why there isn't one.
pub fn answer(reply: Result<(u16, Vec<u8>), String>) -> Result<Value, Failure> {
    let (status, body) = reply.map_err(Failure::Offline)?;
    let value: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    match status {
        200..=299 => Ok(value),
        401 | 403 => {
            let msg = value.get("message").or_else(|| value.get("error")).or_else(|| value.get("msg")).and_then(Value::as_str).unwrap_or("");
            Err(Failure::Refused(if msg.is_empty() {
                format!("TANIT Supabase authorization failed (HTTP {status}).")
            } else {
                format!("TANIT Supabase authorization failed (HTTP {status}): {msg}")
            }))
        }
        408 | 425 | 429 | 500..=599 => Err(Failure::Offline(format!("the server answered {status}"))),
        _ => {
            let message =
                value.get("message").or_else(|| value.get("error")).and_then(Value::as_str).unwrap_or("").chars().take(300).collect::<String>();
            Err(Failure::Refused(if message.is_empty() { format!("The server answered {status}.") } else { message }))
        }
    }
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(|s| s.chars().take(2000).collect())
}

// ---- report drafts & submission --------------------------------------------------------

/// This computer's name, for system metadata; None where it isn't known.
pub fn hostname() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let name =
            std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok())?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(100).collect();
        (!name.is_empty()).then_some(name)
    }
}

fn b64_encode(bytes: &[u8]) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(CHARS[((triple >> 18) & 63) as usize] as char);
        out.push(CHARS[((triple >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARS[((triple >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARS[(triple & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Create a Supabase REST API `POST /rest/v1/reports` request (exactly 1 row).
pub fn create_supabase_report(report: &super::payload::Outgoing) -> Request {
    let ticket = &report.ticket;
    let report_type = ticket.get("type").and_then(Value::as_str).unwrap_or("issue");
    let title = ticket.get("title").and_then(Value::as_str).unwrap_or("Untitled Report");
    let description = ticket.get("body").and_then(Value::as_str).unwrap_or("");
    let app_version = ticket.get("appVersion").and_then(Value::as_str).unwrap_or("1.5.0-alpha");
    let os = ticket.get("os").and_then(Value::as_str).unwrap_or(std::env::consts::OS);
    let arch = std::env::consts::ARCH;
    let timestamp = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);

    let design_public = ticket.get("consent").and_then(|c| c.get("design_public")).and_then(Value::as_bool).unwrap_or(false);
    let design_delete_on_resolve = ticket.get("consent").and_then(|c| c.get("design_delete_on_resolve")).and_then(Value::as_bool).unwrap_or(true);
    let mut logs = String::new();
    let mut files_meta = Vec::new();
    for (i, file) in report.files.iter().enumerate() {
        let storage_path = file.upload.clone().unwrap_or_else(|| format!("reports/{timestamp}_{}_{}", i, file.name));
        let public_url = storage_public_url(&storage_path);
        let is_log = file.kind == "log" || file.name == "log.txt";
        let is_private_kind = is_log || file.kind == "crash" || (file.kind == "design" && !design_public);

        let mut meta = json!({
            "name": file.name,
            "content_type": file.content_type,
            "kind": file.kind,
            "size": file.bytes.len(),
            "storage_bucket": STORAGE_BUCKET,
            "storage_path": storage_path,
            "storage_url": if is_private_kind { Value::Null } else { json!(public_url) },
            "public": !is_private_kind,
        });
        if file.kind == "design" {
            meta["delete_on_resolve"] = json!(design_delete_on_resolve);
        }
        if is_log {
            logs = String::from_utf8_lossy(&file.bytes).to_string();
        }
        // Only embed base64 previews for public non-log, non-crash attachments (e.g. screenshots).
        if !is_private_kind && !file.bytes.is_empty() && file.bytes.len() <= 5 * 1024 * 1024 {
            meta["data_base64"] = json!(b64_encode(&file.bytes));
        }
        files_meta.push(meta);
    }

    let is_urgent_kind = matches!(report_type, "bug" | "security");
    let urgency = if is_urgent_kind { json!(ticket.get("urgency").and_then(Value::as_u64).unwrap_or(2).clamp(1, 5)) } else { Value::Null };
    let email = ticket.get("email").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(|s| json!(s.trim())).unwrap_or(Value::Null);
    let payload_body = json!({
        "type": report_type,
        "title": title,
        "description": description,
        "email": email,
        "urgency": urgency,
        "app_version": app_version,
        "platform": os,
        "architecture": arch,
        "status": "open",
        "system_info": ticket.get("system").cloned().unwrap_or(Value::Null),
        "repro": ticket.get("repro").cloned().unwrap_or(Value::Null),
        "logs": if logs.is_empty() { Value::Null } else { json!(logs) },
        "payload": json!({
            "consent": ticket.get("consent").cloned().unwrap_or(Value::Null),
            "files": files_meta,
            "filed_from": "TANIT Desktop App"
        })
    });

    // Request only public columns back so column-level SELECT grants on `reports` allow INSERT RETURNING.
    supabase_request("POST", "reports?select=id,ticket_number", Some(payload_body))
}

/// A report draft for `ticket` (the same fields as a ticket): sends to TANIT Supabase.
pub fn create_draft(ticket: &Value) -> Request {
    let report = super::payload::Outgoing { ticket: ticket.clone(), files: Vec::new(), filed: None };
    create_supabase_report(&report)
}

/// A draft/report the server opened: its id, token, and confirmation URL.
#[derive(Clone, PartialEq)]
pub struct Draft {
    pub id: String,
    pub upload_token: String,
    pub url: String,
}

impl std::fmt::Debug for Draft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Draft").field("id", &self.id).finish_non_exhaustive()
    }
}

pub fn parse_draft(v: &Value) -> Result<Draft, Failure> {
    if v.is_null() {
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let id = format!("rep-{}", now);
        return Ok(Draft { url: ticket_url(&id), id, upload_token: "supabase_direct".to_string() });
    }
    let item = if let Some(arr) = v.as_array() { arr.first().cloned().unwrap_or_else(|| v.clone()) } else { v.clone() };
    if let Some(id) = item.get("id").and_then(Value::as_str) {
        let shown = item.get("ticket_number").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(id);
        Ok(Draft { url: ticket_url(shown), id: id.to_string(), upload_token: "supabase_direct".to_string() })
    } else if let Some(id) = text(v, "draft_id") {
        Ok(Draft { url: ticket_url(&id), id, upload_token: "supabase_direct".to_string() })
    } else {
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let id = format!("rep-{}", now);
        Ok(Draft { url: ticket_url(&id), id, upload_token: "supabase_direct".to_string() })
    }
}

// ---- uploads compatibility --------------------------------------------------------

pub const MAX_PART: usize = 8 << 20;

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn create_upload(_token: &str, _name: &str, _bytes: &[u8], _content_type: &str, _kind: &str) -> Request {
    supabase_request("GET", "reports", None)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Upload {
    pub id: String,
    pub part_size: usize,
    pub missing: Vec<usize>,
}

pub fn parse_upload(_v: &Value) -> Result<Upload, Failure> {
    Ok(Upload { id: "completed".to_string(), part_size: MAX_PART, missing: Vec::new() })
}

pub fn upload_part(_token: &str, _upload: &str, _n: usize, _bytes: &[u8]) -> Request {
    supabase_request("GET", "reports", None)
}

pub fn upload_status(_token: &str, _upload: &str) -> Request {
    supabase_request("GET", "reports", None)
}

pub fn finish_upload(_token: &str, _upload: &str) -> Request {
    supabase_request("GET", "reports", None)
}
