-- Better BibTeX 7 (Zotero 7) citation key store: `better-bibtex.sqlite`.
CREATE TABLE citationkey (itemID NOT NULL PRIMARY KEY, itemKey NOT NULL, libraryID NOT NULL, citationKey NOT NULL, pinned CHECK (pinned in (0, 1)) NOT NULL DEFAULT 0);
INSERT INTO citationkey VALUES (1, 'TOOL0001', 1, 'dunsmore2023external', 1);
INSERT INTO citationkey VALUES (2, 'DPRX0002', 1, 'ballard2020dense', 0);
