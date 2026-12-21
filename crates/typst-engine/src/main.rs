//! tw-typst-engine binary: speaks `engine-protocol` over stdin/stdout.
//! Stdout carries frames only; anything human-readable goes to stderr.
//!
//! A reader thread decodes request frames into a queue, so the host can
//! pipeline requests; the engine thread answers them in order and pre-renders
//! viewport pages whenever the queue is empty.

use std::io::{BufReader, BufWriter, Stdout, Write};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};

use engine_protocol::{HELLO_ID, PROTOCOL_VERSION, RequestFrame, Response, ResponseFrame, read_frame, write_frame};
use typst_engine::{Engine, EventSink, Flow, TYPST_VERSION};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Typst recurses deeply on nested content; give the engine thread room.
const ENGINE_STACK: usize = 256 << 20;

type Output = Arc<Mutex<BufWriter<Stdout>>>;

fn send(output: &Output, frame: &ResponseFrame) -> bool {
    let mut out = output.lock().unwrap_or_else(|e| e.into_inner());
    write_frame(&mut *out, frame).is_ok()
}

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("tw-typst-engine {} (typst {TYPST_VERSION}, protocol {PROTOCOL_VERSION})", env!("CARGO_PKG_VERSION"));
        return;
    }

    let output: Output = Arc::new(Mutex::new(BufWriter::new(std::io::stdout())));
    let hello = ResponseFrame {
        id: HELLO_ID,
        response: Response::Hello { protocol: PROTOCOL_VERSION, typst_version: TYPST_VERSION.into() },
    };
    if !send(&output, &hello) {
        std::process::exit(1);
    }

    let (tx, rx) = mpsc::channel::<RequestFrame>();
    std::thread::spawn(move || {
        let mut input = BufReader::new(std::io::stdin().lock());
        loop {
            match read_frame::<_, RequestFrame>(&mut input) {
                Ok(Some(frame)) => {
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
                // Host went away (EOF): the engine loop exits when the queue drains.
                Ok(None) => break,
                Err(e) => {
                    eprintln!("tw-typst-engine: bad frame: {e}");
                    std::process::exit(2);
                }
            }
        }
    });

    let events_out = output.clone();
    let events: EventSink = Arc::new(move |event| {
        send(&events_out, &ResponseFrame { id: HELLO_ID, response: Response::Event(event) });
    });

    let engine_thread = std::thread::Builder::new()
        .name("engine".into())
        .stack_size(ENGINE_STACK)
        .spawn(move || {
            let mut engine = Engine::new(events);
            loop {
                let frame = if engine.has_idle_work() {
                    match rx.try_recv() {
                        Ok(frame) => frame,
                        Err(TryRecvError::Empty) => {
                            engine.idle_step();
                            continue;
                        }
                        Err(TryRecvError::Disconnected) => break,
                    }
                } else {
                    match rx.recv() {
                        Ok(frame) => frame,
                        Err(_) => break,
                    }
                };
                let (response, flow) = engine.handle(frame.request);
                if !send(&output, &ResponseFrame { id: frame.id, response }) {
                    eprintln!("tw-typst-engine: write failed");
                    std::process::exit(3);
                }
                if matches!(flow, Flow::Exit) {
                    break;
                }
            }
            let _ = output.lock().map(|mut o| o.flush());
        })
        .expect("spawn engine thread");
    let _ = engine_thread.join();
}
