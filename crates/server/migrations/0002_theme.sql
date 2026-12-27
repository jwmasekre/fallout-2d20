-- 8.5.1: the colors of the pages, as in accounts::THEMES; NULL for the first
ALTER TABLE users ADD COLUMN theme TEXT;
