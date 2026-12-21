-- Issue 3 · Library index (owner: slice `library`). A cache of library/papers/*.toml
-- (files are the truth; overview §5.3). Rebuilt per project by the library indexer.
-- Until Issue 3 ships, this file may still change: dev DBs are rebuilt with `--fresh`.
CREATE TABLE IF NOT EXISTS papers (
    project_id     TEXT NOT NULL,
    citekey        TEXT NOT NULL,
    title          TEXT NOT NULL,
    authors_text   TEXT NOT NULL DEFAULT '',   -- "Abernathy, Ferraro, Hargrove, et al."
    year           INTEGER,
    venue          TEXT,
    entry_type     TEXT NOT NULL DEFAULT 'article',
    doi            TEXT,
    arxiv          TEXT,
    pdf_sha        TEXT,                       -- primary attachment (sha16)
    page_count     INTEGER,
    reading_state  TEXT NOT NULL DEFAULT 'unread',
    percent        INTEGER NOT NULL DEFAULT 0,
    last_opened    TEXT,
    queue_position INTEGER,
    added          TEXT NOT NULL,              -- RFC 3339 UTC
    highlight_count INTEGER NOT NULL DEFAULT 0,
    note_count     INTEGER NOT NULL DEFAULT 0,
    collections_json TEXT NOT NULL DEFAULT '[]',
    cited_in_json  TEXT NOT NULL DEFAULT '[]', -- [{file, label, lines:[…]}]
    needs_fix_json TEXT NOT NULL DEFAULT '[]',
    needs_review   INTEGER NOT NULL DEFAULT 0,
    file_hash      TEXT NOT NULL DEFAULT '',   -- content hash of the .toml (skip unchanged on reindex)
    PRIMARY KEY (project_id, citekey)
);
CREATE INDEX IF NOT EXISTS papers_doi ON papers(doi);
CREATE INDEX IF NOT EXISTS papers_arxiv ON papers(arxiv);
CREATE INDEX IF NOT EXISTS papers_sha ON papers(pdf_sha);

CREATE TABLE IF NOT EXISTS highlights (
    project_id TEXT NOT NULL,
    citekey    TEXT NOT NULL,
    id         TEXT NOT NULL,
    color      TEXT NOT NULL,
    page       INTEGER NOT NULL,
    text       TEXT NOT NULL DEFAULT '',
    note       TEXT,
    section    TEXT,
    created    TEXT NOT NULL,
    PRIMARY KEY (project_id, citekey, id)
);

CREATE TABLE IF NOT EXISTS collections (
    project_id TEXT NOT NULL,
    id         TEXT NOT NULL,
    name       TEXT NOT NULL,
    color      TEXT,
    special    TEXT,
    position   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, id)
);

-- Full text: rowid-less contentful FTS (small; text is also cached in .thesis/cache/text).
CREATE VIRTUAL TABLE IF NOT EXISTS fts_papers USING fts5(
    project_id UNINDEXED, citekey UNINDEXED, title, authors, abstract, fulltext,
    tokenize = 'unicode61 remove_diacritics 2', prefix = '1 2 3'
);
CREATE VIRTUAL TABLE IF NOT EXISTS fts_highlights USING fts5(
    project_id UNINDEXED, citekey UNINDEXED, highlight_id UNINDEXED, text, note,
    tokenize = 'unicode61 remove_diacritics 2', prefix = '1 2 3'
);
