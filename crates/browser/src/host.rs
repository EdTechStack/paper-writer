//! The program the browser starts: a native messaging loop over any read/write pair.
//!
//! Chrome starts `paper-writer chrome-extension://<id>/` and speaks 4-byte native-endian
//! length + JSON on stdin/stdout. Here the caller and every message are checked, PDF pieces
//! go into `staging`, requests are handed to the inbox and `results/<item>.json` is watched.
//! The helper opens no database and no window.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use base64::Engine as _;
use chrono::Utc;
use serde_json::Value;

use crate::inbox::{self, Inbox, InboxRequest, Seen};
use crate::protocol::{
    BrowserId, ErrorCode, HelloReply, ItemState, MAX_PDF, MAX_PIECE, Outcome, PROTOCOL, PanelProject, Phase, Reply,
    ReplyBody, Request, RequestBody, SaveRequest,
};

/// Largest incoming frame (length prefix + JSON). A PDF piece is 256 KB before base64.
pub const MAX_MESSAGE: usize = 1024 * 1024;
pub const MAX_VERSION: usize = 64;
pub const MAX_PASTED: usize = 512 * 1024;
pub const MAX_TITLE: usize = 2 * 1024;
pub const MAX_URL: usize = 4 * 1024;
pub const MAX_AUTHOR: usize = 512;
pub const MAX_AUTHORS: usize = 500;
pub const MAX_DOI: usize = 256;
pub const MAX_ARXIV: usize = 128;
pub const MAX_VENUE: usize = 512;
pub const MAX_PROJECT: usize = 128;
pub const MAX_FILE_NAME: usize = 255;
pub const MAX_SOURCE_URL: usize = 4 * 1024;
pub const POLL: Duration = Duration::from_millis(100);

/// Brings the running app to the front, or starts it. `true`: the app was running.
pub type Launch = Arc<dyn Fn(bool) -> io::Result<()> + Send + Sync>;

/// Everything the loop needs, all passed in: no environment and no global state.
pub struct Host {
    data: PathBuf,
    app_version: String,
    extension_version: String,
    accepted_ids: Vec<String>,
    launch: Launch,
}

impl Host {
    pub fn new(
        data: impl Into<PathBuf>,
        app_version: impl Into<String>,
        extension_version: impl Into<String>,
        accepted_ids: Vec<String>,
    ) -> Self {
        Host {
            data: data.into(),
            app_version: app_version.into(),
            extension_version: extension_version.into(),
            accepted_ids,
            launch: Arc::new(|_| Err(io::Error::new(io::ErrorKind::Unsupported, "launch is not configured"))),
        }
    }

    pub fn with_launch(mut self, launch: impl Fn(bool) -> io::Result<()> + Send + Sync + 'static) -> Self {
        self.launch = Arc::new(launch);
        self
    }
}

/// The extension id in a browser's first argument (`chrome-extension://<id>/`).
pub fn caller_id(arg: &str) -> Option<&str> {
    let id = arg.strip_prefix("chrome-extension://")?.strip_suffix('/')?;
    is_extension_id(id).then_some(id)
}

/// Chrome ids are 32 letters from a to p.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_lowercase() && b <= b'p')
}

/// Is this caller argument an accepted extension?
pub fn accepts(caller: &str, accepted_ids: &[String]) -> bool {
    caller_id(caller).is_some_and(|id| accepted_ids.iter().any(|a| a == id))
}

/// Real PDFs may have a few bytes before `%PDF-`; the extension accepts it in the first 1024 bytes.
const PDF_HEADER_WINDOW: usize = 1024;
const PDF_MAGIC: &[u8; 5] = b"%PDF-";

/// Version of the extension this app brings: from the extension folder's `manifest.json`,
/// else the app version.
pub fn extension_version(data: &Path, app_version: &str) -> String {
    let base = crate::browsers::extension_root(data);
    let mut dirs: Vec<PathBuf> = crate::browsers::ORDER
        .into_iter()
        .map(|id| base.join(crate::browsers::spec(id).folder_name))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        if let Some(version) = manifest_version(&dir) {
            return version;
        }
    }
    app_version.to_string()
}

fn manifest_version(dir: &Path) -> Option<String> {
    let path = dir.join("manifest.json");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let manifest = serde_json::from_slice::<Value>(&bytes).ok()?;
    crate::connect::manifest_value_version(&manifest).filter(|v| v.len() <= MAX_VERSION)
}

/// Version for the browser named in `hello`, falling back to `fallback` when that folder has no
/// manifest (one browser can lag behind another during an update).
pub fn extension_version_for(data: &Path, browser: Option<BrowserId>, fallback: &str) -> String {
    if let Some(browser) = browser {
        let dir = crate::browsers::extension_root(data).join(crate::browsers::spec(browser).folder_name);
        if let Some(version) = manifest_version(&dir) {
            return version;
        }
    }
    fallback.to_string()
}

/// Run the helper loop until stdin closes. An unknown caller is refused before anything is read
/// or written.
pub fn serve<R: Read, W: Write + Send + 'static>(caller: &str, input: R, output: W, host: Host) -> io::Result<()> {
    if !accepts(caller, &host.accepted_ids) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "unknown extension"));
    }
    let inbox = Inbox::new(&host.data);
    let mut runtime = Runtime {
        search: caller_id(caller).is_some_and(|id| id != crate::ids::EXTENSION_ID),
        host,
        inbox,
        out: Arc::new(Out::new(output)),
        uploads: Uploads::new(),
        cancels: HashMap::new(),
        watchers: Vec::new(),
        stop: Arc::new(AtomicBool::new(false)),
    };
    let result = runtime.run(input);
    runtime.shutdown();
    result
}

struct WatchJob<W: Write + Send + 'static> {
    inbox: Inbox,
    out: Arc<Out<W>>,
    seq: u32,
    item: String,
    request_id: String,
    request: InboxRequest,
    prior: Option<Vec<u8>>,
    cancel: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

