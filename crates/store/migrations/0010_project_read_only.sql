-- Issue 6: LaTeX projects are editable when they carry an app-written
-- `[engine.latex]` table; foreign LaTeX folders stay read-only. The registry
-- cache stores the manifest-derived flag (it is not derivable from `engine` alone).
ALTER TABLE projects ADD COLUMN read_only INTEGER NOT NULL DEFAULT 0;
-- Existing LaTeX rows predate app-made LaTeX projects: keep them read-only until
-- their manifest is reindexed (which writes the real flag).
UPDATE projects SET read_only = 1 WHERE engine = 'latex';
