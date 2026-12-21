//! The PDFium owner thread: PDFium is not thread-safe, so exactly one thread loads the
//! library and touches documents. Callers enqueue closures with a [`Priority`] and wait
//! (with a timeout) for the result. Visible work runs first; a new visible request for
//! page P of a document demotes queued visible requests for far-away pages of that
//! document (the user scrolled past them), and [`Engine::cancel`] drops queued
//! background work. Panics inside a job are caught; the job's caller gets an error and
//! the thread keeps serving.

use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use pdfium_render::prelude::*;
use tw_core::{AppError, AppResult};

use crate::Priority;
use crate::layout::PageText;

type Task = Box<dyn for<'p> FnOnce(&mut Worker<'p>) + Send>;

struct Job {
    pri: Priority,
    seq: u64,
    /// Document + page, for demotion/cancellation.
    tag: Option<(PathBuf, u32)>,
    cancelled: Arc<AtomicBool>,
    task: Task,
}

impl PartialEq for Job {
    fn eq(&self, o: &Self) -> bool {
        self.pri == o.pri && self.seq == o.seq
    }
}
impl Eq for Job {}
impl PartialOrd for Job {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Job {
    /// Max-heap: higher priority first, then FIFO.
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.pri.cmp(&o.pri).then(o.seq.cmp(&self.seq))
    }
}

#[derive(Default)]
struct Queue {
    heap: BinaryHeap<Job>,
    seq: u64,
}

/// Pages within this distance of the newest visible request keep their priority.
const NEAR_PAGES: u32 = 2;

pub(crate) struct Engine {
    lib: Option<PathBuf>,
    queue: Mutex<Queue>,
    cv: Condvar,
    started: OnceLock<Result<(), String>>,
}

impl Engine {
    pub fn new(lib: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self { lib, queue: Mutex::new(Queue::default()), cv: Condvar::new(), started: OnceLock::new() })
    }

    pub fn lib(&self) -> Option<&Path> {
        self.lib.as_deref()
    }

    /// Start the owner thread on first use; `Err` = PDFium could not be loaded.
    fn ensure_started(self: &Arc<Self>) -> AppResult<()> {
        let r = self.started.get_or_init(|| {
            let Some(lib) = self.lib.clone() else {
                return Err("PDFium library not found (run scripts/fetch-pdfium.sh or set TW_PDFIUM_LIB)".into());
            };
            let (tx, rx) = sync_channel::<Result<(), String>>(1);
            let me = Arc::clone(self);
            let spawned = std::thread::Builder::new().name("pdfium".into()).spawn(move || {
                let bindings = match Pdfium::bind_to_library(&lib) {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Could not load PDFium from {}: {e}", lib.display())));
                        return;
                    }
                };
                let pdfium = Pdfium::new(bindings);
                let _ = tx.send(Ok(()));
                tracing::info!(lib = %lib.display(), "PDFium loaded");
                me.run(&pdfium);
            });
            if let Err(e) = spawned {
                return Err(format!("Could not start the PDF thread: {e}"));
            }
            rx.recv().unwrap_or_else(|_| Err("PDFium failed to load".into()))
        });
        r.clone().map_err(|m| AppError::internal("PDF engine not available").with_detail(m))
    }

    fn run(&self, pdfium: &Pdfium) {
        let mut worker = Worker::new(pdfium);
        loop {
            let job = {
                let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(j) = q.heap.pop() {
                        break j;
                    }
                    q = self.cv.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            };
            if job.cancelled.load(Ordering::Acquire) {
                continue;
            }
            let task = job.task;
            if catch_unwind(AssertUnwindSafe(|| task(&mut worker))).is_err() {
                tracing::error!(doc = ?job.tag.map(|t| t.0), "PDF job panicked; documents closed");
                worker.reset();
            }
        }
    }

    /// Run `f` on the owner thread and wait up to `timeout` for its result.
    pub fn call<T, F>(
        self: &Arc<Self>,
        pri: Priority,
        tag: Option<(&Path, u32)>,
        timeout: Duration,
        f: F,
    ) -> AppResult<T>
    where
        T: Send + 'static,
        F: for<'p> FnOnce(&mut Worker<'p>) -> AppResult<T> + Send + 'static,
    {
        self.ensure_started()?;
        let (tx, rx) = sync_channel::<AppResult<T>>(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let task: Task = Box::new(move |w: &mut Worker<'_>| {
            let _ = tx.send(f(w));
        });
        {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            q.seq += 1;
            let seq = q.seq;
            if pri == Priority::Visible
                && let Some((path, page)) = tag
            {
                demote_far(&mut q.heap, path, page);
            }
            q.heap.push(Job {
                pri,
                seq,
                tag: tag.map(|(p, n)| (p.to_path_buf(), n)),
                cancelled: Arc::clone(&cancelled),
                task,
            });
        }
        self.cv.notify_one();
        match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => {
                cancelled.store(true, Ordering::Release);
                Err(AppError::internal("The PDF took too long to render").with_detail(format!("{timeout:?}")))
            }
            Err(RecvTimeoutError::Disconnected) if cancelled.load(Ordering::Acquire) => Err(AppError::cancelled()),
            Err(RecvTimeoutError::Disconnected) => Err(AppError::internal("The PDF could not be read")),
        }
    }

    /// Drop queued (not running) jobs for `pdf` below `Visible`; their callers get `Cancelled`.
    pub fn cancel(&self, pdf: &Path) -> usize {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let jobs = std::mem::take(&mut q.heap).into_vec();
        let mut n = 0;
        for j in jobs {
            let drop_it = j.pri < Priority::Visible && j.tag.as_ref().is_some_and(|(p, _)| p == pdf);
            if drop_it {
                j.cancelled.store(true, Ordering::Release);
                n += 1;
            } else {
                q.heap.push(j);
            }
        }
        n
    }

    #[cfg(test)]
    pub fn queued(&self) -> usize {
        self.queue.lock().unwrap().heap.len()
    }
}