struct Runtime<W: Write + Send + 'static> {
    /// The caller has the id Search makes from the folder's path. Its pages look like Chrome,
    /// so what the extension says about its browser does not count then.
    search: bool,
    host: Host,
    inbox: Inbox,
    out: Arc<Out<W>>,
    uploads: Uploads,
    cancels: HashMap<String, Arc<AtomicBool>>,
    watchers: Vec<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl<W: Write + Send + 'static> Runtime<W> {
    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for cancel in self.cancels.values() {
            cancel.store(true, Ordering::SeqCst);
        }
        for watcher in self.watchers.drain(..) {
            let _ = watcher.join();
        }
        self.uploads.clear();
    }

    fn run<R: Read>(&mut self, mut input: R) -> io::Result<()> {
        loop {
            let buf = match read_frame(&mut input)? {
                Frame::Eof => return Ok(()),
                Frame::TooLarge => {
                    tracing::warn!("browser helper: message too large, closing");
                    return Ok(());
                }
                Frame::Message(buf) => buf,
            };
            let value: Value = match serde_json::from_slice(&buf) {
                Ok(value) => value,
                Err(e) => {
                    tracing::warn!(error = %e, "browser helper: bad message");
                    self.out.send(&reply(0, failure_body(Failure::bad("Bad message."))))?;
                    continue;
                }
            };
            let seq = value.get("seq").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
            if let Some(protocol) = value.get("protocol").and_then(Value::as_u64)
                && protocol != u64::from(PROTOCOL)
            {
                self.out.send(&reply(
                    seq,
                    failure_body(Failure::new(ErrorCode::WrongVersion, "Restart your browser to finish the update.")),
                ))?;
                continue;
            }
            let request: Request = match serde_json::from_value(value) {
                Ok(request) => request,
                Err(e) => {
                    tracing::warn!(error = %e, "browser helper: bad message");
                    self.out.send(&reply(seq, failure_body(Failure::bad("Bad message."))))?;
                    continue;
                }
            };
            let seq = request.seq;
            match request.body {
                RequestBody::Hello { browser, extension_version } => {
                    if extension_version.is_empty() || extension_version.len() > MAX_VERSION {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Invalid extension version."))))?;
                        continue;
                    }
                    let browser = if self.search { Some(BrowserId::Search) } else { browser };
                    let version = extension_version_for(&self.host.data, browser, &self.host.extension_version);
                    if let Some(browser) = browser {
                        let seen = Seen { browser, extension_version, at: Utc::now() };
                        if let Err(e) = self.inbox.write_seen(&seen) {
                            tracing::warn!(error = %e, "browser helper: could not write seen");
                            self.out.send(&reply(
                                seq,
                                failure_body(Failure::internal("Could not write handover folder.")),
                            ))?;
                            continue;
                        }
                    }
                    let facts = self.inbox.facts();
                    let state = HelloReply {
                        protocol: PROTOCOL,
                        app_version: self.host.app_version.clone(),
                        extension_version: version,
                        app_running: self.inbox.app_running(),
                        projects: facts.projects,
                        project: facts.project,
                    };
                    self.out.send(&reply(seq, ReplyBody::Hello(state)))?;
                }
                RequestBody::Piece { item, n, data } => match self.uploads.piece(&self.inbox, &item, n, &data) {
                    Ok(()) => self.out.send(&reply(seq, ReplyBody::Ok))?,
                    Err(failure) => {
                        tracing::warn!(code = ?failure.code, message = %failure.message, "browser helper: bad piece");
                        self.out.send(&reply(seq, failure_body(failure)))?;
                    }
                },
                RequestBody::Save(save) => {
                    let mut save = *save;
                    if let Err(failure) = validate_save(&mut save, &self.uploads) {
                        self.out.send(&reply(seq, failure_body(failure)))?;
                        continue;
                    }
                    let item = save.item.clone();
                    let staged = if save.pdf.is_some() {
                        self.uploads.take(&item).map(|u| u.dir)
                    } else {
                        self.uploads.discard(&item);
                        None
                    };
                    self.submit_and_watch(seq, item, InboxRequest::Save(Box::new(save)), staged)?;
                }
                RequestBody::Status { item } => {
                    if !inbox::is_item_id(&item) {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Invalid item id."))))?;
                        continue;
                    }
                    let result = self.inbox.result(&item);
                    let result_time = self.inbox.result_modified(&item);
                    let pending = self.inbox.newest_request_for(&item);
                    // A pending request makes an older result stale: report the request state.
                    let fresh_result = pending
                        .as_ref()
                        .is_none_or(|(_, pending_time)| result_time.is_some_and(|written| written >= *pending_time));
                    let state = if let Some(state) = result.filter(|_| fresh_result) {
                        Some(state)
                    } else if let Some((request, _)) = pending {
                        let mut state = waiting_state(&self.inbox, &item, &request);
                        if self.inbox.app_running() {
                            state.phase = Phase::Working;
                        }
                        Some(state)
                    } else {
                        None
                    };
                    match state {
                        Some(state) => self.out.send(&reply(seq, ReplyBody::Item(state)))?,
                        None => self.out.send(&reply(
                            seq,
                            failure_body(Failure::new(ErrorCode::UnknownItem, "No request for this item.")),
                        ))?,
                    }
                }
                RequestBody::Undo { item } => {
                    if !inbox::is_item_id(&item) {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Invalid item id."))))?;
                        continue;
                    }
                    self.submit_and_watch(seq, item.clone(), InboxRequest::Undo { item }, None)?;
                }
                RequestBody::Move { item, project } => {
                    if !inbox::is_item_id(&item) {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Invalid item id."))))?;
                        continue;
                    }
                    if project.len() > MAX_PROJECT {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Project id is too long."))))?;
                        continue;
                    }
                    self.submit_and_watch(seq, item.clone(), InboxRequest::Move { item, project }, None)?;
                }
                RequestBody::Show { item } => {
                    if item.as_deref().is_some_and(|id| !inbox::is_item_id(id)) {
                        self.out.send(&reply(seq, failure_body(Failure::bad("Invalid item id."))))?;
                        continue;
                    }
                    let was_running = self.inbox.app_running();
                    match self.inbox.submit(&InboxRequest::Show { item }, None) {
                        Ok(_) => match (self.host.launch)(was_running) {
                            Ok(()) => self.out.send(&reply(seq, ReplyBody::Ok))?,
                            Err(e) => {
                                tracing::warn!(error = %e, "browser helper: could not start the app");
                                self.out.send(&reply(
                                    seq,
                                    failure_body(Failure::internal("Could not open Paper Writer.")),
                                ))?;
                            }
                        },
                        Err(e) => {
                            tracing::warn!(error = %e, "browser helper: submit failed");
                            self.out.send(&reply(
                                seq,
                                failure_body(Failure::internal("Could not hand the request over.")),
                            ))?;
                        }
                    }
                }
            }
        }
    }

    fn submit_and_watch(
        &mut self,
        seq: u32,
        item: String,
        request: InboxRequest,
        staged: Option<PathBuf>,
    ) -> io::Result<()> {
        let prior = self.inbox.result_bytes(&item);
        let request_state = request.clone();
        match self.inbox.submit(&request, staged) {
            Ok(request_id) => {
                if self.inbox.app_running() {
                    if let Some(old) = self.cancels.remove(&item) {
                        old.store(true, Ordering::SeqCst);
                    }
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.cancels.insert(item.clone(), cancel.clone());
                    let job = WatchJob {
                        inbox: self.inbox.clone(),
                        out: self.out.clone(),
                        seq,
                        item: item.clone(),
                        request_id,
                        request: request_state,
                        prior,
                        cancel,
                        stop: self.stop.clone(),
                    };
                    let handle = thread::Builder::new().name("tw-browser-watch".into()).spawn(move || watch(job));
                    match handle {
                        Ok(handle) => self.watchers.push(handle),
                        Err(e) => {
                            tracing::warn!(error = %e, "browser helper: could not start the result watcher");
                            self.out
                                .send(&reply(seq, failure_body(Failure::internal("Could not watch the result."))))?;
                        }
                    }
                } else {
                    let state = waiting_state(&self.inbox, &item, &request_state);
                    self.out.send(&reply(seq, ReplyBody::Item(state)))?;
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "browser helper: submit failed");
                self.out.send(&reply(seq, failure_body(Failure::internal("Could not hand the request over."))))?;
            }
        }
        Ok(())
    }
}

/// The answer the helper itself gives when a request is waiting for the app: Undo says `undone`;
/// Save and Move carry the project from `state.json` (the given one, else the last opened).
fn waiting_state(inbox: &Inbox, item: &str, request: &InboxRequest) -> ItemState {
    let mut state = ItemState::new(item, Phase::Waiting);
    match request {
        InboxRequest::Undo { .. } => state.outcome = Some(Outcome::Undone),
        InboxRequest::Save(save) => state.project = project_from_facts(inbox, save.project.as_deref()),
        InboxRequest::Move { project, .. } => state.project = project_from_facts(inbox, Some(project)),
        InboxRequest::Show { .. } => {}
    }
    state
}

fn project_from_facts(inbox: &Inbox, given: Option<&str>) -> Option<PanelProject> {
    let facts = inbox.facts();
    let find = |id: &str| facts.projects.iter().find(|p| p.id == id).cloned();
    given.and_then(find).or_else(|| facts.project.as_deref().and_then(find))
}

/// Poll `results/<item>.json` without blocking the read loop. A result written before this request
/// is not an answer to it: report only a changed result, or the result once the request left the
/// inbox (the app writes the result before it deletes the request).
fn watch<W: Write + Send + 'static>(job: WatchJob<W>) {
    let WatchJob { inbox, out, seq, item, request_id, request, prior, cancel, stop } = job;
    let mut baseline = prior;
    loop {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        if cancel.load(Ordering::SeqCst) {
            // A newer request replaced this watcher: still give this seq its last answer.
            // A final result only counts when this request has left the inbox.
            let own_left = !inbox.has_request(&request_id);
            let state = match inbox.result(&item) {
                Some(state) if own_left && matches!(state.phase, Phase::Done | Phase::Failed | Phase::Waiting) => state,
                _ => waiting_state(&inbox, &item, &request),
            };
            let _ = out.send(&reply(seq, ReplyBody::Item(state)));
            return;
        }
        let running = inbox.app_running();
        let present = inbox.has_request(&request_id);
        let bytes = inbox.result_bytes(&item);
        let mut sent = false;
        if let Some(ref current) = bytes
            && Some(current) != baseline.as_ref()
            && let Some(state) = inbox.result(&item)
        {
            let terminal = matches!(state.phase, Phase::Done | Phase::Failed | Phase::Waiting);
            // A final result from another request must not be taken as this request's
            // answer while this request still waits in the inbox. A Save that waits
            // offline is different: it stays in the inbox, and "waiting" is its answer.
            let own_wait = state.phase == Phase::Waiting && matches!(request, InboxRequest::Save(_));
            if !terminal || !present || own_wait {
                baseline = bytes.clone();
                let _ = out.send(&reply(seq, ReplyBody::Item(state)));
                sent = true;
                if terminal {
                    return;
                }
            }
        }
        if !present {
            if let Some(state) = inbox.result(&item) {
                if !sent {
                    let _ = out.send(&reply(seq, ReplyBody::Item(state)));
                }
                return;
            }
            if !running {
                let state = waiting_state(&inbox, &item, &request);
                let _ = out.send(&reply(seq, ReplyBody::Item(state)));
                return;
            }
        } else if !running {
            let state = waiting_state(&inbox, &item, &request);
            let _ = out.send(&reply(seq, ReplyBody::Item(state)));
            return;
        }
        thread::sleep(POLL);
    }
}

enum Frame {
    Message(Vec<u8>),
    Eof,
    TooLarge,
}

