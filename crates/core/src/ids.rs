//! Database ids the rules depend on. These come from the populated db
//! (checked against `fallout_2d20.db`), not from the spec text.

pub mod origin {
    pub const GHOUL: i64 = 2;
    pub const SUPER_MUTANT: i64 = 3;
    pub const MISTER_HANDY: i64 = 4;
    pub const PROTECTRON: i64 = 9;
    pub const ROBOBRAIN: i64 = 10;
    pub const SECURITRON: i64 = 11;
    pub const GEN3_SYNTH: i64 = 12;
    pub const ASSAULTRON: i64 = 14;
    pub const NIGHTKIN: i64 = 16;
}

/// (`trait` is a keyword, hence `traits`.)
pub mod traits {
    pub const CHAIN_THAT_BINDS: i64 = 1;
    /// "Necrotic Post-Human", the ghoul trait.
    pub const GHOUL: i64 = 2;
    pub const FORCED_EVOLUTION: i64 = 3;
    pub const MISTER_HANDY_ROBOT: i64 = 4;
    pub const EDUCATED: i64 = 5;
    pub const FAST_SHOT: i64 = 6;
    pub const GIFTED: i64 = 7;
    pub const HEAVY_HANDED: i64 = 8;
    pub const SMALL_FRAME: i64 = 9;
    /// The trait literally named "Perk": one additional perk.
    pub const EXTRA_PERK: i64 = 10;
    pub const VAULT_KID: i64 = 11;
    pub const UNITED_WE_STAND: i64 = 12;
    pub const GOOD_NATURED: i64 = 13;
    pub const PROTECT_OR_DESTROY: i64 = 18;
    pub const ROBOBRAIN_ROBOT: i64 = 19;
    pub const MK_I_SECURITRON: i64 = 20;
    pub const MORE_THAN_HUMAN: i64 = 21;
    pub const RAD_SPONGE: i64 = 22;
    pub const DESIGNED_FOR_THE_FRONTLINE: i64 = 23;
    pub const CHAIN_THAT_BREAKS: i64 = 24;
    pub const STEALTH_BOY_ADDICT: i64 = 25;
    pub const NOMAD: i64 = 27;
}