fn demote_far(heap: &mut BinaryHeap<Job>, path: &Path, page: u32) {
    let far = |j: &Job| {
        j.pri == Priority::Visible && j.tag.as_ref().is_some_and(|(p, n)| p == path && n.abs_diff(page) > NEAR_PAGES)
    };
    if !heap.iter().any(far) {
        return;
    }
    let mut jobs = std::mem::take(heap).into_vec();
    for j in &mut jobs {
        if far(j) {
            j.pri = Priority::Normal;
        }
    }
    *heap = BinaryHeap::from(jobs);
}

/// Open documents and per-page caches; lives on the owner thread only.
pub(crate) struct Worker<'p> {
    pdfium: &'p Pdfium,
    docs: VecDeque<OpenDoc<'p>>,
    texts: HashMap<(PathBuf, u32), Arc<PageText>>,
    text_order: VecDeque<(PathBuf, u32)>,
}

struct OpenDoc<'p> {
    path: PathBuf,
    stamp: (u64, Option<SystemTime>),
    doc: PdfDocument<'p>,
}

const MAX_OPEN_DOCS: usize = 6;
const MAX_TEXT_PAGES: usize = 256;

fn stamp(path: &Path) -> AppResult<(u64, Option<SystemTime>)> {
    let m = std::fs::metadata(path).map_err(|e| AppError::not_found("PDF not found").with_detail(e.to_string()))?;
    Ok((m.len(), m.modified().ok()))
}

impl<'p> Worker<'p> {
    fn new(pdfium: &'p Pdfium) -> Self {
        Self { pdfium, docs: VecDeque::new(), texts: HashMap::new(), text_order: VecDeque::new() }
    }

    fn reset(&mut self) {
        self.docs.clear();
        self.texts.clear();
        self.text_order.clear();
    }

