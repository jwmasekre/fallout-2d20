-- 5.3.0: specific junk. junk_c / junk_u / junk_r stay the totals; this is
-- what part of them is known to be something, by its Wanderer's Guide name.
-- It is kept when a party goes back to generic junk.
CREATE TABLE character_materials (
  "character_id" TEXT NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
  "material" TEXT NOT NULL, -- fallout_core::junk::Material::name
  "quantity" INTEGER NOT NULL,
  PRIMARY KEY (character_id, material)
);
ALTER TABLE parties ADD COLUMN specific_junk INTEGER NOT NULL DEFAULT 0;