fn read_frame<R: Read>(input: &mut R) -> io::Result<Frame> {
    let mut header = [0u8; 4];
    let mut got = 0;
    while got < header.len() {
        match input.read(&mut header[got..]) {
            Ok(0) => return Ok(Frame::Eof),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_ne_bytes(header) as usize;
    if len > MAX_MESSAGE {
        return Ok(Frame::TooLarge);
    }
    let mut buf = vec![0u8; len];
    let mut got = 0;
    while got < len {
        match input.read(&mut buf[got..]) {
            Ok(0) => return Ok(Frame::Eof),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(Frame::Message(buf))
}

struct Out<W: Write> {
    writer: Mutex<W>,
}

impl<W: Write> Out<W> {
    fn new(writer: W) -> Self {
        Out { writer: Mutex::new(writer) }
    }

    /// Every write to stdout goes through here.
    fn send(&self, reply: &Reply) -> io::Result<()> {
        let body = serde_json::to_vec(reply).map_err(io::Error::other)?;
        let len =
            u32::try_from(body.len()).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "reply too large"))?;
        let mut writer = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        writer.write_all(&len.to_ne_bytes())?;
        writer.write_all(&body)?;
        writer.flush()
    }
}

fn reply(re: u32, body: ReplyBody) -> Reply {
    Reply { re, body }
}

#[derive(Debug)]
struct Failure {
    code: ErrorCode,
    message: String,
}

impl Failure {
    fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Failure { code, message: message.into() }
    }

    fn bad(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadMessage, message)
    }

    fn too_large(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::TooLarge, message)
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

fn failure_body(failure: Failure) -> ReplyBody {
    ReplyBody::Error { code: failure.code, message: failure.message }
}

struct Upload {
    dir: PathBuf,
    next_n: u32,
    bytes: u64,
    header: bool,
}

struct Uploads {
    map: HashMap<String, Upload>,
    max_pdf: u64,
    max_piece: usize,
}

fn has_pdf_header(bytes: &[u8]) -> bool {
    let window = &bytes[..bytes.len().min(PDF_HEADER_WINDOW)];
    window.windows(PDF_MAGIC.len()).any(|w| w == PDF_MAGIC)
}

fn file_has_pdf_header(path: &Path, total: u64) -> io::Result<bool> {
    let mut file = std::fs::File::open(path)?;
    let mut window = vec![0u8; total.min(PDF_HEADER_WINDOW as u64) as usize];
    file.read_exact(&mut window)?;
    Ok(has_pdf_header(&window))
}

impl Uploads {
    fn new() -> Self {
        Uploads { map: HashMap::new(), max_pdf: MAX_PDF, max_piece: MAX_PIECE }
    }

    fn piece(&mut self, inbox: &Inbox, item: &str, n: u32, data: &str) -> Result<(), Failure> {
        if !inbox::is_item_id(item) {
            return Err(Failure::bad("Invalid item id."));
        }
        if n == 0 {
            self.discard(item);
            let decoded = self.decode_piece(data)?;
            if decoded.is_empty() {
                return Err(Failure::new(ErrorCode::NotAPdf, "This is not a PDF."));
            }
            let header = has_pdf_header(&decoded);
            if !header && decoded.len() >= PDF_HEADER_WINDOW {
                return Err(Failure::new(ErrorCode::NotAPdf, "This is not a PDF."));
            }
            let dir = inbox.stage().map_err(|e| {
                tracing::warn!(error = %e, "browser helper: could not stage");
                Failure::internal("Could not save the PDF.")
            })?;
            if let Err(e) = std::fs::write(dir.join("paper.pdf"), &decoded) {
                let _ = tw_core::fsutil::remove_dir_all(&dir);
                tracing::warn!(error = %e, "browser helper: could not write piece");
                return Err(Failure::internal("Could not save the PDF."));
            }
            let bytes = decoded.len() as u64;
            self.map.insert(item.to_string(), Upload { dir, next_n: 1, bytes, header });
            return Ok(());
        }
        let (expected, current_bytes) =
            self.map.get(item).map(|u| (u.next_n, u.bytes)).ok_or_else(|| Failure::bad("PDF piece out of order."))?;
        if n != expected {
            return Err(Failure::bad("PDF piece out of order."));
        }
        let decoded = self.decode_piece(data)?;
        let total = current_bytes.saturating_add(decoded.len() as u64);
        if total > self.max_pdf {
            self.discard(item);
            return Err(Failure::too_large("PDF is too large."));
        }
        let dir = self.map.get(item).map(|u| u.dir.clone()).expect("upload exists");
        let mut file = std::fs::OpenOptions::new().append(true).open(dir.join("paper.pdf")).map_err(|e| {
            tracing::warn!(error = %e, "browser helper: could not open piece");
            Failure::internal("Could not save the PDF.")
        })?;
        if let Err(e) = file.write_all(&decoded) {
            self.discard(item);
            tracing::warn!(error = %e, "browser helper: could not append piece");
            return Err(Failure::internal("Could not save the PDF."));
        }
        drop(file);
        let mut header = self.map.get(item).is_some_and(|u| u.header);
        if !header {
            let found = file_has_pdf_header(&dir.join("paper.pdf"), total).map_err(|e| {
                self.discard(item);
                tracing::warn!(error = %e, "browser helper: could not check PDF header");
                Failure::internal("Could not save the PDF.")
            })?;
            if found {
                header = true;
            } else if total >= PDF_HEADER_WINDOW as u64 {
                self.discard(item);
                return Err(Failure::new(ErrorCode::NotAPdf, "This is not a PDF."));
            }
        }
        if let Some(upload) = self.map.get_mut(item) {
            upload.next_n = expected.checked_add(1).ok_or_else(|| Failure::bad("Too many PDF pieces."))?;
            upload.bytes = total;
            upload.header = header;
        }
        Ok(())
    }

    fn decode_piece(&self, data: &str) -> Result<Vec<u8>, Failure> {
        let max_b64 = self.max_piece.div_ceil(3) * 4;
        if data.len() > max_b64 {
            return Err(Failure::too_large("PDF piece is too large."));
        }
        let decoded =
            base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| Failure::bad("Invalid PDF piece."))?;
        if decoded.len() > self.max_piece {
            return Err(Failure::too_large("PDF piece is too large."));
        }
        Ok(decoded)
    }

    fn pdf_ready(&self, item: &str, bytes: u32) -> bool {
        bytes > 0
            && self.map.get(item).is_some_and(|u| u.header && u.bytes == bytes as u64 && u.bytes > 0 && u.next_n >= 1)
    }

    fn take(&mut self, item: &str) -> Option<Upload> {
        self.map.remove(item)
    }

    fn discard(&mut self, item: &str) -> Option<Upload> {
        let upload = self.map.remove(item);
        if let Some(upload) = &upload {
            let _ = tw_core::fsutil::remove_dir_all(&upload.dir);
        }
        upload
    }

    fn clear(&mut self) {
        for (_, upload) in self.map.drain() {
            let _ = tw_core::fsutil::remove_dir_all(&upload.dir);
        }
    }
}

impl Drop for Uploads {
    fn drop(&mut self) {
        self.clear();
    }
}

fn validate_save(save: &mut SaveRequest, uploads: &Uploads) -> Result<(), Failure> {
    if !inbox::is_item_id(&save.item) {
        return Err(Failure::bad("Invalid item id."));
    }
    check_opt("Project id", &save.project, MAX_PROJECT)?;
    check_opt("Pasted text", &save.pasted, MAX_PASTED)?;
    sanitize_page(save);
    if let Some(pdf) = &save.pdf {
        if pdf.bytes as u64 > MAX_PDF {
            return Err(Failure::too_large("PDF is too large."));
        }
        if !uploads.pdf_ready(&save.item, pdf.bytes) {
            return Err(Failure::bad("PDF pieces are missing or incomplete."));
        }
    }
    Ok(())
}

fn check_str(field: &str, value: &str, max: usize) -> Result<(), Failure> {
    if value.len() > max { Err(Failure::bad(format!("{field} is too long."))) } else { Ok(()) }
}

fn check_opt(field: &str, value: &Option<String>, max: usize) -> Result<(), Failure> {
    match value {
        Some(value) => check_str(field, value, max),
        None => Ok(()),
    }
}

/// Page content is hostile input from a website: cut it to the storage limits instead
/// of refusing the whole save because a title, abstract or author list is too long.
fn sanitize_page(save: &mut SaveRequest) {
    if let Some(page) = &mut save.page {
        page.url = clip(&page.url, MAX_URL);
        if let Some(title) = &mut page.title {
            *title = clip(title, MAX_TITLE);
        }
        page.authors.truncate(MAX_AUTHORS);
        for author in &mut page.authors {
            *author = clip(author, MAX_AUTHOR);
        }
        if let Some(doi) = &mut page.doi {
            *doi = clip(doi, MAX_DOI);
        }
        if let Some(arxiv) = &mut page.arxiv {
            *arxiv = clip(arxiv, MAX_ARXIV);
        }
        if let Some(venue) = &mut page.venue {
            *venue = clip(venue, MAX_VENUE);
        }
    }
    if let Some(pdf) = &mut save.pdf {
        if let Some(file_name) = &mut pdf.file_name {
            *file_name = clip(file_name, MAX_FILE_NAME);
        }
        if let Some(source_url) = &mut pdf.source_url {
            *source_url = clip(source_url, MAX_SOURCE_URL);
        }
    }
}

