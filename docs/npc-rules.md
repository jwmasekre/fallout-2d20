# NPC rules (source material for the 2.2.0 builder and 2.3.0 companions)

Transcribed from the user's screenshots so the details survive.

## Core rulebook: NPC structure

**Kinds**: creatures (simplified stats: Body / Mind, Melee / Guns / Other) and characters (full SPECIAL and skills).

**Types**: Normal (default). Mighty and Legendary are creature types; Notable and Major are character types. Minion appears in later books (HP 1).

**Keywords**: no rules effect; common ones are Human, Raider, Brotherhood, Ghoul, Super Mutant, Robot, Mutated, Mammal, Lizard, Insect.

**Reactions**: Allies (AP they generate goes to the group pool), Enemies, Bystanders.

**XP by level**:

| Level | Normal | Mighty / Notable | Legendary / Major |
|---|---|---|---|
| 1 | 10 | 20 | 30 |
| 2 | 17 | 34 | 51 |
| 3 | 24 | 48 | 72 |
| 4 | 31 | 62 | 93 |
| 5 | 38 | 76 | 114 |
| 6 | 45 | 90 | 135 |
| 7 | 52 | 104 | 156 |
| 8 | 60 | 120 | 180 |
| 9 | 67 | 134 | 201 |
| 10 | 74 | 148 | 222 |
| 11 | 81 | 162 | 243 |
| 12 | 88 | 176 | 264 |
| 13 | 95 | 190 | 185 (misprint; 3 x 95 = 285) |
| 14 | 102 | 204 | 306 |
| 15 | 109 | 218 | 327 |
| 16 | 116 | 232 | 348 |
| 17 | 123 | 246 | 369 |
| 18 | 130 | 260 | 390 |
| 19 | 137 | 274 | 411 |
| 20 | 144 | 288 | 432 |
| 21+ | +7 per level | +14 per level | +21 per level |

Mighty / Notable are worth double, Legendary / Major triple. Enemy NPCs at 0 HP are dead unless the attacker chooses otherwise; Major characters start dying like PCs (END + Survival tests).

**Other rewards**: ammo (loot table p.200), butchery, caps (Wealth: roll that many d20), chems and consumables, junk (1CD, or 2CD for scavengers; one junk item per Effect), salvage.

**Grouped NPCs**: 2-5 identical NPCs take one turn; one attempts the test and each other assists. Attacks: +1CD damage per NPC beyond the first. Targeted and injured individually; excess damage doesn't carry over.

**NPCs and ammunition**: no ammo tracking; can't spend ammo for damage or Burst. Once per combat an NPC may "let rip": +CD equal to the weapon's Fire Rate (twice it for Gatling) and Burst for free.

### Creatures
- Body and Mind: 4-12. A Normal creature's Body + Mind = 8 + half its level (rounded up), neither below 4. Mighty: +2 to Body or Mind. Legendary: +2 to both.
- Skills: Melee (always), Guns (or "-": no ranged attacks), Other. Melee and Guns are tag skills. Attack TN = Body + skill.
- Defense: normally 1.
- Initiative: Body + Mind.
- HP: Body + Level (base). Mighty x2, Legendary x3, applied after all other modifiers (Big: +1 HP per level, Defense -1 (min 1), crits only on 7+. Little: HP = Body + half level rounded up, Defense +1, slain by any injury).
- DR, attacks (TN, damage, type, effects, qualities), special abilities, inventory. Ranged attacks don't track ammo.

### Characters
- SPECIAL 4-10 each. Total = 35 (Normal) / 42 (Notable) / 49 (Major) + half level rounded up. Normal characters have no Luck points; Notable have half LCK rounded up; Major have LCK.
- Skills 0-5. Tag skills: 2 (Normal) / 3 (Notable) / 4 (Major), each starting at 2. Then extra points = INT + level.
- Derived as for PCs (p.47): Defense, Initiative (PER + AGI), Melee Damage, Carry Weight. Notable +2 Initiative, Major +4.
- HP = END + level. Notable + LCK; Major + 2 x LCK.
- Special abilities can include copies of PC perks.

(The Initiative and HP "mismatches" in data-gaps section G for Notable / Major characters are mostly these bonuses.)

### Leveling up NPCs
Per level gained:
- +1 to an attribute for every odd-numbered level gained (adjust derived stats).
- Characters: +1 to a skill per level.
- +1 HP per level (adjusted for Big / Little).
- Creatures: +1CD to one attack per 2 levels; +1 to one DR type on all locations per 2 levels.
- Characters: per 2 levels, upgrade a weapon to a higher rarity (or add a mod); per 2 levels, upgrade one armor / clothing item (or add a mod); +1 Wealth per 3 levels.