    /// The open document for `path` (reopened when the file changed), most recent first.
    pub fn doc(&mut self, path: &Path) -> AppResult<&PdfDocument<'p>> {
        let st = stamp(path)?;
        if let Some(i) = self.docs.iter().position(|d| d.path == path) {
            if self.docs[i].stamp == st {
                let d = self.docs.remove(i).expect("index");
                self.docs.push_front(d);
                return Ok(&self.docs[0].doc);
            }
            self.docs.remove(i);
            self.drop_texts(path);
        }
        let doc = self.pdfium.load_pdf_from_file(path, None).map_err(open_error)?;
        self.docs.push_front(OpenDoc { path: path.to_path_buf(), stamp: st, doc });
        while self.docs.len() > MAX_OPEN_DOCS {
            if let Some(old) = self.docs.pop_back() {
                self.drop_texts(&old.path);
            }
        }
        Ok(&self.docs[0].doc)
    }

    fn drop_texts(&mut self, path: &Path) {
        self.texts.retain(|(p, _), _| p != path);
        self.text_order.retain(|(p, _)| p != path);
    }

    /// Copy the 0-based `pages` of `source` into a new PDF at `out` (export page ranges).
    pub fn extract_pages(&mut self, source: &Path, out: &Path, pages: &[u32]) -> AppResult<()> {
        if pages.is_empty() {
            return Err(AppError::invalid("The page range selects no pages"));
        }
        self.doc(source)?;
        let pdfium = self.pdfium;
        let src = &self.docs[0].doc;
        let mut dest = pdfium
            .create_new_pdf()
            .map_err(|e| AppError::internal("Could not create the export PDF").with_detail(format!("{e:?}")))?;
        for (i, &page) in pages.iter().enumerate() {
            dest.pages_mut()
                .copy_page_from_document(src, page as PdfPageIndex, i as PdfPageIndex)
                .map_err(|e| AppError::invalid("Could not extract PDF pages").with_detail(format!("{e:?}")))?;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AppError::internal(e.to_string()))?;
        }
        dest.save_to_file(out)
            .map_err(|e| AppError::internal("Could not write the export PDF").with_detail(format!("{e:?}")))
    }

    /// Laid-out text of one page (cached).
    pub fn page_text(&mut self, path: &Path, page: u32) -> AppResult<Arc<PageText>> {
        // `doc()` first: it invalidates cached text when the file changed (and moves it to the front).
        self.doc(path)?;
        let key = (path.to_path_buf(), page);
        if let Some(t) = self.texts.get(&key) {
            return Ok(Arc::clone(t));
        }
        let text = {
            let p = crate::render::load_page(&self.docs[0].doc, page)?;
            Arc::new(crate::render::extract_text(&p, page)?)
        };
        self.texts.insert(key.clone(), Arc::clone(&text));
        self.text_order.push_back(key);
        while self.text_order.len() > MAX_TEXT_PAGES {
            if let Some(k) = self.text_order.pop_front() {
                self.texts.remove(&k);
            }
        }
        Ok(text)
    }
}

fn open_error(e: PdfiumError) -> AppError {
    match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            AppError::invalid("This PDF is password-protected")
        }
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError) => {
            AppError::invalid("This file is not a readable PDF")
        }
        PdfiumError::IoError(io) => AppError::not_found("PDF not found").with_detail(io.to_string()),
        other => AppError::invalid("This file is not a readable PDF").with_detail(format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(pri: Priority, seq: u64, page: u32) -> Job {
        Job {
            pri,
            seq,
            tag: Some((PathBuf::from("/a.pdf"), page)),
            cancelled: Arc::new(AtomicBool::new(false)),
            task: Box::new(|_| {}),
        }
    }

    #[test]
    fn priority_then_fifo() {
        let mut h = BinaryHeap::new();
        h.push(job(Priority::Background, 1, 0));
        h.push(job(Priority::Visible, 2, 0));
        h.push(job(Priority::Normal, 3, 0));
        h.push(job(Priority::Visible, 4, 0));
        let order: Vec<u64> = std::iter::from_fn(|| h.pop().map(|j| j.seq)).collect();
        assert_eq!(order, [2, 4, 3, 1]);
    }

    #[test]
    fn far_visible_pages_are_demoted() {
        let mut h = BinaryHeap::new();
        h.push(job(Priority::Visible, 1, 0));
        h.push(job(Priority::Visible, 2, 9));
        h.push(job(Priority::Visible, 3, 11));
        demote_far(&mut h, Path::new("/a.pdf"), 10);
        let order: Vec<(u64, Priority)> = std::iter::from_fn(|| h.pop().map(|j| (j.seq, j.pri))).collect();
        assert_eq!(order, [(2, Priority::Visible), (3, Priority::Visible), (1, Priority::Normal)]);
    }

    #[test]
    fn missing_library_is_an_error_not_a_panic() {
        let e = Engine::new(None);
        let r: AppResult<u32> = e.call(Priority::Visible, None, Duration::from_secs(1), |_| Ok(1));
        assert!(r.unwrap_err().message.contains("not available"));
        let e = Engine::new(Some(PathBuf::from("/nonexistent/libpdfium.dylib")));
        assert!(e.call(Priority::Visible, None, Duration::from_secs(1), |_| Ok(1)).is_err());
        assert_eq!(e.cancel(Path::new("/a.pdf")), 0);
        assert_eq!(e.queued(), 0);
    }
}
