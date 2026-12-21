-- Issue 4 revised: the History cache is always read per project and filtered in
-- memory, so the (project_id, area, time) index was never used. Keep the column
-- (older rows and the in-memory label pass still read it), drop the dead index.
DROP INDEX IF EXISTS history_area;
