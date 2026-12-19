-- 0024_alcohol
-- Alcoholic drinks are addictive: roll a combat die per alcoholic drink
-- this session; two or more Effects is Alcohol Addiction. A drink is
-- alcoholic when its effects list "Alcoholic". Safe to run twice.
INSERT INTO addiction_types (name, eff, permanent, sourcebook_id)
SELECT 'Alcohol Addiction',
       'Increase the difficulty of CHA and AGI tests by +1 while not under the effects of an alcoholic drink.',
       0, 1
WHERE NOT EXISTS (SELECT 1 FROM addiction_types WHERE name = 'Alcohol Addiction');
UPDATE consumables
SET addiction = 2, addiction_type = (SELECT id FROM addiction_types WHERE name = 'Alcohol Addiction')
WHERE eff LIKE '%"Alcoholic"%';
