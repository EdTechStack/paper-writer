-- A small Zotero 7 library (subset of the real `zotero.sqlite` schema, same table and
-- column names). Tests build `zotero.sqlite` from this file; PDFs live in `storage/`.
-- Items: 1 Gadget (preprint, 2 annotations), 2 Dune (conference paper), 3 a book
-- (citation key in `extra`), 4 a master's thesis, 5 a web page, 6 deleted, 7 a note,
-- 8 an article with a missing linked file. Collections: Retrieval {1,2}, Tools {1},
-- Background {3,4} with sub-collection Web {5}.

CREATE TABLE libraries (libraryID INTEGER PRIMARY KEY, type TEXT NOT NULL, editable INT NOT NULL, filesEditable INT NOT NULL, version INT NOT NULL DEFAULT 0, storageVersion INT NOT NULL DEFAULT 0, lastSync INT NOT NULL DEFAULT 0, archived INT NOT NULL DEFAULT 0);
CREATE TABLE itemTypes (itemTypeID INTEGER PRIMARY KEY, typeName TEXT, templateItemTypeID INT, display INT DEFAULT 1);
CREATE TABLE fields (fieldID INTEGER PRIMARY KEY, fieldName TEXT, fieldFormatID INT);
CREATE TABLE items (itemID INTEGER PRIMARY KEY, itemTypeID INT NOT NULL, dateAdded TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, dateModified TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, clientDateModified TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, libraryID INT NOT NULL, key TEXT NOT NULL, version INT NOT NULL DEFAULT 0, synced INT NOT NULL DEFAULT 0);
CREATE TABLE itemDataValues (valueID INTEGER PRIMARY KEY, value UNIQUE);
CREATE TABLE itemData (itemID INT, fieldID INT, valueID, PRIMARY KEY (itemID, fieldID));
CREATE TABLE creatorTypes (creatorTypeID INTEGER PRIMARY KEY, creatorType TEXT);
CREATE TABLE creators (creatorID INTEGER PRIMARY KEY, firstName TEXT, lastName TEXT, fieldMode INT);
CREATE TABLE itemCreators (itemID INT NOT NULL, creatorID INT NOT NULL, creatorTypeID INT NOT NULL DEFAULT 1, orderIndex INT NOT NULL DEFAULT 0, PRIMARY KEY (itemID, creatorID, creatorTypeID, orderIndex));
CREATE TABLE collections (collectionID INTEGER PRIMARY KEY, collectionName TEXT NOT NULL, parentCollectionID INT DEFAULT NULL, clientDateModified TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, libraryID INT NOT NULL, key TEXT NOT NULL, version INT NOT NULL DEFAULT 0, synced INT NOT NULL DEFAULT 0);
CREATE TABLE collectionItems (collectionID INT NOT NULL, itemID INT NOT NULL, orderIndex INT NOT NULL DEFAULT 0, PRIMARY KEY (collectionID, itemID));
CREATE TABLE itemAttachments (itemID INTEGER PRIMARY KEY, parentItemID INT, linkMode INT, contentType TEXT, charsetID INT, path TEXT, syncState INT DEFAULT 0, storageModTime INT, storageHash TEXT, lastProcessedModificationTime INT);
CREATE TABLE itemNotes (itemID INTEGER PRIMARY KEY, parentItemID INT, note TEXT, title TEXT);
CREATE TABLE itemAnnotations (itemID INTEGER PRIMARY KEY, parentItemID INT NOT NULL, type INTEGER NOT NULL, authorName TEXT, text TEXT, comment TEXT, color TEXT, pageLabel TEXT, sortIndex TEXT NOT NULL, position TEXT NOT NULL, isExternal INT NOT NULL);
CREATE TABLE deletedItems (itemID INTEGER PRIMARY KEY, dateDeleted DEFAULT CURRENT_TIMESTAMP NOT NULL);

INSERT INTO libraries VALUES (1, 'user', 1, 1, 0, 0, 0, 0);

