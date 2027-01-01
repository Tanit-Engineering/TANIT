//! Problem reports on the ticket server (tickets.tanit.io), always through the browser:
//! Send creates a report draft (no account needed), uploads the ticked attachments in resumable
//! parts and opens the draft's page in the browser, where the person signs in and files it. The
//! app keeps no account details: no sign-in, no token. A report that cannot reach the server is
//! kept in a queue folder until the person sends it again.
//!
//! The network is used only when the person sends a report (or an agent asks for one,
//! `agent`); nothing runs in the background.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

use crate::SolveApp;
use crate::agent_chat::backend::HttpRequest;

pub mod agent;
pub mod api;
pub mod payload;
pub mod queue;

/// An HTTP answer: status and body, or why there is none.
pub type Reply = Result<(u16, Vec<u8>), String>;
/// Sends a request and answers on the channel (a worker thread on the desktop, `fetch` on the
/// web): the window never waits on the network.
pub type Http = Arc<dyn Fn(HttpRequest, Sender<Reply>) + Send + Sync>;

/// The keyring entry test builds kept a sign-in in; the app removes it once (it keeps none).
pub const SECRET_ID: &str = "tickets.tanit.io";

/// A request on its way.
pub struct Call(Receiver<Reply>);

impl Call {
    pub(crate) fn start(http: &Http, request: HttpRequest) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        http(request, tx);
        Self(rx)
    }
    /// The answer once it came.
    pub(crate) fn poll(&self) -> Option<Reply> {
        match self.0.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the request ended without an answer".into())),
        }
    }
}

/// Where sending a report is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Post single report row to Supabase REST API.
    Draft,
    /// Upload file attachment to Supabase Storage bucket TANIT_report.
    Open(usize),
}

/// A failed request's phase and attachment.
fn step_context(step: Step, files: &[payload::File], _missing: &std::collections::VecDeque<usize>) -> String {
    let file =
        |i: usize| files.get(i).map_or("attachment", |file| file.name.as_str()).chars().filter(|c| !c.is_control()).take(100).collect::<String>();
    match step {
        Step::Draft => "submit report row to Supabase".into(),
        Step::Open(i) => format!("upload {} to TANIT_report storage bucket", file(i)),
    }
}

pub struct Sending {
    pub report: payload::Outgoing,
    /// Its queue folder, when it came from the queue.
    folder: Option<PathBuf>,
    step: Step,
    call: Option<Call>,
    /// The current file's part size and the parts it still needs (numbered from 1).
    #[allow(dead_code)]
    part_size: usize,
    missing: std::collections::VecDeque<usize>,
    pub sent: usize,
    pub total: usize,
    /// The draft, once the server opened it.
    draft: Option<api::Draft>,
    /// Times an upload was resumed or started again (parts missing, a hash mismatch): a few, then
    /// the report fails rather than going round for ever.
    #[allow(dead_code)]
    redo: u8,
    /// The current step went unanswered once and is being sent again.
    again: bool,
    /// The current request's method and path (`PUT /api/uploads/up1/parts/1`), for the log.
    asked: String,
}

/// How the last report went.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The draft is on the server with its files, and its page opened in the browser (its
    /// address, to open again).
    Opened(String),
    /// The server could not be reached: the report waits in the queue (why).
    Queued(String),
    /// The server refused it, or something else went wrong (why).
    Failed(String),
    Cancelled,
    /// The same report went to the server within [`REPEAT_WINDOW_MS`]: nothing was sent, and its
    /// draft's page is offered instead (#21201).
    AlreadySent(String),
}

/// How long a report that reached the server is offered again instead of being sent twice.
pub const REPEAT_WINDOW_MS: f64 = 30.0 * 60.0 * 1000.0;

/// A report that reached the server: what makes it the same report, its website link, and when.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Sent {
    pub same: String,
    pub url: String,
    /// When, in [`crate::now_ms`]'s milliseconds.
    pub at_ms: f64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub ticket_number: String,
    #[serde(default)]
    pub kind: String,
}

/// Path where local submitted-ticket history is kept (never holds emails or private data).
fn history_path(queue_dir: &std::path::Path) -> PathBuf {
    queue_dir.parent().unwrap_or(queue_dir).join("report-history.json")
}

