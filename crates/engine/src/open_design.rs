//! Opens a design file and streams progress to the opening dialog.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use serde::Serialize;
use tokio::{sync::Notify, task::JoinSet};
use tokio_util::sync::CancellationToken;

// ---------------------------------------------------------------- events (wire format)

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Model,
    Pcb,
    Data,
    Sim,
}

#[derive(Serialize, Clone, Debug)]
pub struct ItemInfo {
    pub id: String, // unique inside the file
    pub kind: Kind,
    pub name: String,
    pub detail: Option<String>,     // e.g. "38 features", "4 layers"
    pub depends_on: Option<String>, // id of another item (a Sim needs its Model)
}

/// Serialized as {"type":"item_failed","id":"...",...}; the UI reads these exact names.
#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpenEvent {
    Reading { loaded: u64, total: u64 },
    Manifest { items: Vec<ItemInfo> },
    ItemStarted { id: String },
    ItemProgress { id: String, fraction: f32 },
    ItemDone { id: String },
    ItemFailed { id: String, code: String, message: String },
    ItemSkipped { id: String, reason: String },
    Preparing { first: Option<String> },
    Finished { failed: u32, skipped: u32 },
    Fatal { code: String, message: String, detail: Option<String>, retryable: bool },
    Cancelled,
}

/// Where events go.
pub trait Sink: Send + Sync {
    fn send(&self, e: OpenEvent);
}

// ---------------------------------------------------------------- errors

#[derive(thiserror::Error, Debug)]
pub enum OpenError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(String),
    #[error("format {found} is newer than supported {supported}")]
    Version { found: u32, supported: u32 },
    #[error("view: {0}")]
    View(String),
    #[error("cancelled")]
    Cancelled,
}

impl OpenError {
    pub fn to_fatal(&self) -> OpenEvent {
        use std::io::ErrorKind::*;
        let (code, message, detail, retryable): (&str, String, Option<String>, bool) = match self {
            OpenError::Io(e) => match e.kind() {
                NotFound => ("E_IO_NOT_FOUND", "The file was moved or deleted.".into(), Some(e.to_string()), true),
                PermissionDenied => (
                    "E_IO_DENIED",
                    "TANIT can't read this file. Check its permissions, or close the program that is using it.".into(),
                    Some(e.to_string()),
                    true,
                ),
                _ => {
                    ("E_IO_READ", "The file can't be read. It may have been moved, or another program is using it.".into(), Some(e.to_string()), true)
                }
            },
            OpenError::Parse(d) => ("E_PARSE", "The file is damaged or isn't a TANIT design.".into(), Some(d.clone()), false),
            OpenError::Version { found, supported } => (
                "E_VERSION",
                "This design was saved by a newer version of TANIT. Update TANIT to open it.".into(),
                Some(format!("file format {found}, this version reads up to {supported}")),
                false,
            ),
            OpenError::View(d) => ("E_VIEW", "The design loaded but the view could not be prepared.".into(), Some(d.clone()), true),
            OpenError::Cancelled => ("E_CANCELLED", "Cancelled.".into(), None, false),
        };
        OpenEvent::Fatal { code: code.into(), message, detail, retryable }
    }
}

pub struct ItemError {
    pub code: String,
    pub message: String,
}

// ---------------------------------------------------------------- backend trait

pub trait Backend: Send + Sync + 'static {
    fn manifest(&self, bytes: &[u8]) -> Result<Vec<ItemInfo>, OpenError>;
    fn rebuild(&self, bytes: &[u8], item: &ItemInfo, cancel: &CancellationToken) -> Result<(), ItemError>;
    fn prepare_view(&self, first: Option<&ItemInfo>) -> Result<(), OpenError>;
}

// ---------------------------------------------------------------- the open pipeline

#[derive(Clone, Copy, PartialEq)]
enum St {
    Pending,
    Done,
    Failed,
    Skipped,
}

struct Shared {
    st: Mutex<HashMap<String, St>>,
    wake: Notify,
}

impl Shared {
    fn get(&self, id: &str) -> St {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).get(id).copied().unwrap_or(St::Done)
    }
    fn set(&self, id: &str, s: St) {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), s);
        self.wake.notify_waiters();
    }
}

pub async fn run<B: Backend>(backend: Arc<B>, path: PathBuf, sink: Arc<dyn Sink>, cancel: CancellationToken) {
    match run_inner(backend, path, sink.clone(), cancel).await {
        Ok(()) => {}
        Err(OpenError::Cancelled) => sink.send(OpenEvent::Cancelled),
        Err(e) => sink.send(e.to_fatal()),
    }
}

