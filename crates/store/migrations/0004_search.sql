-- Issue 3 · Manuscript search index for ⌘K (owner: slice `search`).
-- Until Issue 3 ships, this file may still change: dev DBs are rebuilt with `--fresh`.
-- One row per non-blank line of every `.typ` file; `line` is 1-based. Both FTS tables
-- share the rowid of a line, so a trigram hit maps to its word-index row.
CREATE VIRTUAL TABLE IF NOT EXISTS fts_manuscript USING fts5(
    project_id UNINDEXED, file UNINDEXED, line UNINDEXED, text,
    tokenize = 'unicode61 remove_diacritics 2', prefix = '1 2 3'
);
-- Substring search ("ularity" inside "granularity"); queries of ≥ 3 characters.
CREATE VIRTUAL TABLE IF NOT EXISTS fts_manuscript_tri USING fts5(
    project_id UNINDEXED, file UNINDEXED, line UNINDEXED, text,
    tokenize = 'trigram'
);
-- Indexed files (content hash → skip unchanged files on reindex).
CREATE TABLE IF NOT EXISTS manuscript_files (
    project_id TEXT NOT NULL,
    file       TEXT NOT NULL,   -- project-relative, `/`-separated
    hash       TEXT NOT NULL,
    first_row  INTEGER NOT NULL DEFAULT 0, -- rowid range of its lines in fts_manuscript
    last_row   INTEGER NOT NULL DEFAULT -1,
    PRIMARY KEY (project_id, file)
);