### Followers and companions (core)
Allied NPCs act before or after their controlling PC, do needed minor actions for free, and take no major action except Assist unless commanded (Command is a major action).

## Settler's Guide: companions (for 2.3.0)

- One companion per character (e.g. from the Dogmeat perk). Follows orders it can understand.
- Tests: treated as a PC in the group (can buy d20s with AP); the owner may assist with CHA + Speech. Companions can assist the owner where it makes sense.
- At 0 HP: defeated, not dying; back to 1 HP after the fight. Optional "Killing Companions": they suffer injuries and die like PCs.
- Combat: same Initiative as the owner, acts in the owner's turn. Free minor actions. Major actions only at difficulty 0 and without rolling (0 successes) unless directed with the Command an NPC major action; may Assist. If the owner is dying, the owner controls the companion for the scene.
- Levels: same as the owner's character.
  - Creature companions: +1 Body or Mind at 3rd level and every odd level after; +1 HP per level and per Body increase. Perk at 5 and every 5.
  - Character companions: +1 SPECIAL at 3rd and every odd level; each level +1 HP (plus END increases) and +1 skill. Perk at 5 and every 5. Use gear like PCs.
- Companion perks: A Sense for Danger, Aggressive, Coordinated, Fierce Loyalty, Find the Hidden Path, Forager, Helpful Awareness, Indefatigable, Judge of Character, Mighty Beast, Pack Hunter, Ready to Fight, Soulful Eyes, Swift Runner, Teamwork, Tough Old Beast, Tracker (full text in the screenshots; to be loaded as data with 2.3.0).

## Settler's Guide: automatrons

**Robot Workbench**: 18 common, 36 uncommon, 6 rare materials; 4 days; Robotics Expert 1; Repair; Uncommon.

**Building**: parts are head, torso, arms, legs. One INT + Science test builds any number of parts (difficulty = highest part Complexity), 1 hour per part (2 AP halves it). Common recipes for anyone, uncommon via perks, rare from schematics. A head and torso are required; plating and mods are separate. Default personalities (Assaultron, Mister Handy, Protectron, Sentry Bot) unless reprogrammed with Robotics Expert 3 (INT + Science, difficulty = head Complexity, -1 with Hacker).

