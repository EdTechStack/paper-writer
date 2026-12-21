-- Issue 4 §4.3: projects someone shared with the user ("Shared with me"). Mirrors the
-- clone's gitignored `.thesis/share.toml`; `projects.shared_with` keeps meaning "I invited N".
CREATE TABLE IF NOT EXISTS project_shares (
    project_id  TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    login       TEXT NOT NULL,
    name        TEXT,
    permission  TEXT NOT NULL DEFAULT 'read'
);