async fn run_inner<B: Backend>(backend: Arc<B>, path: PathBuf, sink: Arc<dyn Sink>, cancel: CancellationToken) -> Result<(), OpenError> {
    let path_clone = path.clone();
    let buf = tokio::task::spawn_blocking(move || std::fs::read(&path_clone)).await.map_err(|_| OpenError::Cancelled)?.map_err(OpenError::Io)?;
    let total = buf.len() as u64;
    sink.send(OpenEvent::Reading { loaded: total, total });
    let bytes = Arc::new(buf);

    let items = {
        let (b, by) = (backend.clone(), bytes.clone());
        tokio::task::spawn_blocking(move || b.manifest(&by)).await.map_err(|e| OpenError::Parse(e.to_string()))??
    };
    sink.send(OpenEvent::Manifest { items: items.clone() });

    let shared = Arc::new(Shared { st: Mutex::new(items.iter().map(|i| (i.id.clone(), St::Pending)).collect()), wake: Notify::new() });
    let mut lanes: HashMap<Kind, Vec<ItemInfo>> = HashMap::new();
    for it in &items {
        lanes.entry(it.kind).or_default().push(it.clone());
    }
    let mut set = JoinSet::new();
    for (_, lane) in lanes {
        set.spawn(run_lane(backend.clone(), bytes.clone(), lane, shared.clone(), sink.clone(), cancel.clone()));
    }
    while set.join_next().await.is_some() {}
    if cancel.is_cancelled() {
        return Err(OpenError::Cancelled);
    }

    let first = items.iter().find(|i| i.kind == Kind::Model).or(items.first()).cloned();
    sink.send(OpenEvent::Preparing { first: first.as_ref().map(|i| i.id.clone()) });
    {
        let b = backend.clone();
        let f = first.clone();
        tokio::task::spawn_blocking(move || b.prepare_view(f.as_ref())).await.map_err(|e| OpenError::View(e.to_string()))??;
    }

    let st = shared.st.lock().unwrap_or_else(|e| e.into_inner());
    let failed = st.values().filter(|s| **s == St::Failed).count() as u32;
    let skipped = st.values().filter(|s| **s == St::Skipped).count() as u32;
    sink.send(OpenEvent::Finished { failed, skipped });
    Ok(())
}

async fn run_lane<B: Backend>(
    backend: Arc<B>,
    bytes: Arc<Vec<u8>>,
    lane: Vec<ItemInfo>,
    sh: Arc<Shared>,
    sink: Arc<dyn Sink>,
    cancel: CancellationToken,
) {
    'items: for it in lane {
        if cancel.is_cancelled() {
            return;
        }
        if let Some(dep) = &it.depends_on {
            loop {
                let woken = sh.wake.notified();
                match sh.get(dep) {
                    St::Done => break,
                    St::Failed | St::Skipped => {
                        sh.set(&it.id, St::Skipped);
                        sink.send(OpenEvent::ItemSkipped { id: it.id.clone(), reason: format!("needs {dep}") });
                        continue 'items;
                    }
                    St::Pending => {
                        tokio::select! { _ = woken => {}, _ = cancel.cancelled() => return }
                    }
                }
            }
        }
        sink.send(OpenEvent::ItemStarted { id: it.id.clone() });
        let (b, by, item, c) = (backend.clone(), bytes.clone(), it.clone(), cancel.clone());
        let res = tokio::task::spawn_blocking(move || b.rebuild(&by, &item, &c)).await;
        if cancel.is_cancelled() {
            return;
        }
        let st = match res {
            Ok(Ok(())) => {
                sink.send(OpenEvent::ItemDone { id: it.id.clone() });
                St::Done
            }
            Ok(Err(e)) => {
                sink.send(OpenEvent::ItemFailed { id: it.id.clone(), code: e.code, message: e.message });
                St::Failed
            }
            Err(_) => {
                sink.send(OpenEvent::ItemFailed { id: it.id.clone(), code: "E_PANIC".into(), message: "Rebuilding this item crashed.".into() });
                St::Failed
            }
        };
        sh.set(&it.id, st);
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    struct Vec_(Mutex<Vec<OpenEvent>>);
    impl Sink for Vec_ {
        fn send(&self, e: OpenEvent) {
            self.0.lock().unwrap().push(e);
        }
    }

    struct Fake;
    impl Backend for Fake {
        fn manifest(&self, _: &[u8]) -> Result<Vec<ItemInfo>, OpenError> {
            let it =
                |id: &str, kind, dep: Option<&str>| ItemInfo { id: id.into(), kind, name: id.into(), detail: None, depends_on: dep.map(Into::into) };
            Ok(vec![it("Chassis", Kind::Model, None), it("Static", Kind::Sim, Some("Chassis")), it("BOM", Kind::Data, None)])
        }
        fn rebuild(&self, _: &[u8], item: &ItemInfo, _: &CancellationToken) -> Result<(), ItemError> {
            if item.id == "Chassis" { Err(ItemError { code: "E_FEATURE_REBUILD".into(), message: "edge missing".into() }) } else { Ok(()) }
        }
        fn prepare_view(&self, _: Option<&ItemInfo>) -> Result<(), OpenError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn failed_model_skips_its_sim_and_still_finishes() {
        let path = std::env::temp_dir().join("od_test.tanit");
        std::fs::write(&path, b"x").unwrap();
        let sink = Arc::new(Vec_(Mutex::new(vec![])));
        run(Arc::new(Fake), path, sink.clone(), CancellationToken::new()).await;
        let ev = sink.0.lock().unwrap();
        assert!(ev.iter().any(|e| matches!(e, OpenEvent::ItemFailed { id, .. } if id == "Chassis")));
        assert!(ev.iter().any(|e| matches!(e, OpenEvent::ItemSkipped { id, .. } if id == "Static")));
        assert!(matches!(ev.last(), Some(OpenEvent::Finished { failed: 1, skipped: 1 })));
    }

    #[tokio::test]
    async fn missing_file_is_a_retryable_fatal() {
        let sink = Arc::new(Vec_(Mutex::new(vec![])));
        run(Arc::new(Fake), "/nope/missing.tanit".into(), sink.clone(), CancellationToken::new()).await;
        assert!(matches!(sink.0.lock().unwrap().last(), Some(OpenEvent::Fatal { retryable: true, .. })));
    }
}