INSERT INTO itemTypes (itemTypeID, typeName) VALUES
  (1, 'annotation'), (3, 'attachment'), (7, 'book'), (8, 'bookSection'), (11, 'conferencePaper'),
  (22, 'journalArticle'), (28, 'note'), (30, 'preprint'), (32, 'report'), (36, 'thesis'), (40, 'webpage');

INSERT INTO fields (fieldID, fieldName) VALUES
  (1, 'title'), (6, 'abstractNote'), (7, 'date'), (8, 'url'), (14, 'pages'), (16, 'extra'),
  (19, 'volume'), (22, 'issue'), (24, 'publisher'), (26, 'DOI'), (30, 'publicationTitle'),
  (36, 'proceedingsTitle'), (37, 'conferenceName'), (59, 'university'), (60, 'thesisType'),
  (69, 'websiteTitle'), (75, 'repository'), (76, 'archiveID'), (77, 'place');

INSERT INTO creatorTypes VALUES (8, 'author'), (10, 'editor'), (2, 'contributor');

INSERT INTO items (itemID, itemTypeID, dateAdded, libraryID, key) VALUES
  (1, 30, '2024-03-01 10:00:00', 1, 'TOOL0001'),
  (2, 11, '2024-03-02 11:00:00', 1, 'DPRX0002'),
  (3, 7,  '2024-03-03 12:00:00', 1, 'BOOK0003'),
  (4, 36, '2024-03-04 13:00:00', 1, 'THES0004'),
  (5, 40, '2024-03-05 14:00:00', 1, 'WEBP0005'),
  (6, 22, '2024-03-06 15:00:00', 1, 'DELE0006'),
  (7, 28, '2024-03-07 16:00:00', 1, 'NOTE0007'),
  (8, 22, '2024-03-08 17:00:00', 1, 'LINK0008'),
  (101, 3, '2024-03-01 10:00:01', 1, 'ATT00001'),
  (102, 3, '2024-03-02 11:00:01', 1, 'ATT00002'),
  (108, 3, '2024-03-08 17:00:01', 1, 'ATT00008'),
  (201, 1, '2024-03-10 09:00:00', 1, 'ANN00201'),
  (202, 1, '2024-03-10 09:05:00', 1, 'ANN00202'),
  (203, 1, '2024-03-10 09:06:00', 1, 'ANN00203');

