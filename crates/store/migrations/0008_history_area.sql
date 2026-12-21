-- Issue 4 revised · History is per area (writing | notes | papers). The cache gained
-- the area so a tab can read its own slice; old rows default to writing and the app
-- re-derives the real area from the cached files when loading.
ALTER TABLE history ADD COLUMN area TEXT NOT NULL DEFAULT 'writing';
CREATE INDEX IF NOT EXISTS history_area ON history(project_id, area, time);
