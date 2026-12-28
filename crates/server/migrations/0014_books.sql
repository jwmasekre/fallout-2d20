-- 8.25.0: who may open the GM's sourcebook PDFs (a GM always may), and page
-- offsets that aren't the usual ones (fallout_core::books).
ALTER TABLE users ADD COLUMN books INTEGER NOT NULL DEFAULT 0;
CREATE TABLE book_offsets (
  book_id INTEGER PRIMARY KEY,
  page_offset INTEGER NOT NULL
);
