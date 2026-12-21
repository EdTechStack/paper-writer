-- Issue 4 · History cache (owner: slice `vcs`). Parsed commit data keyed by commit id so the
-- History list renders instantly on revisit. Rebuildable: git is the truth; commits are immutable.
CREATE TABLE IF NOT EXISTS history (
    project_id TEXT NOT NULL,
    commit_id  TEXT NOT NULL,
    kind       TEXT NOT NULL,            -- autosave | version | library | import | restore | other
    version    INTEGER,                  -- Thesis-Version
    time       TEXT NOT NULL,            -- commit time (RFC 3339, UTC)
    title      TEXT NOT NULL,
    data_json  TEXT NOT NULL,            -- full parsed entry (trailers, files, word stats)
    PRIMARY KEY (project_id, commit_id)
);
CREATE INDEX IF NOT EXISTS history_version ON history(project_id, version);
