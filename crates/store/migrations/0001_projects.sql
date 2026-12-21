-- Project registry (overview §5.3). A cache of every known project's thesis.toml
-- plus registry-only state (last opened, sharing, page count from the engine).
CREATE TABLE IF NOT EXISTS projects (
    id                    TEXT PRIMARY KEY,
    path                  TEXT NOT NULL UNIQUE,
    title                 TEXT NOT NULL,
    short_title           TEXT,
    kind                  TEXT NOT NULL,
    status                TEXT NOT NULL DEFAULT 'writing',
    engine                TEXT NOT NULL DEFAULT 'typst',
    engine_version        TEXT NOT NULL DEFAULT '',
    template_id           TEXT NOT NULL DEFAULT '',
    template_variant      TEXT,
    language              TEXT NOT NULL DEFAULT 'en',
    field                 TEXT,
    due                   TEXT,             -- YYYY-MM-DD
    added                 TEXT NOT NULL,    -- RFC 3339 UTC (…Z), sorts lexicographically
    last_opened           TEXT,
    last_edited           TEXT,
    thumbnail_rev         TEXT,
    word_count            INTEGER,
    page_count            INTEGER,
    chapter_progress_json TEXT NOT NULL DEFAULT '[]',
    current_chapter       INTEGER,
    shared_with           INTEGER NOT NULL DEFAULT 0,
    missing               INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS projects_status ON projects(status);
CREATE INDEX IF NOT EXISTS projects_last_opened ON projects(last_opened);
