//! One seam over the two engines (Issue 6 §3.2). Everything above the write
//! service treats a project's engine as an [`Engine`]; only the places the
//! parity matrix names branch on the kind.

use std::sync::Arc;

use engine_host::{CompileResult, EngineHost, HostError, HostEvent, Request, Response};
use latex_host::LatexHost;

pub enum Engine {
    Typst(Arc<EngineHost>),
    Latex(Arc<LatexHost>),
}

impl Engine {
    pub fn is_latex(&self) -> bool {
        matches!(self, Engine::Latex(_))
    }

    pub fn events(&self) -> tokio::sync::broadcast::Receiver<HostEvent> {
        match self {
            Engine::Typst(h) => h.events(),
            Engine::Latex(h) => h.events(),
        }
    }

    pub fn start_idle_monitor(&self) {
        match self {
            Engine::Typst(h) => h.start_idle_monitor(),
            Engine::Latex(h) => h.start_idle_monitor(),
        }
    }

    pub async fn compile(&self, rev: u64) -> Result<Option<CompileResult>, HostError> {
        match self {
            Engine::Typst(h) => h.compile(rev).await,
            Engine::Latex(h) => h.compile(rev).await,
        }
    }

    pub async fn version(&self) -> Option<String> {
        match self {
            Engine::Typst(h) => h.typst_version().await,
            Engine::Latex(h) => h.version().await,
        }
    }

    pub async fn pid(&self) -> Option<u32> {
        match self {
            Engine::Typst(h) => h.pid().await,
            Engine::Latex(h) => h.pid().await,
        }
    }

    pub async fn overlay_text(&self, path: &str) -> Option<String> {
        match self {
            Engine::Typst(h) => h.overlay_text(path).await,
            Engine::Latex(h) => h.overlay_text(path).await,
        }
    }

    pub async fn start(&self) -> Result<String, HostError> {
        match self {
            Engine::Typst(h) => h.start().await,
            Engine::Latex(h) => h.start().await,
        }
    }

    pub async fn restart(&self) {
        match self {
            Engine::Typst(h) => h.restart().await,
            Engine::Latex(h) => h.restart().await,
        }
    }

    pub async fn is_sticky(&self) -> bool {
        match self {
            Engine::Typst(h) => h.is_sticky().await,
            Engine::Latex(h) => h.is_sticky().await,
        }
    }

    pub async fn request(&self, request: Request) -> Result<Response, HostError> {
        match self {
            Engine::Typst(h) => h.request(request).await,
            Engine::Latex(h) => h.request(request).await,
        }
    }

    pub async fn call(&self, request: Request) -> Result<Response, HostError> {
        match self {
            Engine::Typst(h) => h.call(request).await,
            Engine::Latex(h) => h.call(request).await,
        }
    }

    pub async fn shutdown(&self) {
        match self {
            Engine::Typst(h) => h.shutdown().await,
            Engine::Latex(h) => h.shutdown().await,
        }
    }
}
