-- 0020_targeting
-- Targeting (Annabelle, New Vegas) has no rules text in the book; it is
-- read as the core Targeting Computer sight. Safe to run twice.
UPDATE qualities
SET description = 'When you Aim at a target, the target does not benefit from being in cover, and the bonus for aiming applies to the next attack on any subsequent turn during the scene (as the Targeting Computer sight)'
WHERE name = 'Targeting';
