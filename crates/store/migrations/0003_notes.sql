-- Issue 3 · Notes index (owner: slice `notes`). A cache of notes/*.md (files are the truth).
-- Until Issue 3 ships, this file may still change: dev DBs are rebuilt with `--fresh`.
CREATE TABLE IF NOT EXISTS notes (
    project_id TEXT NOT NULL,
    id         TEXT NOT NULL,              -- ULID from the frontmatter
    path       TEXT NOT NULL,              -- notes/<ulid>-<slug>.md
    title      TEXT NOT NULL,
    kind       TEXT NOT NULL DEFAULT 'general',
    paper      TEXT,                       -- citekey
    page       INTEGER,
    highlight  TEXT,                       -- highlight id the note quotes
    pinned     INTEGER NOT NULL DEFAULT 0,
    tags_json  TEXT NOT NULL DEFAULT '[]',
    created    TEXT NOT NULL,
    updated    TEXT NOT NULL,
    excerpt    TEXT NOT NULL DEFAULT '',
    body       TEXT NOT NULL DEFAULT '',   -- markdown source (detail, search excerpts)
    plain      TEXT NOT NULL DEFAULT '',   -- body as plain text (search)
    links_json TEXT NOT NULL DEFAULT '[]', -- manuscript anchors [{file, quote, line_hint}]
    wikilinks_json TEXT NOT NULL DEFAULT '[]', -- [[titles]] referenced in the body
    cites_json TEXT NOT NULL DEFAULT '[]', -- @keys cited in the body
    file_hash  TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (project_id, id)
);
CREATE INDEX IF NOT EXISTS notes_paper ON notes(project_id, paper);

CREATE VIRTUAL TABLE IF NOT EXISTS fts_notes USING fts5(
    project_id UNINDEXED, note_id UNINDEXED, title, body,
    tokenize = 'unicode61 remove_diacritics 2'
);