fn load_history(queue_dir: Option<&std::path::Path>) -> Vec<Sent> {
    let Some(dir) = queue_dir else { return Vec::new() };
    let Ok(bytes) = std::fs::read(history_path(dir)) else { return Vec::new() };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_history(queue_dir: Option<&std::path::Path>, sent: &[Sent]) {
    let Some(dir) = queue_dir else { return };
    let path = history_path(dir);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let keep = sent.len().saturating_sub(50);
    if let Ok(json) = serde_json::to_vec(&sent[keep..]) {
        let _ = std::fs::write(path, json);
    }
}

/// What makes two reports the same one (#17556, #21201): the title and description typed, the
/// failed operation and the design's hash. Attachments ticked or not, and when it was made, don't
/// count.
pub fn same_report(report: &payload::Outgoing) -> String {
    let t = &report.ticket;
    let repro = &t["repro"];
    let key = serde_json::json!([t["title"], t["body"], repro["failing"], repro["design_sha256"]]);
    api::sha256_hex(key.to_string().as_bytes())
}

#[derive(Default)]
pub struct Tickets {
    pub sending: Option<Sending>,
    pub outcome: Option<Outcome>,
    /// The report `sending` and `outcome` belong to (`ticket::TicketDraft::id`; 0: an agent's or
    /// a queued one), and the last such id given out.
    pub owner: u64,
    next_owner: u64,
    /// The last report sent, for Retry after a failure.
    pub last: Option<payload::Outgoing>,
    /// The reports that reached the server in this run, newest last.
    pub sent: Vec<Sent>,
    /// The queue folder; None: no queue (reports made offline wait in memory for this run).
    pub queue_dir: Option<PathBuf>,
    memory_queue: Vec<payload::Outgoing>,
    /// A draft's page to open in the browser (on the next frame, which has the context).
    open_url: Option<String>,
    /// The agent report being sent or waiting in the dialog (`agent`), and the agents' reports
    /// waiting their turn.
    pub agent: Option<String>,
    pub agent_waiting: Vec<tanit_engine::report_issue::Request>,
    /// An old keyring entry has been looked for (once a run).
    old_token_cleared: bool,
}

impl Tickets {
    pub fn new() -> Self {
        let queue_dir = if cfg!(test) { None } else { queue::default_dir() };
        let sent = load_history(queue_dir.as_deref());
        Self { queue_dir, sent, ..Default::default() }
    }
}

/// Test builds kept a sign-in in the keyring; the app keeps none, so it goes.
fn clear_old_token(app: &mut SolveApp) {
    if app.tickets.old_token_cleared {
        return;
    }
    app.tickets.old_token_cleared = true;
    if let Some(s) = app.services.ticket_secrets.as_ref()
        && s.get(SECRET_ID).ok().flatten().is_some()
    {
        let _ = s.delete(SECRET_ID);
    }
}

/// Write a step of sending to the app's log.
fn log(app: &mut SolveApp, text: impl Into<String>) {
    app.session.echo(format!("Problem report: {}", text.into()));
}

/// Send `report`: as a draft whose page opens in the browser.
pub fn send(app: &mut SolveApp, report: payload::Outgoing) {
    send_for(app, report, 0);
}

/// A new report's id, for [`send_for`].
pub fn new_owner(app: &mut SolveApp) -> u64 {
    app.tickets.next_owner += 1;
    app.tickets.next_owner
}

/// [`send`] the report with id `owner` (its dialog's): how it goes is that dialog's.
pub fn send_for(app: &mut SolveApp, report: payload::Outgoing, owner: u64) {
    if app.tickets.sending.is_some() {
        return;
    }
    app.tickets.owner = owner;
    app.tickets.outcome = None;
    let same = same_report(&report);
    let now = crate::now_ms();
    app.tickets.sent.retain(|s| (now - s.at_ms).abs() < REPEAT_WINDOW_MS);
    if let Some(earlier) = app.tickets.sent.iter().rev().find(|s| s.same == same) {
        let url = earlier.url.clone();
        log(app, "the same report was sent a few minutes ago: offered again, nothing sent");
        app.tickets.outcome = Some(Outcome::AlreadySent(url));
        return;
    }
    start(app, report, None);
}

/// Send the last report again (Retry), or the oldest waiting in the queue.
pub fn retry(app: &mut SolveApp, owner: u64) {
    if app.tickets.sending.is_some() {
        return;
    }
    app.tickets.owner = owner;
    app.tickets.outcome = None;
    if !app.tickets.memory_queue.is_empty() {
        let report = app.tickets.memory_queue.remove(0);
        start(app, report, None);
        return;
    }
    if let Some(dir) = app.tickets.queue_dir.clone()
        && let Some(folder) = queue::list(&dir).into_iter().next()
    {
        match queue::load(&folder) {
            Ok(report) => return start(app, report, Some(folder)),
            Err(_) => queue::remove(&folder),
        }
    }
    if let Some(report) = app.tickets.last.clone() {
        start(app, report, None);
    }
}

fn start(app: &mut SolveApp, mut report: payload::Outgoing, folder: Option<PathBuf>) {
    // A draft is new each time: every file goes with it.
    for f in &mut report.files {
        f.upload = None;
        f.done = false;
    }
    report.files.retain(|f| !f.bytes.is_empty());
    report.filed = None;
    app.tickets.last = Some(report.clone());
    let total = 1 + report.files.iter().map(|f| f.bytes.len()).sum::<usize>();
    let timestamp = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for (i, f) in report.files.iter_mut().enumerate() {
        f.upload = Some(format!("reports/{timestamp}_{}_{}", i, f.name));
    }
    log(app, format!("sending \"{}\" with {} attachment(s)", report.ticket["title"].as_str().unwrap_or_default(), report.files.len()));
    let initial_step = match next_file(&report, 0) {
        Some(step) => step,
        None => Step::Draft,
    };
    app.tickets.sending = Some(Sending {
        report,
        folder,
        step: initial_step,
        call: None,
        part_size: api::MAX_PART,
        missing: Default::default(),
        sent: 0,
        total,
        draft: None,
        redo: 0,
        again: false,
        asked: String::new(),
    });
}

/// Stop sending. Nothing is filed: the draft, if made, expires on the server.
pub fn cancel(app: &mut SolveApp) {
    if app.tickets.sending.take().is_some() {
        log(app, "cancelled");
        app.tickets.outcome = Some(Outcome::Cancelled);
    }
}

fn next_file(report: &payload::Outgoing, from: usize) -> Option<Step> {
    let i = (from..report.files.len()).find(|i| report.files.get(*i).is_some_and(|f| !f.done))?;
    Some(Step::Open(i))
}

/// How many reports wait in the queue.
pub fn queued(app: &SolveApp) -> usize {
    app.tickets.queue_dir.as_deref().map_or(0, |d| queue::list(d).len()) + app.tickets.memory_queue.len()
}

/// The server could not be reached: keep the report until the person sends it again.
fn keep_for_later(app: &mut SolveApp, s: Sending, why: String) {
    log(app, format!("could not reach the server ({why}); the report is kept"));
    let Sending { report, folder, .. } = s;
    match (folder, app.tickets.queue_dir.clone()) {
        // It came from the queue: it is still there.
        (Some(_), _) => {}
        (None, Some(dir)) => {
            if let Err(e) = queue::put(&dir, &report) {
                app.tickets.outcome = Some(Outcome::Failed(format!("{why}; and the report could not be kept to send later: {e}")));
                return;
            }
            // Retry sends it from the queue now, not twice.
            app.tickets.last = None;
        }
        (None, None) => {
            app.tickets.memory_queue.push(report);
            app.tickets.last = None;
        }
    }
    app.tickets.outcome = Some(Outcome::Queued(why));
}

fn fail(app: &mut SolveApp, s: &Sending, why: String) {
    log(app, format!("failed: {why}"));
    // The server will not take it as it is: a queued one stops waiting, and its files go.
    if let Some(folder) = &s.folder {
        queue::remove(folder);
    }
    app.tickets.outcome = Some(Outcome::Failed(why));
}

fn finish(app: &mut SolveApp, s: Sending) {
    if let Some(folder) = &s.folder {
        queue::remove(folder);
    }
    match s.draft {
        Some(draft) => {
            log(app, "opened in the browser");
            let ticket_number = api::short_ticket_number(&draft.id);
            let title = s.report.ticket["title"].as_str().unwrap_or("Report").to_string();
            let kind = s.report.ticket["type"].as_str().unwrap_or("bug").to_string();
            app.tickets.sent.push(Sent { same: same_report(&s.report), url: draft.url.clone(), at_ms: crate::now_ms(), title, ticket_number, kind });
            save_history(app.tickets.queue_dir.as_deref(), &app.tickets.sent);
            app.tickets.open_url = Some(draft.url.clone());
            app.tickets.outcome = Some(Outcome::Opened(draft.url));
        }
        None => app.tickets.outcome = Some(Outcome::Failed("The server did not open the report.".into())),
    }
}

/// Advance a report being sent and the agents' requests. Called every frame; does nothing
/// without work.
pub fn tick(app: &mut SolveApp, ctx: &egui::Context) {
    clear_old_token(app);
    tick_send(app);
    agent::tick(app, ctx);
    if let Some(url) = app.tickets.open_url.take() {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    if app.tickets.sending.is_some() {
        // The answers come from another thread: look for them, and draw the progress.
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}

fn tick_send(app: &mut SolveApp) {
    let Some(mut s) = app.tickets.sending.take() else { return };
    let Some(http) = app.services.tickets_http.clone() else {
        fail(app, &s, "this build of TANIT cannot reach the ticket server".into());
        return;
    };
    let token = s.draft.as_ref().map(|d| d.upload_token.clone()).unwrap_or_default();
    let Some(call) = s.call.take() else {
        let r = request(&s, &token);
        s.asked = format!(
            "{} ({} {})",
            step_context(s.step, &s.report.files, &s.missing),
            r.method,
            r.url.strip_prefix(&api::server()).unwrap_or_default(),
        );
        s.call = Some(Call::start(&http, r));
        app.tickets.sending = Some(s);
        return;
    };
    let Some(reply) = call.poll() else {
        s.call = Some(call);
        app.tickets.sending = Some(s);
        return;
    };
    let value = match api::answer(reply) {
        Ok(v) => v,
        // No answer: the same step once more on a new connection, then the report waits.
        Err(api::Failure::Offline(why)) if !s.again => {
            log(app, format!("no answer to {} ({why}); trying once more", s.asked));
            s.again = true;
            app.tickets.sending = Some(s);
            return;
        }
        Err(api::Failure::Offline(why)) => {
            let why = format!("{why} (at {})", s.asked);
            return keep_for_later(app, s, why);
        }
        // A draft's upload token gone stale: the draft expired.
        Err(api::Failure::SignedOut) => return fail(app, &s, "the report's draft expired on the server (HTTP 401)".into()),
        Err(api::Failure::Refused(e)) => return fail(app, &s, e),
    };
    let step = match s.step {
        Step::Open(i) => {
            if let Some(f) = s.report.files.get_mut(i) {
                f.done = true;
                log(app, format!("uploaded {} to TANIT_report storage bucket", f.name));
            }
            s.sent += s.report.files.get(i).map_or(0, |f| f.bytes.len());
            match next_file(&s.report, i + 1) {
                Some(next) => Some(next),
                None => Some(Step::Draft),
            }
        }
        Step::Draft => match api::parse_draft(&value) {
            Ok(d) => {
                log(app, format!("report {} submitted to Supabase", d.id));
                s.draft = Some(d);
                s.sent += 1;
                None // Finish sending after the single draft row POST!
            }
            Err(e) => return fail(app, &s, e.text()),
        },
    };
    s.again = false;
    match step {
        Some(step) => {
            s.step = step;
            app.tickets.sending = Some(s);
        }
        None => finish(app, s),
    }
}

fn request(s: &Sending, _token: &str) -> HttpRequest {
    match s.step {
        Step::Open(i) => {
            let timestamp = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            if let Some(f) = s.report.files.get(i) {
                let storage_path = f.upload.clone().unwrap_or_else(|| format!("reports/{timestamp}_{}_{}", i, f.name));
                api::create_storage_upload(&storage_path, &f.content_type, &f.bytes)
            } else {
                api::create_supabase_report(&s.report)
            }
        }
        _ => api::create_supabase_report(&s.report),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each offline request reports the phase and the file it was working on. File names
    /// may contain control characters: these must not introduce extra log lines.
    #[test]
    fn timeout_step_context_names_the_phase_and_attachment() {
        let files = [
            payload::File {
                name: "log.txt".into(),
                content_type: "text/plain".into(),
                kind: "log".into(),
                bytes: vec![1],
                upload: None,
                done: false,
            },
            payload::File {
                name: "screenshot\n.png".into(),
                content_type: "image/png".into(),
                kind: "screenshot".into(),
                bytes: vec![2],
                upload: None,
                done: false,
            },
        ];
        let parts = std::collections::VecDeque::from([3]);
        assert_eq!(step_context(Step::Draft, &files, &parts), "submit report row to Supabase");
        assert_eq!(step_context(Step::Open(0), &files, &parts), "upload log.txt to TANIT_report storage bucket");
        assert_eq!(step_context(Step::Open(5), &files, &parts), "upload attachment to TANIT_report storage bucket");
    }
}