fn clip(value: &str, max: usize) -> String {
    if value.len() <= max {
        return value.to_string();
    }
    let mut end = max;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids;
    use crate::inbox::AppFacts;
    use crate::protocol::{BrowserId, PagePaper, PagePdf, PanelProject};
    use std::io::Cursor;
    use std::sync::mpsc::{self, Receiver};
    use std::time::Instant;

    fn caller() -> String {
        ids::origin(ids::EXTENSION_ID)
    }

    fn host_for(data: &Path) -> Host {
        Host::new(data, "0.10.0", "0.10.1", vec![ids::EXTENSION_ID.to_string()])
    }

    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Sink {
        fn take(&self) -> Vec<u8> {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }

    fn frame_request(request: &Request) -> Vec<u8> {
        let body = serde_json::to_vec(request).unwrap();
        let mut out = (body.len() as u32).to_ne_bytes().to_vec();
        out.extend_from_slice(&body);
        out
    }

    fn frame_bytes(body: &[u8]) -> Vec<u8> {
        let mut out = (body.len() as u32).to_ne_bytes().to_vec();
        out.extend_from_slice(body);
        out
    }

    fn parse_replies(bytes: &[u8]) -> Vec<Reply> {
        let mut cursor = Cursor::new(bytes);
        let mut replies = Vec::new();
        loop {
            let mut header = [0u8; 4];
            if cursor.read_exact(&mut header).is_err() {
                break;
            }
            let len = u32::from_ne_bytes(header) as usize;
            let mut body = vec![0u8; len];
            cursor.read_exact(&mut body).unwrap();
            replies.push(serde_json::from_slice(&body).unwrap());
        }
        replies
    }

    fn hello(seq: u32) -> Request {
        hello_for(seq, BrowserId::Chrome, "1.0.0")
    }

    fn hello_for(seq: u32, browser: BrowserId, version: &str) -> Request {
        Request {
            protocol: PROTOCOL,
            seq,
            body: RequestBody::Hello { browser: Some(browser), extension_version: version.into() },
        }
    }

    fn save_request(item: &str) -> SaveRequest {
        SaveRequest { item: item.into(), project: None, page: None, pasted: Some("10.1/x".into()), pdf: None }
    }

    fn save(seq: u32, item: &str) -> Request {
        Request { protocol: PROTOCOL, seq, body: RequestBody::Save(Box::new(save_request(item))) }
    }

    fn item_id() -> String {
        ulid::Ulid::new().to_string()
    }

    fn serve_bytes(data: &Path, caller: &str, input: Vec<u8>) -> (Vec<Reply>, io::Result<()>) {
        serve_bytes_with(data, host_for(data), caller, input)
    }

    fn serve_bytes_with(data: &Path, host: Host, caller: &str, input: Vec<u8>) -> (Vec<Reply>, io::Result<()>) {
        let sink = Sink::default();
        let result = serve(caller, Cursor::new(input), sink.clone(), host);
        let _ = data;
        (parse_replies(&sink.take()), result)
    }

    fn encode_b64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            out.push(TABLE[(b[0] >> 2) as usize] as char);
            out.push(TABLE[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
            out.push(if chunk.len() > 1 { TABLE[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
            out.push(if chunk.len() > 2 { TABLE[(b[2] & 63) as usize] as char } else { '=' });
        }
        out
    }

    fn piece(seq: u32, item: &str, n: u32, bytes: &[u8]) -> Request {
        Request { protocol: PROTOCOL, seq, body: RequestBody::Piece { item: item.into(), n, data: encode_b64(bytes) } }
    }

    fn save_with_pdf(seq: u32, item: &str, bytes: u32) -> Request {
        let mut req = save_request(item);
        req.pdf = Some(PagePdf { file_name: Some("paper.pdf".into()), source_url: None, bytes });
        Request { protocol: PROTOCOL, seq, body: RequestBody::Save(Box::new(req)) }
    }

    fn error_code(reply: &Reply) -> Option<ErrorCode> {
        match &reply.body {
            ReplyBody::Error { code, .. } => Some(*code),
            _ => None,
        }
    }

    fn item_phase(reply: &Reply) -> Option<Phase> {
        match &reply.body {
            ReplyBody::Item(state) => Some(state.phase),
            _ => None,
        }
    }

    fn item_state(reply: &Reply) -> Option<&ItemState> {
        match &reply.body {
            ReplyBody::Item(state) => Some(state),
            _ => None,
        }
    }

    struct Client {
        writer: std::io::PipeWriter,
        replies: Receiver<Reply>,
        thread: JoinHandle<io::Result<()>>,
    }

    impl Client {
        fn spawn(data: &Path, host: Host, caller: &str) -> Self {
            let (reader, writer) = std::io::pipe().unwrap();
            let (reply_reader, reply_writer) = std::io::pipe().unwrap();
            let caller = caller.to_string();
            let thread = thread::spawn(move || serve(&caller, reader, reply_writer, host));
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let mut reader = reply_reader;
                loop {
                    let mut header = [0u8; 4];
                    if reader.read_exact(&mut header).is_err() {
                        break;
                    }
                    let len = u32::from_ne_bytes(header) as usize;
                    let mut body = vec![0u8; len];
                    if reader.read_exact(&mut body).is_err() {
                        break;
                    }
                    if let Ok(reply) = serde_json::from_slice::<Reply>(&body)
                        && tx.send(reply).is_err()
                    {
                        break;
                    }
                }
            });
            let _ = data;
            Client { writer, replies: rx, thread }
        }

        fn send(&mut self, request: &Request) {
            self.writer.write_all(&frame_request(request)).unwrap();
            self.writer.flush().unwrap();
        }

        fn next(&self, timeout: Duration) -> Option<Reply> {
            self.replies.recv_timeout(timeout).ok()
        }

        fn expect(&self, timeout: Duration) -> Reply {
            self.replies.recv_timeout(timeout).expect("reply in time")
        }

        fn close(self) -> io::Result<()> {
            drop(self.writer);
            self.thread.join().unwrap()
        }
    }

    fn staging_is_empty(data: &Path) -> bool {
        std::fs::read_dir(data.join("browser").join("staging")).into_iter().flatten().flatten().next().is_none()
    }

    fn tree_entries(root: &Path) -> Vec<PathBuf> {
        fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                out.push(path.strip_prefix(root).unwrap().to_path_buf());
                if path.is_dir() {
                    walk(root, &path, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out.sort();
        out
    }

    #[test]
    fn caller_ids_are_exact_and_valid() {
        assert_eq!(caller_id(&ids::origin(ids::EXTENSION_ID)), Some(ids::EXTENSION_ID));
        assert!(accepts(&ids::origin(ids::EXTENSION_ID), &[ids::EXTENSION_ID.to_string()]));
        assert_eq!(caller_id("chrome-extension://abc/"), None);
        assert_eq!(caller_id(&format!("chrome-extension://{}/extra", ids::EXTENSION_ID)), None);
        assert_eq!(caller_id(&format!("chrome-extension://{}/", ids::EXTENSION_ID.to_uppercase())), None);
        assert!(!accepts(&ids::origin("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), &[ids::EXTENSION_ID.to_string()]));
        let search = "cipmemdmclkdgkcbkppgjeikdplhikik".to_string();
        assert!(accepts(&ids::origin(&search), &[ids::EXTENSION_ID.to_string(), search]));
    }

    #[test]
    fn unknown_caller_is_refused_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let sink = Sink::default();
        let result = serve(
            &ids::origin("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            Cursor::new(frame_request(&hello(1))),
            sink.clone(),
            host_for(dir.path()),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert!(sink.take().is_empty());
        assert!(tree_entries(dir.path()).is_empty(), "nothing may be written for an unknown caller");
    }

    #[test]
    fn broken_json_answers_bad_message_and_loop_continues() {
        let dir = tempfile::tempdir().unwrap();
        let mut input = frame_bytes(b"{not json");
        input.extend(frame_bytes(br#"{"protocol":1,"seq":7,"body":{"type":"nope"}}"#));
        input.extend(frame_request(&hello(9)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(replies.len(), 3);
        assert_eq!(replies[0].re, 0);
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::BadMessage));
        assert_eq!(replies[1].re, 7);
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));
        assert_eq!(replies[2].re, 9);
        assert!(matches!(replies[2].body, ReplyBody::Hello(_)));
    }

    #[test]
    fn wrong_protocol_gets_wrong_version() {
        let dir = tempfile::tempdir().unwrap();
        let mut req = hello(3);
        req.protocol = 2;
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&req));
        result.unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].re, 3);
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::WrongVersion));
        assert!(matches!(&replies[0].body, ReplyBody::Error { message, .. } if message.contains("Restart")));
    }

    #[test]
    fn another_protocol_is_wrong_version_even_when_the_body_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let mut input = frame_bytes(br#"{"protocol":2,"seq":4,"body":{"type":"future-thing"}}"#);
        input.extend(frame_bytes(br#"{"protocol":0,"seq":5}"#));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(replies.len(), 2);
        assert_eq!(replies[0].re, 4);
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::WrongVersion));
        assert_eq!(replies[1].re, 5);
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::WrongVersion));
    }

    #[test]
    fn message_size_limit_ends_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let mut input = ((MAX_MESSAGE + 1) as u32).to_ne_bytes().to_vec();
        input.extend_from_slice(b"x");
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(replies.is_empty());
        assert!(tree_entries(dir.path()).is_empty());

        // A partial frame at EOF also ends cleanly.
        let (replies, result) = serve_bytes(dir.path(), &caller(), vec![2, 0, 0, 0, 123]);
        result.unwrap();
        assert!(replies.is_empty());

        // A partial header at EOF ends cleanly too.
        let (replies, result) = serve_bytes(dir.path(), &caller(), vec![2, 0]);
        result.unwrap();
        assert!(replies.is_empty());
    }

    #[test]
    fn hello_writes_seen_and_answers_state_versions_and_lock() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let project = PanelProject { id: "p1".into(), title: "Thesis".into() };
        inbox.write_facts(&AppFacts { projects: vec![project.clone()], project: Some("p1".into()) }).unwrap();
        let (replies, result) =
            serve_bytes(dir.path(), &caller(), frame_request(&hello_for(1, BrowserId::Search, "2.0.0")));
        result.unwrap();
        let ReplyBody::Hello(hello_reply) = &replies[0].body else { panic!() };
        assert_eq!(hello_reply.protocol, PROTOCOL);
        assert_eq!(hello_reply.app_version, "0.10.0");
        assert_eq!(hello_reply.extension_version, "0.10.1");
        assert!(!hello_reply.app_running);
        assert_eq!(hello_reply.projects, vec![project]);
        assert_eq!(hello_reply.project.as_deref(), Some("p1"));
        let seen = inbox.seen(BrowserId::Search).unwrap();
        assert_eq!(seen.extension_version, "2.0.0");
        let held = inbox.hold().unwrap();
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&hello(2)));
        result.unwrap();
        let ReplyBody::Hello(hello_reply) = &replies[0].body else { panic!() };
        assert!(hello_reply.app_running);
        drop(held);
    }

    #[test]
    fn extension_version_reads_the_manifest_else_app_version() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(extension_version(dir.path(), "0.10.0"), "0.10.0");
        let base = dir.path().join("browser").join("extension");
        std::fs::create_dir_all(base.join("Paper Writer for Chrome")).unwrap();
        std::fs::write(base.join("Paper Writer for Chrome").join("manifest.json"), b"{not json").unwrap();
        assert_eq!(extension_version(dir.path(), "0.10.0"), "0.10.0");
        std::fs::create_dir_all(base.join("Paper Writer for Edge")).unwrap();
        std::fs::write(base.join("Paper Writer for Edge").join("manifest.json"), br#"{"version":"1.2.3"}"#).unwrap();
        assert_eq!(extension_version(dir.path(), "0.10.0"), "1.2.3");
        std::fs::create_dir_all(base.join("Paper Writer for Search")).unwrap();
        std::fs::write(base.join("Paper Writer for Search").join("manifest.json"), br#"{"version":"4.5.6"}"#).unwrap();
        assert_eq!(extension_version(dir.path(), "0.10.0"), "1.2.3");
        // An unrelated folder is ignored.
        std::fs::create_dir_all(base.join("Other")).unwrap();
        std::fs::write(base.join("Other").join("manifest.json"), br#"{"version":"9.9.9"}"#).unwrap();
        assert_eq!(extension_version(dir.path(), "0.10.0"), "1.2.3");
    }

    #[test]
    fn hello_uses_the_extension_version_of_the_named_browser() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("browser").join("extension");
        for (name, version) in [
            ("Paper Writer for Chrome", "1.0.0"),
            ("Paper Writer for Edge", "2.0.0"),
            ("Paper Writer for Search", "3.0.0"),
        ] {
            std::fs::create_dir_all(base.join(name)).unwrap();
            std::fs::write(base.join(name).join("manifest.json"), format!(r#"{{"version":"{version}"}}"#)).unwrap();
        }
        let mut input = frame_request(&hello_for(1, BrowserId::Chrome, "9.0.0"));
        input.extend(frame_request(&hello_for(2, BrowserId::Edge, "9.0.0")));
        input.extend(frame_request(&hello_for(3, BrowserId::Search, "9.0.0")));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 4,
            body: RequestBody::Hello { browser: None, extension_version: "9.0.0".into() },
        }));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        let versions: Vec<&str> = replies
            .iter()
            .map(|r| match &r.body {
                ReplyBody::Hello(hello) => hello.extension_version.as_str(),
                _ => panic!("hello reply: {r:?}"),
            })
            .collect();
        assert_eq!(versions, vec!["1.0.0", "2.0.0", "3.0.0", "0.10.1"]);

        // A named browser whose folder is missing falls back to the host's version.
        std::fs::remove_dir_all(base.join("Paper Writer for Edge")).unwrap();
        let (replies, result) =
            serve_bytes(dir.path(), &caller(), frame_request(&hello_for(1, BrowserId::Edge, "9.0.0")));
        result.unwrap();
        let ReplyBody::Hello(hello) = &replies[0].body else { panic!() };
        assert_eq!(hello.extension_version, "0.10.1");
    }

    #[test]
    fn limits_reject_hostile_messages_and_change_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let item = item_id();
        let long = |n: usize| "x".repeat(n);
        let mut requests = Vec::new();
        let mut push_save = |seq: u32, change: &dyn Fn(&mut SaveRequest)| {
            let mut save = save_request(&item);
            change(&mut save);
            requests.push(Request { protocol: PROTOCOL, seq, body: RequestBody::Save(Box::new(save)) });
        };
        push_save(1, &|s| s.item = "../evil".into());
        push_save(2, &|s| s.project = Some(long(MAX_PROJECT + 1)));
        push_save(3, &|s| s.pasted = Some(long(MAX_PASTED + 1)));
        push_save(4, &|s| {
            s.pdf = Some(PagePdf { file_name: None, source_url: None, bytes: 1 });
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 5,
            body: RequestBody::Hello { browser: Some(BrowserId::Chrome), extension_version: long(MAX_VERSION + 1) },
        });
        requests.push(Request { protocol: PROTOCOL, seq: 6, body: RequestBody::Status { item: "../evil".into() } });
        requests.push(Request { protocol: PROTOCOL, seq: 7, body: RequestBody::Undo { item: "short".into() } });
        requests.push(Request { protocol: PROTOCOL, seq: 8, body: RequestBody::Show { item: Some("../evil".into()) } });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 9,
            body: RequestBody::Move { item: item.clone(), project: long(MAX_PROJECT + 1) },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 10,
            body: RequestBody::Move { item: "../evil".into(), project: "p".into() },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 11,
            body: RequestBody::Piece { item: "../evil".into(), n: 0, data: encode_b64(b"%PDF-") },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 12,
            body: RequestBody::Piece { item: item.clone(), n: 1, data: encode_b64(b"%PDF-") },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 13,
            body: RequestBody::Piece { item: item.clone(), n: 0, data: "!!!!".into() },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 14,
            body: RequestBody::Piece { item: item.clone(), n: 0, data: encode_b64(&vec![b'x'; PDF_HEADER_WINDOW]) },
        });
        requests.push(Request {
            protocol: PROTOCOL,
            seq: 15,
            body: RequestBody::Piece { item: item.clone(), n: 0, data: "A".repeat((MAX_PIECE.div_ceil(3) * 4) + 4) },
        });
        requests.push(Request { protocol: PROTOCOL, seq: 16, body: RequestBody::Status { item: item.clone() } });

        let input: Vec<u8> = requests.iter().flat_map(frame_request).collect();
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(replies.len(), requests.len());
        for reply in &replies[0..13] {
            assert_eq!(error_code(reply), Some(ErrorCode::BadMessage), "bad field at seq {}", reply.re);
        }
        for reply in &replies[13..] {
            let expected = match reply.re {
                14 => ErrorCode::NotAPdf,
                15 => ErrorCode::TooLarge,
                16 => ErrorCode::UnknownItem,
                _ => panic!("unexpected seq {}", reply.re),
            };
            assert_eq!(error_code(reply), Some(expected), "seq {}", reply.re);
        }
        assert!(tree_entries(dir.path()).is_empty(), "nothing written: {:?}", tree_entries(dir.path()));
    }

    #[test]
    fn long_page_fields_and_many_authors_are_cut_not_refused() {
        let dir = tempfile::tempdir().unwrap();
        let long = |n: usize| "x".repeat(n);
        let item = item_id();
        let mut save = save_request(&item);
        let title = "é".repeat(MAX_TITLE);
        save.page = Some(PagePaper {
            url: format!("https://example.org/{}", long(MAX_URL + 20)),
            title: Some(title.clone()),
            authors: vec![long(MAX_AUTHOR + 50); MAX_AUTHORS + 7],
            year: Some(2026),
            doi: Some(long(MAX_DOI + 10)),
            arxiv: Some(long(MAX_ARXIV + 10)),
            venue: Some(long(MAX_VENUE + 10)),
        });
        let request = Request { protocol: PROTOCOL, seq: 1, body: RequestBody::Save(Box::new(save)) };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&request));
        result.unwrap();
        assert_eq!(item_phase(&replies[0]), Some(Phase::Waiting), "{replies:?}");
        let inbox = Inbox::new(dir.path());
        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 1);
        let InboxRequest::Save(saved) = &waiting[0].request else { panic!("save request") };
        assert_eq!(saved.item, item);
        let page = saved.page.as_ref().unwrap();
        assert_eq!(page.url.len(), MAX_URL);
        assert!(page.title.as_ref().unwrap().len() <= MAX_TITLE, "title cut at a char boundary");
        assert!(page.title.as_ref().unwrap().chars().all(|c| c == 'é'));
        assert_eq!(page.authors.len(), MAX_AUTHORS, "authors cut, not refused");
        assert!(page.authors.iter().all(|a| a.len() <= MAX_AUTHOR));
        assert_eq!(page.doi.as_ref().unwrap().len(), MAX_DOI);
        assert_eq!(page.arxiv.as_ref().unwrap().len(), MAX_ARXIV);
        assert_eq!(page.venue.as_ref().unwrap().len(), MAX_VENUE);

        // A long abstract in pasted BibTeX fits too (above the old 64 KB limit).
        let bib_item = item_id();
        let abstract_text = "a".repeat(100_000);
        let mut save = save_request(&bib_item);
        save.pasted = Some(format!("@article{{big, title={{A Paper}}, abstract={{{abstract_text}}}}}"));
        let request = Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Save(Box::new(save)) };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&request));
        result.unwrap();
        assert_eq!(item_phase(&replies[0]), Some(Phase::Waiting), "{replies:?}");
        let waiting = inbox.waiting();
        let found = waiting.iter().find(|w| w.request.item() == Some(bib_item.as_str())).unwrap();
        let InboxRequest::Save(saved) = &found.request else { panic!("save request") };
        assert!(saved.pasted.as_ref().unwrap().len() > 80_000, "long abstract kept");

        // PDF display name and address are cut to their limits.
        let pdf_item = item_id();
        let mut input = frame_request(&piece(1, &pdf_item, 0, b"%PDF-1"));
        let pdf = PagePdf {
            file_name: Some(long(MAX_FILE_NAME + 40)),
            source_url: Some(format!("https://example.org/{}", long(MAX_SOURCE_URL))),
            bytes: 6,
        };
        let save = SaveRequest { item: pdf_item.clone(), project: None, page: None, pasted: None, pdf: Some(pdf) };
        input.extend(frame_request(&Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Save(Box::new(save)) }));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(item_phase(&replies[1]), Some(Phase::Waiting), "{replies:?}");
        let waiting = inbox.waiting();
        let found = waiting.iter().find(|w| w.request.item() == Some(pdf_item.as_str())).unwrap();
        let InboxRequest::Save(saved) = &found.request else { panic!("save request") };
        let pdf = saved.pdf.as_ref().unwrap();
        assert_eq!(pdf.file_name.as_ref().unwrap().len(), MAX_FILE_NAME);
        assert_eq!(pdf.source_url.as_ref().unwrap().len(), MAX_SOURCE_URL);
    }

    #[test]
    fn hostile_messages_touch_nothing_outside_staging_and_clean_it() {
        let dir = tempfile::tempdir().unwrap();
        let upload_item = item_id();
        let other_item = item_id();
        let mut input = Vec::new();
        input.extend(frame_request(&piece(1, &upload_item, 0, b"%PDF-1.4")));
        input.extend(frame_request(&piece(2, "../evil", 0, b"%PDF-1.4")));
        let mut big = save_request(&item_id());
        big.pasted = Some("x".repeat(MAX_PASTED + 1));
        input.extend(frame_request(&Request { protocol: PROTOCOL, seq: 3, body: RequestBody::Save(Box::new(big)) }));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 4,
            body: RequestBody::Hello {
                browser: Some(BrowserId::Chrome),
                extension_version: "x".repeat(MAX_VERSION + 1),
            },
        }));
        input.extend(frame_request(&piece(5, &other_item, 0, &vec![b'x'; PDF_HEADER_WINDOW])));
        input.extend(frame_request(&piece(6, &other_item, 1, b"tail")));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));
        assert_eq!(error_code(&replies[2]), Some(ErrorCode::BadMessage));
        assert_eq!(error_code(&replies[3]), Some(ErrorCode::BadMessage));
        assert_eq!(error_code(&replies[4]), Some(ErrorCode::NotAPdf));
        assert_eq!(error_code(&replies[5]), Some(ErrorCode::BadMessage));
        for entry in tree_entries(dir.path()) {
            assert!(
                entry == Path::new("browser") || entry.starts_with("browser/staging"),
                "outside staging: {entry:?}"
            );
        }
        assert!(staging_is_empty(dir.path()), "staging is cleaned at close");
        assert!(!dir.path().join("evil").exists() && !dir.path().join("browser").join("evil").exists());
    }

    #[test]
    fn max_pdf_is_200mb_and_overflow_clears_staging() {
        assert_eq!(MAX_PDF, 200 * 1024 * 1024);
        assert_eq!(MAX_PIECE, 256 * 1024);
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let mut uploads = Uploads::new();
        uploads.max_pdf = 8;
        uploads.piece(&inbox, &item, 0, &encode_b64(b"%PDF-123")).unwrap();
        assert!(!staging_is_empty(dir.path()));
        let failure = uploads.piece(&inbox, &item, 1, &encode_b64(b"4")).unwrap_err();
        assert_eq!(failure.code, ErrorCode::TooLarge);
        assert!(uploads.map.is_empty());
        assert!(staging_is_empty(dir.path()), "overflowed PDF is deleted");
    }

    #[test]
    fn pieces_start_over_and_save_hands_the_pdf_over() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let mut input = Vec::new();
        input.extend(frame_request(&piece(1, &item, 0, b"%PDF-old")));
        input.extend(frame_request(&piece(2, &item, 1, b"-tail")));
        input.extend(frame_request(&piece(3, &item, 0, b"%PDF-new")));
        input.extend(frame_request(&piece(4, &item, 1, b"-tail")));
        input.extend(frame_request(&save_with_pdf(5, &item, 13)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert!(matches!(replies[1].body, ReplyBody::Ok));
        assert!(matches!(replies[2].body, ReplyBody::Ok));
        assert!(matches!(replies[3].body, ReplyBody::Ok));
        assert_eq!(item_phase(&replies[4]), Some(Phase::Waiting));
        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 1);
        let pdf = waiting[0].pdf.as_ref().unwrap();
        assert_eq!(std::fs::read(pdf).unwrap(), b"%PDF-new-tail");
        assert!(staging_is_empty(dir.path()), "submitted PDF leaves staging");
    }

    #[test]
    fn piece_order_pdf_check_and_unfinished_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let item = item_id();
        let mut input = Vec::new();
        input.extend(frame_request(&piece(1, &item, 0, b"%PDF-1")));
        input.extend(frame_request(&piece(2, &item, 2, b"x")));
        input.extend(frame_request(&piece(3, &item, 1, b"x")));
        // A save with a wrong byte count is refused and leaves the request out of the inbox.
        input.extend(frame_request(&save_with_pdf(4, &item, 999)));
        // A save without a PDF drops the unfinished upload.
        input.extend(frame_request(&save(5, &item)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));
        assert!(matches!(replies[2].body, ReplyBody::Ok));
        assert_eq!(error_code(&replies[3]), Some(ErrorCode::BadMessage));
        assert_eq!(item_phase(&replies[4]), Some(Phase::Waiting));
        let waiting = Inbox::new(dir.path()).waiting();
        assert_eq!(waiting.len(), 1);
        assert!(waiting[0].pdf.is_none());
        assert!(staging_is_empty(dir.path()));

        // Closing stdin while a PDF is unfinished deletes it.
        let mut input = Vec::new();
        input.extend(frame_request(&piece(1, &item, 0, b"%PDF-1")));
        input.extend(frame_request(&piece(2, &item, 1, b"234")));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(replies.len(), 2);
        assert!(staging_is_empty(dir.path()), "unfinished PDF is deleted on close");
    }

    #[test]
    fn pdf_header_is_accepted_in_the_first_1024_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());

        // Leading bytes before %PDF- work.
        let item = item_id();
        let pdf = b"junk-before-%PDF-1.4";
        let mut input = frame_request(&piece(1, &item, 0, pdf));
        input.extend(frame_request(&save_with_pdf(2, &item, pdf.len() as u32)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(item_phase(&replies[1]), Some(Phase::Waiting));
        assert_eq!(std::fs::read(inbox.waiting()[0].pdf.as_ref().unwrap()).unwrap(), pdf);

        // Header split across pieces within the first 1024 bytes.
        let item2 = item_id();
        let first = vec![b'a'; 1000];
        let second = b"%PDF-1.7";
        let mut input = frame_request(&piece(1, &item2, 0, &first));
        input.extend(frame_request(&piece(2, &item2, 1, second)));
        input.extend(frame_request(&save_with_pdf(3, &item2, (first.len() + second.len()) as u32)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert!(matches!(replies[1].body, ReplyBody::Ok));
        assert_eq!(item_phase(&replies[2]), Some(Phase::Waiting));

        // Header after the window is not accepted.
        let item3 = item_id();
        let mut beyond = vec![b'a'; PDF_HEADER_WINDOW];
        beyond.extend_from_slice(b"%PDF-1.4");
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&piece(1, &item3, 0, &beyond)));
        result.unwrap();
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::NotAPdf));
        assert!(staging_is_empty(dir.path()));

        // No header within the first 1024 bytes across pieces: rejected when the window is full.
        let item4 = item_id();
        let mut input = frame_request(&piece(1, &item4, 0, &vec![b'a'; 500]));
        input.extend(frame_request(&piece(2, &item4, 1, &vec![b'b'; 524])));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::NotAPdf));
        assert!(staging_is_empty(dir.path()));

        // A short non-PDF is not ready to save.
        let item5 = item_id();
        let mut input = frame_request(&piece(1, &item5, 0, b"short"));
        input.extend(frame_request(&save_with_pdf(2, &item5, 5)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));

        // Empty piece 0 and empty PDF are refused.
        let item6 = item_id();
        let mut input = frame_request(&piece(1, &item6, 0, b""));
        input.extend(frame_request(&save_with_pdf(2, &item6, 0)));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::NotAPdf));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));
        assert!(staging_is_empty(dir.path()));
    }

    #[test]
    fn base64_pieces_are_strict_standard() {
        let dir = tempfile::tempdir().unwrap();
        let item = item_id();
        let valid = encode_b64(b"%PDF-1.4");
        let mut input = frame_request(&Request {
            protocol: PROTOCOL,
            seq: 1,
            body: RequestBody::Piece { item: item.clone(), n: 0, data: format!("{valid}\n") },
        });
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 2,
            body: RequestBody::Piece { item: item.clone(), n: 0, data: "JVBERi0xLjQ_".into() },
        }));
        input.extend(frame_request(&piece(3, &item, 0, b"%PDF-1.4")));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::BadMessage));
        assert_eq!(error_code(&replies[1]), Some(ErrorCode::BadMessage));
        assert!(matches!(replies[2].body, ReplyBody::Ok));
    }

    #[test]
    fn status_moves_and_undo_work_without_an_app() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let mut input = Vec::new();
        input.extend(frame_request(&piece(1, &item, 0, b"%PDF-1")));
        input.extend(frame_request(&save_with_pdf(2, &item, 6)));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 3,
            body: RequestBody::Status { item: item.clone() },
        }));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 4,
            body: RequestBody::Move { item: item.clone(), project: "proj".into() },
        }));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 5,
            body: RequestBody::Undo { item: item.clone() },
        }));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(item_phase(&replies[1]), Some(Phase::Waiting));
        assert_eq!(item_phase(&replies[2]), Some(Phase::Waiting), "status sees the pending save");
        assert_eq!(item_phase(&replies[3]), Some(Phase::Waiting));
        assert_eq!(item_phase(&replies[4]), Some(Phase::Waiting));
        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 3);
        assert!(waiting.iter().any(|w| matches!(&w.request, InboxRequest::Save(_))));
        assert!(waiting.iter().any(|w| matches!(
            &w.request,
            InboxRequest::Move { item: id, project } if id == &item && project == "proj"
        )));
        assert!(waiting.iter().any(|w| matches!(&w.request, InboxRequest::Undo { item: id } if id == &item)));

        // A result is returned by status; an item with no result and no request is unknown.
        let mut done = ItemState::new(&item, Phase::Done);
        done.title = Some("Attention".into());
        inbox.write_result(&done).unwrap();
        let (replies, result) = serve_bytes(
            dir.path(),
            &caller(),
            frame_request(&Request { protocol: PROTOCOL, seq: 6, body: RequestBody::Status { item: item.clone() } }),
        );
        result.unwrap();
        assert!(
            matches!(&replies[0].body, ReplyBody::Item(state) if state.phase == Phase::Done && state.title.as_deref() == Some("Attention"))
        );
    }

    #[test]
    fn status_ignores_an_older_result_while_a_request_waits() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        thread::sleep(Duration::from_millis(20));
        let mut input = frame_request(&save(1, &item));
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 2,
            body: RequestBody::Status { item: item.clone() },
        }));
        let (replies, result) = serve_bytes(dir.path(), &caller(), input);
        result.unwrap();
        assert_eq!(item_phase(&replies[0]), Some(Phase::Waiting));
        assert_eq!(item_phase(&replies[1]), Some(Phase::Waiting), "old done result is stale for the waiting save");
    }

    #[test]
    fn waiting_answers_carry_outcome_and_project() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let p1 = PanelProject { id: "p1".into(), title: "Thesis".into() };
        let p2 = PanelProject { id: "p2".into(), title: "Other".into() };
        inbox.write_facts(&AppFacts { projects: vec![p1.clone(), p2.clone()], project: Some("p1".into()) }).unwrap();

        // Save without a project uses the last opened one.
        let item = item_id();
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&save(1, &item)));
        result.unwrap();
        let state = item_state(&replies[0]).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.project, Some(p1.clone()));
        assert_eq!(state.outcome, None);

        // Save with a given project uses it.
        let item2 = item_id();
        let mut given = save_request(&item2);
        given.project = Some("p2".into());
        let request = Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Save(Box::new(given)) };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&request));
        result.unwrap();
        assert_eq!(item_state(&replies[0]).unwrap().project, Some(p2.clone()));

        // Move carries its project.
        let item3 = item_id();
        let request = Request {
            protocol: PROTOCOL,
            seq: 3,
            body: RequestBody::Move { item: item3.clone(), project: "p2".into() },
        };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&request));
        result.unwrap();
        assert_eq!(item_state(&replies[0]).unwrap().project, Some(p2.clone()));

        // Undo says undone.
        let item4 = item_id();
        let request = Request { protocol: PROTOCOL, seq: 4, body: RequestBody::Undo { item: item4.clone() } };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&request));
        result.unwrap();
        let state = item_state(&replies[0]).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.outcome, Some(Outcome::Undone));
        assert_eq!(state.project, None);

        // Status: the newest pending request of the item decides.
        thread::sleep(Duration::from_millis(20));
        let undo = Request { protocol: PROTOCOL, seq: 5, body: RequestBody::Undo { item: item.clone() } };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&undo));
        result.unwrap();
        assert_eq!(item_state(&replies[0]).unwrap().outcome, Some(Outcome::Undone));
        let status = Request { protocol: PROTOCOL, seq: 6, body: RequestBody::Status { item: item.clone() } };
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&status));
        result.unwrap();
        let state = item_state(&replies[0]).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.outcome, Some(Outcome::Undone));

        thread::sleep(Duration::from_millis(20));
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&save(7, &item)));
        result.unwrap();
        assert_eq!(item_state(&replies[0]).unwrap().outcome, None);
        let (replies, result) = serve_bytes(dir.path(), &caller(), frame_request(&status));
        result.unwrap();
        let state = item_state(&replies[0]).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.outcome, None);
        assert_eq!(state.project, Some(p1));
    }

    #[test]
    fn newer_request_gives_the_old_watcher_one_final_answer() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let project = PanelProject { id: "p1".into(), title: "Thesis".into() };
        inbox.write_facts(&AppFacts { projects: vec![project.clone()], project: Some("p1".into()) }).unwrap();
        let item = item_id();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(inbox.waiting().len(), 1);

        // The newer request replaces the watcher; seq 1 still gets one last answer.
        client.send(&save(2, &item));
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 1);
        let state = item_state(&reply).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.project, Some(project));

        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().len() < 2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        let requests = inbox.waiting();
        assert_eq!(requests.len(), 2);
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        inbox.finish(&requests[0].id).unwrap();
        inbox.finish(&requests[1].id).unwrap();
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 2);
        assert_eq!(item_phase(&reply), Some(Phase::Done));
        assert!(client.next(Duration::from_millis(250)).is_none(), "old seq answered exactly once");
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn cancelled_watcher_does_not_take_a_done_result_while_its_request_waits() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        assert!(client.next(Duration::from_millis(250)).is_none());
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        client.send(&save(2, &item));
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 1);
        assert_eq!(item_phase(&reply), Some(Phase::Waiting), "its own request still waits, so not Done");
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn watcher_does_not_take_another_requests_done_result_while_it_waits() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        let save_id = inbox.waiting()[0].id.clone();
        client.send(&Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Undo { item: item.clone() } });
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().len() < 2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        let undo_id = inbox.waiting().iter().find(|w| w.id != save_id).unwrap().id.clone();

        // The Save finishes while the Undo request still waits in the inbox.
        let mut added = ItemState::new(&item, Phase::Done);
        added.outcome = Some(Outcome::Added);
        inbox.write_result(&added).unwrap();
        inbox.finish(&save_id).unwrap();
        // The Undo replaced the Save's watcher: its last answer is "waiting", or already the result.
        let save_reply = client.expect(Duration::from_secs(2));
        assert_eq!(save_reply.re, 1);
        assert!(matches!(item_phase(&save_reply), Some(Phase::Done | Phase::Waiting)), "{save_reply:?}");
        assert!(
            client.next(Duration::from_millis(450)).is_none(),
            "the waiting Undo must not take the Save's done/added as its answer"
        );

        // Now Undo finishes and its request leaves the inbox: that answer is its own.
        let mut undone = ItemState::new(&item, Phase::Done);
        undone.outcome = Some(Outcome::Undone);
        inbox.write_result(&undone).unwrap();
        inbox.finish(&undo_id).unwrap();
        let undo_reply = client.expect(Duration::from_secs(2));
        assert_eq!(undo_reply.re, 2);
        assert_eq!(item_phase(&undo_reply), Some(Phase::Done));
        assert_eq!(item_state(&undo_reply).unwrap().outcome, Some(Outcome::Undone));
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn a_save_that_waits_offline_is_answered_while_it_stays_in_the_inbox() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        inbox.write_result(&ItemState::new(&item, Phase::Waiting)).unwrap();
        let answer = client.expect(Duration::from_secs(2));
        assert_eq!((answer.re, item_phase(&answer)), (1, Some(Phase::Waiting)));
        assert_eq!(inbox.waiting().len(), 1, "the app tries again when the network is back");
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn search_is_known_by_its_path_id_whatever_it_says() {
        let dir = tempfile::tempdir().unwrap();
        let id = "abcdefghijklmnopabcdefghijklmnop".to_string();
        let host = Host::new(dir.path(), "0.10.0", "0.10.0", vec![crate::ids::EXTENSION_ID.into(), id.clone()]);
        let mut client = Client::spawn(dir.path(), host, &crate::ids::origin(&id));
        client.send(&Request {
            protocol: PROTOCOL,
            seq: 1,
            body: RequestBody::Hello { browser: Some(BrowserId::Chrome), extension_version: "0.10.0".into() },
        });
        client.expect(Duration::from_secs(2));
        client.close().unwrap();
        let inbox = Inbox::new(dir.path());
        assert!(inbox.seen(BrowserId::Search).is_some());
        assert!(inbox.seen(BrowserId::Chrome).is_none());
    }

    #[test]
    fn stale_result_is_not_the_new_answer() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        assert!(client.next(Duration::from_millis(250)).is_none(), "the old done result must not be reported");
        let requests = inbox.waiting();
        assert_eq!(requests.len(), 1);
        let request_id = requests[0].id.clone();

        // The app starts working, then finishes: every change arrives.
        let mut working = ItemState::new(&item, Phase::Working);
        working.title = Some("Attention".into());
        inbox.write_result(&working).unwrap();
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 1);
        assert!(matches!(&reply.body, ReplyBody::Item(state) if state.phase == Phase::Working));

        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        inbox.finish(&request_id).unwrap();
        let reply = client.expect(Duration::from_secs(2));
        assert!(matches!(&reply.body, ReplyBody::Item(state) if state.phase == Phase::Done));
        assert!(client.next(Duration::from_millis(250)).is_none(), "no more answers after done");
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn same_result_still_answers_once_the_request_is_finished() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let old = ItemState::new(&item, Phase::Done);
        inbox.write_result(&old).unwrap();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        assert!(client.next(Duration::from_millis(250)).is_none());
        let request_id = inbox.waiting()[0].id.clone();
        // The app writes the same state again and removes the request: that is the answer.
        inbox.write_result(&old).unwrap();
        inbox.finish(&request_id).unwrap();
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(item_phase(&reply), Some(Phase::Done));
        assert!(client.next(Duration::from_millis(250)).is_none());
        drop(running);
        client.close().unwrap();
    }

    #[test]
    fn app_quit_mid_save_answers_waiting_and_keeps_the_request() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let project = PanelProject { id: "p1".into(), title: "Thesis".into() };
        inbox.write_facts(&AppFacts { projects: vec![project.clone()], project: Some("p1".into()) }).unwrap();
        let item = item_id();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        assert!(client.next(Duration::from_millis(250)).is_none(), "old done result not sent");
        let request_id = inbox.waiting()[0].id.clone();
        inbox.write_result(&ItemState::new(&item, Phase::Working)).unwrap();
        assert_eq!(item_phase(&client.expect(Duration::from_secs(2))), Some(Phase::Working));
        drop(running);
        let reply = client.expect(Duration::from_secs(2));
        let state = item_state(&reply).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.project, Some(project), "waiting save carries its project");
        assert!(client.next(Duration::from_millis(250)).is_none());
        assert_eq!(inbox.waiting().len(), 1, "request stays for the next start");
        assert_eq!(inbox.waiting()[0].id, request_id);
        client.close().unwrap();
    }

    #[test]
    fn app_quit_mid_undo_answers_waiting_with_outcome_undone() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&Request { protocol: PROTOCOL, seq: 1, body: RequestBody::Undo { item: item.clone() } });
        drop(running);
        let reply = client.expect(Duration::from_secs(2));
        let state = item_state(&reply).unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert_eq!(state.outcome, Some(Outcome::Undone));
        assert_eq!(inbox.waiting().len(), 1);
        client.close().unwrap();
    }

    #[test]
    fn app_quit_before_processing_answers_waiting_not_old_result() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        drop(running);
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(item_phase(&reply), Some(Phase::Waiting));
        assert_eq!(inbox.waiting().len(), 1);
        client.close().unwrap();
    }

    #[test]
    fn status_and_undo_are_read_while_a_save_runs() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = item_id();
        let running = inbox.hold().unwrap();
        let mut client = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        client.send(&save(1, &item));
        // The save is being watched; the loop still reads status and undo.
        client.send(&Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Status { item: item.clone() } });
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 2);
        assert_eq!(item_phase(&reply), Some(Phase::Working));
        client.send(&Request { protocol: PROTOCOL, seq: 3, body: RequestBody::Undo { item: item.clone() } });
        let deadline = Instant::now() + Duration::from_secs(2);
        while inbox.waiting().len() < 2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(inbox.waiting().len(), 2);
        let undo_id = inbox.waiting()[1].id.clone();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let save_id = inbox.waiting()[0].id.clone();
        inbox.finish(&save_id).unwrap();
        // The Undo replaced the Save's watcher: its last answer is "waiting", or already the result.
        let reply = client.expect(Duration::from_secs(2));
        assert_eq!(reply.re, 1);
        assert!(matches!(item_phase(&reply), Some(Phase::Done | Phase::Waiting)), "{reply:?}");
        drop(running);
        inbox.finish(&undo_id).unwrap();
        client.close().unwrap();
    }

    #[test]
    fn show_hands_over_and_calls_the_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let host = host_for(dir.path()).with_launch(move |running| {
            seen.lock().unwrap().push(running);
            Ok(())
        });
        let item = item_id();
        let mut input = Vec::new();
        input.extend(frame_request(&Request {
            protocol: PROTOCOL,
            seq: 1,
            body: RequestBody::Show { item: Some(item.clone()) },
        }));
        input.extend(frame_request(&Request { protocol: PROTOCOL, seq: 2, body: RequestBody::Show { item: None } }));
        let (replies, result) = serve_bytes_with(dir.path(), host, &caller(), input);
        result.unwrap();
        assert!(replies.iter().all(|r| matches!(r.body, ReplyBody::Ok)));
        assert_eq!(*calls.lock().unwrap(), vec![false, false]);
        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 2);
        assert!(waiting.iter().any(|w| matches!(
            &w.request,
            InboxRequest::Show { item: id } if id.as_deref() == Some(item.as_str())
        )));
        assert!(waiting.iter().any(|w| matches!(&w.request, InboxRequest::Show { item: None })));

        // Running app: the launcher is told so.
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let host = host_for(dir.path()).with_launch(move |running| {
            seen.lock().unwrap().push(running);
            Ok(())
        });
        let held = inbox.hold().unwrap();
        let (replies, result) = serve_bytes_with(
            dir.path(),
            host,
            &caller(),
            frame_request(&Request { protocol: PROTOCOL, seq: 3, body: RequestBody::Show { item: None } }),
        );
        result.unwrap();
        assert!(matches!(replies[0].body, ReplyBody::Ok));
        assert_eq!(*calls.lock().unwrap(), vec![true]);
        drop(held);
    }

    #[test]
    fn show_reports_a_failed_launch_and_keeps_the_request() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let host = host_for(dir.path()).with_launch(|_| Err(io::Error::other("no app")));
        let (replies, result) = serve_bytes_with(
            dir.path(),
            host,
            &caller(),
            frame_request(&Request { protocol: PROTOCOL, seq: 1, body: RequestBody::Show { item: None } }),
        );
        result.unwrap();
        assert_eq!(error_code(&replies[0]), Some(ErrorCode::Internal));
        assert_eq!(inbox.waiting().len(), 1);
    }

    #[test]
    fn two_helpers_at_once_share_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        let mut b = Client::spawn(dir.path(), host_for(dir.path()), &caller());
        a.send(&hello_for(1, BrowserId::Chrome, "1.0.0"));
        b.send(&hello_for(1, BrowserId::Edge, "1.0.0"));
        let item_a = item_id();
        let item_b = item_id();
        a.send(&save(2, &item_a));
        b.send(&save(2, &item_b));
        assert!(matches!(a.expect(Duration::from_secs(2)).body, ReplyBody::Hello(_)));
        assert_eq!(item_phase(&a.expect(Duration::from_secs(2))), Some(Phase::Waiting));
        assert!(matches!(b.expect(Duration::from_secs(2)).body, ReplyBody::Hello(_)));
        assert_eq!(item_phase(&b.expect(Duration::from_secs(2))), Some(Phase::Waiting));
        a.close().unwrap();
        b.close().unwrap();
        let inbox = Inbox::new(dir.path());
        assert_eq!(inbox.waiting().len(), 2);
        assert!(inbox.seen(BrowserId::Chrome).is_some());
        assert!(inbox.seen(BrowserId::Edge).is_some());
    }
}
