//! The real `paper-writer` binary in its helper role: piped stdin/stdout and `TW_DEMO_DIR`
//! (debug builds only, so `TW_DEMO_DIR` is honoured and real user data is never touched).
#![cfg(debug_assertions)]

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use base64::Engine as _;
use browser::ids;
use browser::inbox::{Inbox, InboxRequest};
use browser::protocol::{BrowserId, PROTOCOL, PagePdf, Phase, Reply, ReplyBody, Request, RequestBody, SaveRequest};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_paper-writer")
}

fn command(demo: &Path) -> Command {
    let home = demo.join("home");
    let mut cmd = Command::new(binary());
    cmd.env("TW_DEMO_DIR", demo)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("LOCALAPPDATA", &home)
        .env("XDG_DATA_HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("XDG_CACHE_HOME", &home)
        .env("XDG_STATE_HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn frame(request: &Request) -> Vec<u8> {
    let body = serde_json::to_vec(request).unwrap();
    let mut out = (body.len() as u32).to_ne_bytes().to_vec();
    out.extend_from_slice(&body);
    out
}

struct Helper {
    child: Child,
    stdin: Option<ChildStdin>,
    replies: Receiver<Reply>,
}

impl Helper {
    fn spawn(demo: &Path, args: &[String]) -> Self {
        let mut cmd = command(demo);
        cmd.args(args);
        let mut child = cmd.spawn().expect("start paper-writer");
        let stdin = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let mut header = [0u8; 4];
                if stdout.read_exact(&mut header).is_err() {
                    break;
                }
                let len = u32::from_ne_bytes(header) as usize;
                let mut body = vec![0u8; len];
                if stdout.read_exact(&mut body).is_err() {
                    break;
                }
                let parsed = serde_json::from_slice::<Reply>(&body).expect("valid reply JSON");
                if tx.send(parsed).is_err() {
                    break;
                }
            }
        });
        Helper { child, stdin: Some(stdin), replies: rx }
    }

    fn send(&mut self, request: &Request) {
        let stdin = self.stdin.as_mut().unwrap();
        stdin.write_all(&frame(request)).unwrap();
        stdin.flush().unwrap();
    }

    fn next(&self, timeout: Duration) -> Option<Reply> {
        self.replies.recv_timeout(timeout).ok()
    }

    fn close(mut self) -> std::process::Output {
        drop(self.stdin.take());
        self.child.wait_with_output().unwrap()
    }
}

#[test]
fn real_binary_answers_hello_without_database_or_window() {
    let demo = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let mut helper = Helper::spawn(demo.path(), &[ids::origin(ids::EXTENSION_ID), "--parent-window=0".into()]);
    helper.send(&Request {
        protocol: PROTOCOL,
        seq: 1,
        body: RequestBody::Hello { browser: Some(BrowserId::Chrome), extension_version: "0.10.0".into() },
    });
    let reply = helper.next(Duration::from_secs(10)).expect("hello reply");
    let elapsed = started.elapsed();
    eprintln!("helper hello took {elapsed:?}");
    assert_eq!(reply.re, 1);
    let ReplyBody::Hello(hello) = &reply.body else { panic!("hello reply: {reply:?}") };
    assert_eq!(hello.protocol, PROTOCOL);
    assert_eq!(hello.app_version, VERSION);
    assert_eq!(hello.extension_version, VERSION, "no extension folder in the temp data dir");
    assert!(!hello.app_running);
    assert!(hello.projects.is_empty());
    assert!(hello.project.is_none());
    assert!(elapsed < Duration::from_secs(10), "hello took {elapsed:?}");

    let out = helper.close();
    assert!(out.status.success());
    let data = demo.path().join("data");
    assert!(data.join("browser").join("seen").join("chrome.json").is_file());
    assert!(!data.join("app.db").exists(), "the helper opens no database");
    assert!(!data.join("cache").exists());
    assert!(!demo.path().join("config").exists());
    assert!(!demo.path().join("logs").exists());
    assert!(!demo.path().join("home").exists(), "nothing outside the demo data folder");
}

#[test]
fn real_binary_refuses_unknown_caller_and_writes_nothing() {
    let demo = tempfile::tempdir().unwrap();
    let out = command(demo.path())
        .arg(ids::origin("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"))
        .arg("--parent-window=0")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success(), "unknown caller exits non-zero");
    assert!(out.stdout.is_empty(), "nothing on stdout");
    assert_eq!(std::fs::read_dir(demo.path()).unwrap().count(), 0, "nothing written");
}

#[test]
fn real_binary_hands_a_pdf_to_the_inbox_when_the_app_is_closed() {
    let demo = tempfile::tempdir().unwrap();
    let mut helper = Helper::spawn(demo.path(), &[ids::origin(ids::EXTENSION_ID)]);
    let item = ulid::Ulid::new().to_string();
    let pdf = b"%PDF-1.7\nhello helper";
    helper.send(&Request {
        protocol: PROTOCOL,
        seq: 1,
        body: RequestBody::Piece {
            item: item.clone(),
            n: 0,
            data: base64::engine::general_purpose::STANDARD.encode(pdf),
        },
    });
    let reply = helper.next(Duration::from_secs(5)).expect("piece reply");
    assert!(matches!(reply.body, ReplyBody::Ok));
    helper.send(&Request {
        protocol: PROTOCOL,
        seq: 2,
        body: RequestBody::Save(Box::new(SaveRequest {
            item: item.clone(),
            project: None,
            page: None,
            pasted: Some("10.1/x".into()),
            pdf: Some(PagePdf { file_name: Some("paper.pdf".into()), source_url: None, bytes: pdf.len() as u32 }),
        })),
    });
    let reply = helper.next(Duration::from_secs(5)).expect("save reply");
    assert_eq!(reply.re, 2);
    let ReplyBody::Item(state) = &reply.body else { panic!("item reply: {reply:?}") };
    assert_eq!(state.phase, Phase::Waiting);

    let out = helper.close();
    assert!(out.status.success());
    let data = demo.path().join("data");
    let inbox = Inbox::new(&data);
    let waiting = inbox.waiting();
    assert_eq!(waiting.len(), 1);
    assert!(matches!(waiting[0].request, InboxRequest::Save(_)));
    assert_eq!(std::fs::read(waiting[0].pdf.as_ref().unwrap()).unwrap(), pdf);
    assert!(std::fs::read_dir(data.join("browser").join("staging")).unwrap().next().is_none());
    assert!(!data.join("app.db").exists());
}
