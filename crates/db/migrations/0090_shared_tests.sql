-- 8.18.0: extended tests on the web too. Their number is this database's own,
-- so each also has an id that's the same everywhere.
ALTER TABLE extended_tests ADD COLUMN "uid" TEXT;
UPDATE extended_tests SET uid = lower(hex(randomblob(16)));
CREATE UNIQUE INDEX idx_extended_tests_uid ON extended_tests (uid);
