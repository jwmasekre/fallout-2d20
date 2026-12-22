-- 5.4.0: the specific materials of a recipe, for parties that play with
-- specific junk. Empty for now: a recipe without rows here uses the
-- placeholder in crates/core/src/recipe_junk.rs. No foreign key: an Ammosmith
-- recipe's id is the ammunition's, below zero.
CREATE TABLE recipe_materials (
  "recipe_id" INTEGER NOT NULL,
  "material" TEXT NOT NULL, -- by name, as in character_materials
  "quantity" INTEGER NOT NULL CHECK (quantity > 0),
  PRIMARY KEY (recipe_id, material)
);
