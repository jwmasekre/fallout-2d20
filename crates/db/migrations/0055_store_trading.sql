-- 3.7.0: players shopping.
ALTER TABLE stores ADD COLUMN "visible" INTEGER NOT NULL DEFAULT 0; -- players in a hosted game see it
ALTER TABLE stores ADD COLUMN "free" INTEGER NOT NULL DEFAULT 0; -- they buy without the GM's approval
-- the keeper's CHA + Barter; a trader's (core p. 395-396) to begin with
ALTER TABLE stores ADD COLUMN "haggle_target" INTEGER NOT NULL DEFAULT 13;
ALTER TABLE stores ADD COLUMN "haggle_critical" INTEGER NOT NULL DEFAULT 1;
ALTER TABLE stores ADD COLUMN "master_trader" INTEGER NOT NULL DEFAULT 1; -- one automatic success
ALTER TABLE stores ADD COLUMN "rev" INTEGER NOT NULL DEFAULT 0; -- goes up with every change
