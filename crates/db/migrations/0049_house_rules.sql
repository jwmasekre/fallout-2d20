-- 3.1.0: the table's own rules, shown in the rules reference beside the
-- official ones (which are in the program and are never changed by these).

CREATE TABLE house_rules (
  "id" INTEGER PRIMARY KEY,
  "section" TEXT NOT NULL, -- fallout_core::rules::Section::key
  "about" TEXT, -- the official rule this one changes, if any
  "title" TEXT NOT NULL,
  "text" TEXT NOT NULL
);
