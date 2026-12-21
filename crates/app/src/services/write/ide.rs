//! Engine-backed IDE commands: viewport, jumps, cursor boxes, completion,
//! tooltips, definitions, document info, fonts, restart, compiler versions.
//! Offsets are converted with the DocumentStore helpers; engines that don't
//! support a request yet (`Response::Error`) yield empty results.

use std::sync::Arc;

use engine_host::protocol::CompletionKind;
use engine_host::{HostError, JumpTarget, Request, Response, SourcePos};
use tw_core::project::MANIFEST_FILE;
use tw_core::{AppError, AppResult, ProjectId};

use super::WriteSession;
use super::engine::EngineMsg;
use super::store::{str_byte_to_utf16, str_line_col, str_utf16_to_byte};
use crate::commands::engine::{
    CompletionDto, CompletionList, CursorBoxDto, DocumentInfoDto, EngineVersionDto, FigureDto, HeadingDto, Jump,
    LabelDto, MarkerDto, PageTextDto, TextRunDto, TooltipDto, hash_hex, parse_hash_hex,
};
use crate::state::AppState;

/// Call the engine; `Ok(None)` when the engine can't answer this request (yet).
async fn ask(session: &Arc<WriteSession>, req: Request) -> AppResult<Option<Response>> {
    let host = session.engine().await?;
    match host.call(req).await {
        Ok(r) => Ok(Some(r)),
        Err(HostError::Engine(e)) => {
            tracing::debug!(error = %e, "engine request unsupported or failed");
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

impl WriteSession {
    /// UTF-16 offset in `path` → byte offset (current buffer or disk).
    async fn to_byte(&self, path: &str, offset: u32) -> AppResult<(String, u32)> {
        let (text, _) = self.text(path).await?;
        let b = str_utf16_to_byte(&text, offset).ok_or_else(|| AppError::invalid("Offset outside the document"))?;
        Ok((text, b as u32))
    }

    /// A project source position → `Jump::Source` (package files → `None`).
    async fn source_jump(&self, pos: &SourcePos) -> Option<Jump> {
        if pos.package.is_some() {
            return None;
        }
        let text = self.text_opt(&pos.path).await?;
        let (line, col) = str_line_col(&text, pos.offset as usize);
        Some(Jump::Source { path: pos.path.clone(), offset: str_byte_to_utf16(&text, pos.offset as usize), line, col })
    }

    /// Fonts without starting an engine (quick fixes run inside compile handling).
    pub(crate) async fn cached_fonts(&self) -> Vec<String> {
        if let Some(f) = self.fonts.lock().expect("fonts lock").clone() {
            return f;
        }
        let host = self.engine.try_lock().ok().and_then(|g| g.clone());
        let Some(host) = host else { return Vec::new() };
        match host.call(Request::ListFonts).await {
            Ok(Response::Fonts(f)) => {
                let names = font_names(f);
                *self.fonts.lock().expect("fonts lock") = Some(names.clone());
                names
            }
            _ => Vec::new(),
        }
    }

    /// Font families of the running engine (cached until restart).
    pub async fn font_families(self: &Arc<Self>) -> AppResult<Vec<String>> {
        if let Some(f) = self.fonts.lock().expect("fonts lock").clone() {
            return Ok(f);
        }
        let fonts = match ask(self, Request::ListFonts).await? {
            Some(Response::Fonts(f)) => font_names(f),
            _ => return Ok(Vec::new()),
        };
        *self.fonts.lock().expect("fonts lock") = Some(fonts.clone());
        Ok(fonts)
    }
}

fn font_names(f: Vec<engine_host::protocol::FontFamily>) -> Vec<String> {
    let mut names: Vec<String> = f.into_iter().map(|f| f.name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

pub async fn viewport(state: &AppState, project_id: ProjectId, pages: Vec<u32>) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    *session.viewport.lock().expect("viewport lock") = pages.clone();
    if let Some(host) = session.running_engine().await {
        let s = session.clone();
        super::spawn(async move {
            if let Err(e) = host.call(Request::Viewport { pages }).await {
                tracing::debug!(error = %e, "viewport");
            }
            s.prefetch_pages().await;
        });
    }
    Ok(())
}

pub async fn jump_from_click(
    state: &AppState,
    project_id: ProjectId,
    page: u32,
    x_pt: f64,
    y_pt: f64,
) -> AppResult<Option<Jump>> {
    let session = state.write.get(state, project_id)?;
    Ok(match ask(&session, Request::JumpFromClick { page, x_pt, y_pt }).await? {
        Some(Response::Jump(Some(JumpTarget::Source(pos)))) => session.source_jump(&pos).await,
        Some(Response::Jump(Some(JumpTarget::Url(url)))) => Some(Jump::Url { url }),
        Some(Response::Jump(Some(JumpTarget::Position(p)))) => {
            Some(Jump::Position { page: p.page, x_pt: p.x_pt, y_pt: p.y_pt })
        }
        _ => None,
    })
}

pub async fn jump_from_cursor(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    offset: u32,
) -> AppResult<Vec<CursorBoxDto>> {
    let session = state.write.get(state, project_id)?;
    let (_, byte) = session.to_byte(path, offset).await?;
    session.engine_barrier().await;
    Ok(match ask(&session, Request::JumpFromCursor { path: path.to_string(), offset: byte }).await? {
        Some(Response::CursorBoxes(b)) => b
            .into_iter()
            .map(|b| CursorBoxDto {
                page: b.page,
                x_pt: b.x_pt,
                top_pt: b.top_pt,
                bottom_pt: b.bottom_pt,
                cursor_x_pt: b.cursor_x_pt,
                cursor_y_pt: b.cursor_y_pt,
            })
            .collect(),
        _ => Vec::new(),
    })
}

fn kind_name(k: &CompletionKind) -> (&'static str, Option<String>) {
    match k {
        CompletionKind::Syntax => ("syntax", None),
        CompletionKind::Func => ("func", None),
        CompletionKind::Type => ("type", None),
        CompletionKind::Param => ("param", None),
        CompletionKind::Constant => ("constant", None),
        CompletionKind::Path => ("path", None),
        CompletionKind::Package => ("package", None),
        CompletionKind::Label => ("label", None),
        CompletionKind::Font => ("font", None),
        CompletionKind::Symbol(s) => ("symbol", Some(s.clone())),
    }
}

pub async fn complete(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    offset: u32,
    explicit: bool,
) -> AppResult<Option<CompletionList>> {
    let session = state.write.get(state, project_id)?;
    let (text, byte) = session.to_byte(path, offset).await?;
    session.engine_barrier().await;
    Ok(match ask(&session, Request::Autocomplete { path: path.to_string(), offset: byte, explicit }).await? {
        Some(Response::Completions(Some(c))) => Some(CompletionList {
            from: str_byte_to_utf16(&text, c.from as usize),
            items: c
                .items
                .into_iter()
                .map(|i| {
                    let (kind, symbol) = kind_name(&i.kind);
                    CompletionDto { kind: kind.into(), label: i.label, apply: i.apply, detail: i.detail, symbol }
                })
                .collect(),
        }),
        _ => None,
    })
}

pub async fn tooltip(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    offset: u32,
) -> AppResult<Option<TooltipDto>> {
    let session = state.write.get(state, project_id)?;
    let (_, byte) = session.to_byte(path, offset).await?;
    session.engine_barrier().await;
    Ok(match ask(&session, Request::Tooltip { path: path.to_string(), offset: byte }).await? {
        Some(Response::Tooltip(Some(engine_host::protocol::Tooltip::Text(t)))) => Some(TooltipDto::Text(t)),
        Some(Response::Tooltip(Some(engine_host::protocol::Tooltip::Code(t)))) => Some(TooltipDto::Code(t)),
        _ => None,
    })
}

pub async fn definition(state: &AppState, project_id: ProjectId, path: &str, offset: u32) -> AppResult<Option<Jump>> {
    let session = state.write.get(state, project_id)?;
    let (_, byte) = session.to_byte(path, offset).await?;
    session.engine_barrier().await;
    Ok(match ask(&session, Request::Definition { path: path.to_string(), offset: byte }).await? {
        Some(Response::Definition(Some(pos))) => session.source_jump(&pos).await,
        _ => None,
    })
}

pub async fn document_info(state: &AppState, project_id: ProjectId) -> AppResult<DocumentInfoDto> {
    let session = state.write.get(state, project_id)?;
    let info = match ask(&session, Request::DocumentInfo).await? {
        Some(Response::DocumentInfo(i)) => i,
        _ => return Err(AppError::engine("Document info is not available yet")),
    };
    let mut headings = Vec::with_capacity(info.headings.len());
    for h in info.headings {
        let (path, offset) = match &h.span {
            Some(pos) if pos.package.is_none() => match session.source_jump(pos).await {
                Some(Jump::Source { path, offset, .. }) => (Some(path), Some(offset)),
                _ => (Some(pos.path.clone()), None),
            },
            _ => (None, None),
        };
        headings.push(HeadingDto { level: h.level, text: h.text, number: h.number, page: h.page, path, offset });
    }
    Ok(DocumentInfoDto {
        page_count: info.page_count,
        headings,
        labels: info.labels.into_iter().map(|l| LabelDto { name: l.name, kind: l.kind, page: l.page }).collect(),
        figures: info
            .figures
            .into_iter()
            .map(|f| FigureDto { kind: f.kind, number: f.number, caption: f.caption, label: f.label, page: f.page })
            .collect(),
        cited_keys: info.cited_keys,
        front_matter_pages: info.front_matter_pages,
        body_words: info.body_words,
        markers: info
            .markers
            .into_iter()
            .map(|m| MarkerDto {
                kind: match m.kind {
                    engine_host::protocol::MarkerKind::Field => "field".into(),
                    engine_host::protocol::MarkerKind::Part => "part".into(),
                    engine_host::protocol::MarkerKind::Change => "change".into(),
                },
                key: m.key,
                page: m.page,
                x_pt: m.x_pt,
                y_pt: m.y_pt,
                width_pt: m.width_pt,
                height_pt: m.height_pt,
            })
            .collect(),
        back_matter_page: info.back_matter_page,
    })
}

pub async fn page_text(state: &AppState, project_id: ProjectId, page: u32, hash: &str) -> AppResult<PageTextDto> {
    let want = parse_hash_hex(hash)?;
    let session = state.write.get(state, project_id)?;
    let text = match ask(&session, Request::PageText { page }).await? {
        Some(Response::PageText(t)) => t,
        _ => return Err(AppError::engine("Page text is not available yet")),
    };
    if text.hash != want {
        return Err(AppError::not_found("The page changed; fetch its text again"));
    }
    let mut runs = Vec::with_capacity(text.runs.len());
    for r in text.runs {
        let source = match &r.source {
            Some(pos) => session.source_jump(pos).await,
            None => None,
        };
        runs.push(TextRunDto {
            text: r.text,
            x_pt: r.x_pt,
            y_pt: r.y_pt,
            width_pt: r.width_pt,
            height_pt: r.height_pt,
            baseline_pt: r.baseline_pt,
            size_pt: r.size_pt,
            char_x: r.char_x,
            line: r.line,
            source,
        });
    }
    Ok(PageTextDto { page: text.page, hash: hash_hex(text.hash), runs })
}

pub async fn restart_engine(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    match session.running_engine().await {
        Some(host) => {
            host.restart().await;
            *session.fonts.lock().expect("fonts lock") = None;
            session.status(crate::commands::engine::EngineState::Restarting, Some("Restarting compiler…".into()));
            if let Some(tx) = session.engine_tx() {
                let _ = tx.send(EngineMsg::Resync);
            }
        }
        None => {
            session.compile_now().await?;
        }
    }
    Ok(())
}

pub async fn fonts(state: &AppState, project_id: ProjectId) -> AppResult<Vec<String>> {
    state.write.get(state, project_id)?.font_families().await
}

pub async fn engine_versions(state: &AppState, project_id: ProjectId) -> AppResult<Vec<EngineVersionDto>> {
    let session = state.write.get(state, project_id)?;
    let pinned = session.manifest()?.engine.version;
    let installed = state.components.installed();
    let overview = state.components.overview().await;
    let latest = overview.latest_typst.clone();
    let mut out: Vec<EngineVersionDto> = installed
        .versions("typst-engine")
        .into_iter()
        .map(|c| EngineVersionDto {
            version: c.version.clone(),
            installed: true,
            size_bytes: None,
            pinned: c.version == pinned,
            latest: latest.as_deref() == Some(c.version.as_str()),
        })
        .collect();
    if let Some(l) = &latest
        && !out.iter().any(|v| &v.version == l)
    {
        let size = overview.components.iter().find(|c| c.id == "typst-engine").map(|c| c.size);
        out.push(EngineVersionDto {
            version: l.clone(),
            installed: false,
            size_bytes: size,
            pinned: *l == pinned,
            latest: true,
        });
    }
    if !out.iter().any(|v| v.version == pinned) {
        out.push(EngineVersionDto {
            installed: state.engines.is_installed(&pinned),
            version: pinned,
            size_bytes: None,
            pinned: true,
            latest: false,
        });
    }
    out.sort_by(|a, b| {
        components::manifest::version_key(&b.version).cmp(&components::manifest::version_key(&a.version))
    });
    Ok(out)
}

/// Install (if needed), re-pin `thesis.toml`, restart the engine and recompile.
pub async fn pin_engine_version(state: &AppState, project_id: ProjectId, version: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    if !state.engines.is_installed(version) {
        let spec = format!("typst-engine@{version}");
        let results = state.components.install(std::slice::from_ref(&spec), Arc::new(|_| {})).await;
        if let Some((_, Err(e))) = results.into_iter().find(|(_, r)| r.is_err()) {
            return Err(AppError::network(format!("Could not install Typst {version}")).with_detail(e.to_string()));
        }
        state.notifier().components_changed();
    }
    let path = session.root().join(MANIFEST_FILE);
    let mut manifest = tw_core::project::read_manifest(session.root())?;
    if manifest.engine.version != version {
        manifest.engine.version = version.to_string();
        tw_core::fsutil::write_toml_atomic_backup(&path, &manifest)?;
    }
    session.stop_engine().await;
    session.compile_now().await
}