**Special abilities**: all have Robot. No legs: Immobile (no Move; with arms can crawl anywhere in Medium as a major action). Mister Handy Thruster: Jet Propulsion. 3 Mister Handy Eye Stalks: 360 Vision. Self-Destruct (some torsos, GM's call): Body + Melee, 6CD Physical, Blast, destroys the robot.

**Torso** (Body, carry weight):

| Part | Complexity | Perks | Rarity | Body | Carry |
|---|---|---|---|---|---|
| Mister Handy Torso | 4 | Robotics Expert 1 | Uncommon | 5 | 150 |
| Protectron Torso | 4 | Robotics Expert 1 | Uncommon | 5 | 225 |
| Assaultron Torso | 5 | Robotics Expert 2 | Uncommon | 9 | 150 |
| Robobrain Torso | 6 | Robotics Expert 2, Science! 1 | Rare | 6 | 150 |
| Sentry Bot Torso | 7 | Armorer 1, Robotics Expert 3, Science! 2 | Rare | 10 | 225 |

Mister Handy torso: three arm slots, only Mister Handy eye stalks as heads.

**Legs**:

| Part | Complexity | Perks | Rarity |
|---|---|---|---|
| Mister Handy Thruster | 4 | Robotics Expert 1 | Uncommon |
| Protectron Legs | 3 | Robotics Expert 1 | Uncommon |
| Assaultron Legs | 5 | Robotics Expert 2 | Uncommon |
| Robobrain Treads | 5 | Robotics Expert 2, Science! 1 | Uncommon |
| Sentry Legs | 6 | Armorer 1, Robotics Expert 3 | Rare |

**Head** (Mind, Other):

| Part | Complexity | Perks | Rarity | Mind | Other |
|---|---|---|---|---|---|
| Protectron Head | 4 | Robotics Expert 1 | Uncommon | 5 | 2 |
| Mister Handy Eye Stalk | 4 | Robotics Expert 1, Science! 1 | Uncommon | 7 | 3 |
| Assaultron Head | 6 | Robotics Expert 2, Science! 1 | Uncommon | 6 | 4 |
| Assaultron Head Laser | 7 | Robotics Expert 2, Science! 2 | Rare | 6 | 4 |
| Robobrain Head | 6 | Robotics Expert 2, Science! 3 | Rare | 7 | 3 |
| Sentry Bot Head | 6 | Armorer 1, Robotics Expert 2, Science! 2 | Rare | 6 | 4 |

Assaultron Head Laser includes the Assaultron head laser weapon (Settler's p.92); Robobrain Head includes a mesmetron (p.93).

**Arms** (Melee, Guns; one hard point each, hand by default, can take Small Guns, Big Guns, Energy or Melee weapons):

| Part | Complexity | Perks | Rarity | Melee | Guns |
|---|---|---|---|---|---|
| Protectron Arm | 4 | Robotics Expert 1 | Uncommon | 2 | 2 |
| Mister Handy Arm | 5 | Robotics Expert 1 | Uncommon | 3 | 1 |
| Assaultron Arm | 5 | Robotics Expert 2 | Uncommon | 5 | 5 |
| Robobrain Arm | 5 | Robotics Expert 2, Science! 1 | Rare | 5 | 4 |
| Sentry Bot Arm | 6 | Armorer 1, Robotics Expert 3, Science! 1 | Rare | 4 | 5 |

**Arm attachments**: Buzz Saw (3, Blacksmith 1, Repair), Construction Claw (3, Blacksmith 1, Repair), Cryojet (4, Robotics Expert 1 + Science! 1, Science), Drill (3, Blacksmith 2, Repair), Vice Grip (4, Blacksmith 3, Repair); mods Shock Mod and Stun Mod (4, Robotics Expert 2 + Science! 1, Science). All Uncommon.

**Robot armor**: core rulebook p.146 (crafting p.221), installed with Repair.

**Completing the robot (NPC stats)**:
- Type Robot; Level = ((Mind + Body) - 8) x 2. No extra keywords.
- Body from the torso; Mind and Other from the head; Melee and Guns from the arms (per arm when they differ, using the rank of the arm holding the weapon). Melee and Guns are tag skills.
- Defense 1; Initiative = Body + Mind; HP = Body + Level.
- DR from the plating on each part.
- Attacks from the weapons it wields (Melee for melee, Guns for ranged; no ammo tracking).
- Special abilities from its parts; inventory as given.

**Player character robots** (robot origins swapping parts): can't swap the head; SPECIAL and skills unchanged by torso / arms; carry weight from the torso; keep the Robot ability; Mister Handy Thruster gives Jet Propulsion; no legs = Immobile; 3 eye stalks = 360 Vision; weapons that can't be in a claw or hand stop that arm manipulating things.

## Settler's Guide: individual reputation (companions and recurring NPCs)

Same rules as faction reputation, per NPC. A PC starts at rank 2 with a companion. When convincing / persuading / interacting with the companion, the PC may use ATTRIBUTE + Reputation rank in place of a skill.

Reputation test at a milestone with some downtime. Positive influences: completed a quest for them; acted in line with their values; killed their enemy; gave them gear or supplies that suit their skills. Negative: failed a quest for them; acted against their values; sided with their enemies; killed (or let die) someone close to them; stole from them; ignored a promise. **Each negative influence increases the complication range by 1.**

| Rank | Meaning |
|---|---|
| 0 Hostile | Leaves and works against you; may attack the party. CHA + Speech or Barter tests with them +2 difficulty. |
| 1 Cautious | Follows but questions; complications on CHA + Speech tests can mean refusing commands, looking for a way out, or forcing a reputation test. |
| 2 Neutral | Default when gained. |
| 3 Friendly | Shares supplies, helps proactively. |
| 4 Trusting | Won't disobey or act against you; can be talked around. |
| 5 Allied | Will follow you anywhere; you may change one of their views. CHA + Speech tests they assist are -1 difficulty (min 1). |

## Settler's Guide: converting human settlers

- **Super Mutant**: keywords "Mutated Human". CHA and INT max 6, points moved to other SPECIAL. +2 STR and END. Skills at 5 drop by 1, redistributed (none above 4). Immune to Poison and Radiation. Barbarian.
- **Third generation synth**: keywords "Robotic Synth". Upgrade to a Major character (core p.337). Synth component in inventory. +1 to all location DRs. Immune to Poison and Radiation. Robot and Third Generation Synth abilities. +1 STR, PER, INT.
- **Ghoul**: keywords "Mutated Human". Immune to Poison and Radiation. Ghoul ability. Unarmed melee attacks do Radiation damage.

## Wanderer's Guide: promoting NPCs

**Normal creature -> Legendary**: level unchanged, XP x3. +2 Body and Mind (update HP, Initiative, attacks). HP x3. Keep abilities, add one Legendary ability. Inventory: one Legendary weapon (p.96) or armor (p.104): make a carried item Legendary, or roll d20 (1-10 armor loot table core p.201, 11-15 ranged weapons p.204, 16-20 melee p.205) and give it a Legendary property.

**Mighty creature -> Legendary**: XP x1.5. +2 to the lower of Body / Mind. HP x1.5. One Legendary ability; same inventory rule.

**Normal character -> Major**: XP x3; give a unique name. +14 SPECIAL points (e.g. +2 each). Luck points = LCK. Two more tag skills at 2 (plus INT-increase skill points). Recheck derived stats; Initiative +4. Max HP + 2 x LCK. Add one Legendary ability or two perks. Inventory: optional upgrades plus one Legendary weapon or armor (adjust attacks / DR).

**Notable character -> Major**: XP x1.5. +7 SPECIAL (e.g. +1 each). Luck points = LCK. One more tag skill. Initiative +2. Max HP + LCK. One Legendary ability or one perk. Same inventory rule.

**Bespoke foes**: core p.337 builds NPCs of any level. Lower-level versions of big threats: halve the level (round up) and make it Mighty, or a third of the level (round up) and make it Legendary (e.g. level 6 Mighty or level 4 Legendary deathclaw).

## Wanderer's Guide: Legendary abilities

Each has an Effect (always) and a Mutation: the creature mutates the first time it drops below half its max HP, immediately takes an extra turn, and gains the Mutation for the rest of the scene. It can't mutate twice even if healed above half.

- **Cruel**: gains 1 Luck point per critical hit it inflicts. *Mutation*: all attacks gain Vicious (+2CD if already Vicious).
- **Explosive**: no normal effect. *Mutation*: melee attacks gain Radioactive; at 0 HP it explodes for 12CD Radioactive Energy damage to everything within Close; salvage / butchery +2 difficulty.
- **Legendary Damage**: one attack +3CD; if ranged with Fire Rate 1+, one more Let Rip per scene. *Mutation*: extra major action with that attack costs 1 AP and no difficulty increase if also an attack; regains one Let Rip.
- **Legendary Proficiency** (characters only): one tag skill gets 1 automatic success. *Mutation*: 2 automatic successes.
- **Radioactive**: immune to Radiation; melee attacks gain Radioactive. *Mutation*: anyone starting their turn within Close takes 5CD Piercing 1 Radiation.
- **Rage Heal**: regains 3 HP at the start of its turns. *Mutation*: heals to max.
- **Scarred**: +2 Physical and Energy DR. *Mutation*: roll 1CD per injury, remove it on an Effect; +2 more Physical and Energy DR.
- **Stalker**: 1 automatic success on Sneak; Initiative +2; Defense +1 in shadow / concealment. *Mutation*: invisible as with a Stealth Boy.
- **Toxic**: melee attacks gain Persistent (Poison) plus one of Radioactive, Stun or Vicious (applies to the persistent damage too). *Mutation*: anyone within Reach at the start of its turn takes 5CD Poison with that effect.
- **Tyrant**: accompanied by Normal creatures of its type: 1 if same level, 2 if one or two levels lower, 3 if three or more lower. *Mutation*: the same number again arrive as reinforcements.

## Wanderer's Guide: creature templates (one per creature)

- **Alpha** (creatures only): +1 level: +1 Body or Mind, +1 to one skill, adjust Initiative, +1 HP (+2 if Body rose), +1 to one DR type on all locations or +1CD to one attack. Gains Aggressive and Leader of the Pack (Normal creatures of its kind and lower level within Close re-roll 1d20 on all tests while it lives).
- **Glowing** (not robots): Glowing (2CD Radiation to anyone within Reach at the start of each of its turns; melee attacks gain Radioactive, or +2 Radiation per Effect if already Radioactive) and Immune to Radiation.
- **Rabid** (not robots): Feral; Rabid (melee attacks gain Persistent (Poison); Poison damage from it counts as two disease exposures, core p.193).
- **Scorched** (non-mutated human characters or non-robot creatures): characters' CHA and INT become 1, 0 Luck points, lose all skill ranks except Athletics, Melee Weapons, Sneak, Survival, Unarmed (tags moved to those); creatures' Body / Mind unchanged. Melee weapons still usable, no ranged weapons (natural ranged attacks OK); attacks count as disease exposure. Gains Scorched.
- (Core p.393's ghoul character sidebar is the basic template example.)
