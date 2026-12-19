-- 0009_fix_mod_perk_ids
-- The perk requirements on weapon mods and apparel mods were filled in when
-- perk ids were one lower, so every one pointed at the perk before the right
-- one (Improved barrel -> Robotics Expert instead of Science, Powerful
-- receiver -> Gun Fu instead of Gun Nut, apparel mods -> Aquaboy instead of
-- Armorer). This moves each up by one, in a single statement per table so
-- no row is moved twice.
--
-- Each table is only changed while its known-wrong row is still wrong (the
-- Improved barrel needing Robotics Expert; the Hardened apparel mod needing
-- Aquaboy/Aquagirl), so a database that is already right is left alone.
-- The Laser RCW Recycler row (added in 0008 with the right perk) is skipped.

UPDATE weapon_mod_perks
SET perk_id = perk_id + 1
WHERE mod_id <> COALESCE((SELECT id FROM weapon_mods WHERE name = 'Laser RCW Recycler'), -1)
  AND EXISTS (
    SELECT 1 FROM weapon_mod_perks p
    JOIN weapon_mods m ON m.id = p.mod_id
    JOIN perks k ON k.id = p.perk_id
    WHERE m.name = 'Improved' AND m.slot = 2 AND k.name = 'Robotics Expert'
  );

UPDATE apparel_mod_perks
SET perk_id = perk_id + 1
WHERE EXISTS (
    SELECT 1 FROM apparel_mod_perks p
    JOIN apparel_mods m ON m.id = p.mod_id
    JOIN perks k ON k.id = p.perk_id
    WHERE m.id = 3 AND m.name = 'Hardened' AND k.name = 'Aquaboy/Aquagirl'
  );