INSERT INTO itemDataValues (valueID, value) VALUES
  (1, 'External Interfaces Learned from Self-Labelled Text'),
  (2, '2023-02-09 2023-02-09'),
  (3, 'arXiv:9912.11370'),
  (4, 'arXiv'),
  (5, 'https://arxiv.org/abs/9912.11370'),
  (6, 'Language models can call simple tools while they write, and learn to do so from their own annotated text.'),
  (10, 'Two-Tower Models for Open-Domain Passage Search'),
  (11, '2020-11-00 November 2020'),
  (12, 'Proceedings of the 2020 Conference on Empirical Methods in Natural Language Processing (EMNLP)'),
  (13, '10.5555/2020.1857'),
  (14, '6372-6384'),
  (15, 'Association for Computational Linguistics'),
  (20, 'Foundations of Language Technology'),
  (21, '2009'),
  (22, 'Pearson'),
  (23, 'Citation Key: harrow2009foundations
tex.edition: 2'),
  (30, 'Retrieval-Grounded Writing for Thesis Projects'),
  (31, '2025-09-30'),
  (32, 'University of Münster'),
  (33, 'Master''s thesis'),
  (40, 'Typst Documentation'),
  (41, 'https://typst.app/docs/'),
  (42, 'Typst'),
  (43, '2024'),
  (50, 'A Deleted Article'),
  (60, 'Linked File Article'),
  (61, 'Journal of Linked Files'),
  (62, '2021'),
  (63, '29'),
  (64, '9');

INSERT INTO itemData (itemID, fieldID, valueID) VALUES
  (1, 1, 1), (1, 7, 2), (1, 76, 3), (1, 75, 4), (1, 8, 5), (1, 6, 6),
  (2, 1, 10), (2, 7, 11), (2, 36, 12), (2, 26, 13), (2, 14, 14), (2, 24, 15),
  (3, 1, 20), (3, 7, 21), (3, 24, 22), (3, 16, 23),
  (4, 1, 30), (4, 7, 31), (4, 59, 32), (4, 60, 33),
  (5, 1, 40), (5, 8, 41), (5, 69, 42), (5, 7, 43),
  (6, 1, 50),
  (8, 1, 60), (8, 30, 61), (8, 7, 62), (8, 19, 63), (8, 22, 64);

INSERT INTO creators (creatorID, firstName, lastName, fieldMode) VALUES
  (1, 'Xenia', 'Dunsmore', 0), (2, 'Sven', 'Selwyn', 0), (3, 'Dilip', 'Ulverston', 0),
  (4, 'Rosa', 'Ballard', 0), (5, 'Caspar', 'Rothwell', 0),
  (6, 'Mira', 'Harrow', 0), (7, 'Zara', 'Okafor', 0),
  (8, 'Julia', 'Student', 0), (9, '', 'Typst GmbH', 1), (10, 'Ed', 'Itor', 0), (11, 'Lin', 'Ked', 0);

INSERT INTO itemCreators (itemID, creatorID, creatorTypeID, orderIndex) VALUES
  (1, 1, 8, 0), (1, 2, 8, 1), (1, 3, 8, 2),
  (2, 5, 8, 1), (2, 4, 8, 0),
  (3, 6, 8, 0), (3, 7, 8, 1), (3, 10, 10, 2),
  (4, 8, 8, 0),
  (5, 9, 8, 0),
  (8, 11, 8, 0);

INSERT INTO collections (collectionID, collectionName, parentCollectionID, libraryID, key) VALUES
  (1, 'Retrieval', NULL, 1, 'COLL0001'),
  (2, 'Tools', NULL, 1, 'COLL0002'),
  (3, 'Background', NULL, 1, 'COLL0003'),
  (4, 'Web', 3, 1, 'COLL0004');

INSERT INTO collectionItems (collectionID, itemID, orderIndex) VALUES
  (1, 1, 0), (1, 2, 1), (2, 1, 0), (3, 3, 0), (3, 4, 1), (4, 5, 0), (1, 6, 2);

INSERT INTO itemAttachments (itemID, parentItemID, linkMode, contentType, path) VALUES
  (101, 1, 1, 'application/pdf', 'storage:Dunsmore et al. - 2023 - Gadget.pdf'),
  (102, 2, 0, 'application/pdf', 'storage:Ballard - 2020 - Dune.pdf'),
  (108, 8, 2, 'application/pdf', '/nonexistent/Linked File Article.pdf');

INSERT INTO itemNotes (itemID, parentItemID, note, title) VALUES (7, NULL, '<p>A standalone note</p>', 'A standalone note');

-- Highlight (yellow) on page 1, underline (green) on page 2, image (blue) on page 1.
-- Positions are PDF user space (bottom-left origin) like Zotero stores them.
INSERT INTO itemAnnotations (itemID, parentItemID, type, authorName, text, comment, color, pageLabel, sortIndex, position, isExternal) VALUES
  (201, 101, 1, NULL, 'Language models exhibit remarkable abilities', 'Key claim', '#ffd400', '1', '00000|000100|00092', '{"pageIndex":0,"rects":[[72,690,300,702]]}', 0),
  (202, 101, 5, NULL, 'teach themselves to use tools', NULL, '#5fb236', '2', '00001|000010|00100', '{"pageIndex":1,"rects":[[72,600,250,612],[72,586,180,598]]}', 0),
  (203, 101, 3, NULL, NULL, 'Figure 1', '#2ea8e5', '1', '00000|000200|00300', '{"pageIndex":0,"rects":[[100,300,400,500]]}', 0);

INSERT INTO deletedItems (itemID) VALUES (6);