pub mod perk {
    pub const ACTION_BOY_GIRL: i64 = 1;
    pub const DODGER: i64 = 27;
    pub const HEALER: i64 = 40;
    pub const CHEM_RESISTANT: i64 = 20;
    pub const LEAD_BELLY: i64 = 50;
    pub const PARTY_BOY_GIRL: i64 = 65;
    pub const ADRENALINE_RUSH: i64 = 3;
    pub const BARBARIAN: i64 = 8;
    pub const BLACK_WIDOW_LADY_KILLER: i64 = 12;
    pub const CAUTIOUS_NATURE: i64 = 18;
    pub const DARING_NATURE: i64 = 25;
    pub const INTENSE_TRAINING: i64 = 45;
    pub const IRON_FIST: i64 = 46;
    pub const LIFE_GIVER: i64 = 51;
    pub const NINJA: i64 = 61;
    pub const RAD_RESISTANCE: i64 = 73;
    pub const REFRACTOR: i64 = 74;
    pub const SKILLED: i64 = 83;
    pub const SNAKEATER: i64 = 87;
    pub const STRONG_BACK: i64 = 91;
    pub const TAG: i64 = 92;
    pub const TOUGHNESS: i64 = 94;
    pub const MECHANICAL_MENACE_CLASS_FREAK: i64 = 110;
    pub const EVASIVE: i64 = 167;
    pub const BASHER: i64 = 9;
    pub const BIG_LEAGUES: i64 = 11;
    pub const COMMANDO: i64 = 22;
    pub const DEMOLITION_EXPERT: i64 = 26;
    pub const GUNSLINGER: i64 = 38;
    pub const INSPIRATIONAL: i64 = 44;
    pub const LASER_COMMANDER: i64 = 49;
    pub const NERD_RAGE: i64 = 59;
    pub const PIERCING_STRIKE: i64 = 69;
    pub const PYROMANIAC: i64 = 70;
    pub const RIFLEMAN: i64 = 76;
    pub const SHOTGUN_SURGEON: i64 = 82;
    pub const SIZE_MATTERS: i64 = 84;
    pub const LOCK_AND_LOAD: i64 = 109;
    pub const GLADIATOR: i64 = 126;
    pub const INCISOR: i64 = 127;
    pub const PACK_RAT: i64 = 129;
    pub const ARCHER: i64 = 132;
    pub const BOW_BEFORE_ME: i64 = 133;
    pub const IRONCLAD: i64 = 144;
    pub const LICENSED_PLUMBER: i64 = 160;
    pub const JUNK_SHIELD: i64 = 172;
    pub const FUNKY_DUDS: i64 = 188;
    pub const IN_SHINING_ARMOR: i64 = 200;
    // 8.26.0
    pub const ADAMANTIUM_SKELETON: i64 = 2;
    pub const AWARENESS: i64 = 7;
    pub const BLITZ: i64 = 14;
    pub const ENTOMOLOGIST: i64 = 29;
    pub const FAST_METABOLISM: i64 = 30;
    pub const HUNTER: i64 = 42;
    pub const MISTER_SANDMAN: i64 = 56;
    pub const MOVING_TARGET: i64 = 57;
    pub const NUCLEAR_PHYSICIST: i64 = 62;
    pub const COVERT_OPERATOR: i64 = 100;
    pub const NOCTURNAL_FORTITUDE: i64 = 111;
    pub const PHARMACIST: i64 = 113;
    pub const REJUVENATED: i64 = 116;
    pub const BLOCKER: i64 = 124;
    pub const BULLET_SHIELD: i64 = 125;
    pub const STURDY_FRAME: i64 = 131;
    pub const CRACK_SHOT: i64 = 135;
    pub const GLOW_SIGHT: i64 = 137;
    pub const COLA_NUT: i64 = 140;
    pub const FIREPROOF: i64 = 142;
    pub const GHOULISH: i64 = 143;
    pub const RADICOOL: i64 = 146;
    pub const REVENANT: i64 = 147;
    pub const BLOODSUCKER: i64 = 151;
    pub const HAPPY_GO_LUCKY: i64 = 154;
    pub const OVERLY_GENEROUS: i64 = 156;
    pub const STABILIZED: i64 = 163;
    pub const GOAT_LEGS: i64 = 168;
    pub const FOLLOW_THROUGH: i64 = 187;
    pub const SIZZLING_STYLE: i64 = 195;
    pub const WHAT_RADS: i64 = 197;
    pub const OLD_WORLD_GOURMET: i64 = 202;
    pub const ATTACK_OF_THE_FISHMEN: i64 = 206;
    pub const RISE_OF_THE_MUTANTS: i64 = 207;
    pub const ATTACK_OF_THE_METAL_MEN: i64 = 208;
    pub const CURSE_OF_THE_BURNED: i64 = 211;
    pub const SURROUNDED_BY_THE_DEAD: i64 = 215;
    pub const TRIM_THE_FAT: i64 = 252;
    pub const TALK_YOURSELF_SOBER: i64 = 254;
    pub const BEWARE_THE_MAN_HANDLER: i64 = 256;
    pub const I_MARRIED_A_ROBOT: i64 = 258;
    // learned from magazines (8.4.0)
    pub const MAD_RUSSIANS_REVENGE: i64 = 209;
    pub const STARLET_SNIPER: i64 = 210;
    pub const GIANT_INSECTS_INVADE: i64 = 212;
    pub const DEADLY_LASERS: i64 = 213;
    pub const SCIENCE_GONE_MAD: i64 = 214;
    pub const LIFE_LONG_BEST_FRIENDS: i64 = 250;
    pub const NUKE_THE_MAN: i64 = 251;
    pub const ADVICE_FROM_MARRIED_MEN: i64 = 255;
}
