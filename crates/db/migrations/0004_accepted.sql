-- 0004_accepted
-- Characters are saved page by page while they are being created. `accepted`
-- marks the ones that went through the review page. Everything that already
-- exists is complete.

ALTER TABLE characters ADD COLUMN accepted INTEGER NOT NULL DEFAULT 0 CHECK (accepted IN (0, 1));
UPDATE characters SET accepted = 1;
