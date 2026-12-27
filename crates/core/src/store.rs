//! Storefronts (3.6.0): what a store of a type and size sells, its caps, and
//! rolling its stock. Settler's Guide p. 49-50, core rulebook p. 85.

use crate::junk::Material;
use std::collections::HashMap;

use crate::dice_pool::{combat_dice, combat_total};
use crate::loot::LootTables;
use crate::{roll_quantity, Rng};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreKind {
    General,
    Armor,
    Weapons,
    Food,
    Clothing,
    Medical,
}

impl StoreKind {
    pub const ALL: [StoreKind; 6] =
        [StoreKind::General, StoreKind::Armor, StoreKind::Weapons, StoreKind::Food, StoreKind::Clothing, StoreKind::Medical];

    pub fn key(self) -> &'static str {
        match self {
            StoreKind::General => "general",
            StoreKind::Armor => "armor",
            StoreKind::Weapons => "weapons",
            StoreKind::Food => "food",
            StoreKind::Clothing => "clothing",
            StoreKind::Medical => "medical",
        }
    }

    pub fn from_key(key: &str) -> Option<StoreKind> {
        StoreKind::ALL.into_iter().find(|k| k.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            StoreKind::General => "general goods",
            StoreKind::Armor => "armor",
            StoreKind::Weapons => "weapons and ammo",
            StoreKind::Food => "food and drink",
            StoreKind::Clothing => "clothing",
            StoreKind::Medical => "medical",
        }
    }

    /// Does this type of store deal in it?
    pub fn sells(self, g: &Good) -> bool {
        match self {
            StoreKind::General => true,
            // armor, power armor, robot armor and their mods
            StoreKind::Armor => (g.kind == "apparel" && matches!(g.class, 4..=6)) || g.kind == "apparel_mods",
            StoreKind::Weapons => matches!(g.kind.as_str(), "weapons" | "ammo" | "weapon_mods"),
            StoreKind::Food => g.kind == "consumables" && matches!(g.class, 2 | 3),
            StoreKind::Clothing => g.kind == "apparel" && matches!(g.class, 1..=3),
            StoreKind::Medical => g.kind == "consumables" && g.class == 1,
        }
    }

    /// The loot tables its stock is rolled on.
    fn tables(self) -> &'static [&'static str] {
        match self {
            StoreKind::General => &[
                "core_ammo", "core_armor", "core_clothing", "core_food", "core_beverages", "core_chems", "core_ranged",
                "core_melee", "core_thrown", "core_oddities",
            ],
            StoreKind::Armor => &["core_armor"],
            StoreKind::Weapons => &["core_ranged", "core_melee", "core_thrown", "core_ammo", "core_ammo"],
            StoreKind::Food => &["core_food", "core_beverages"],
            StoreKind::Clothing => &["core_clothing"],
            StoreKind::Medical => &["core_chems"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StoreSize {
    Merchant,
    Stand,
    Shop,
    Emporium,
}

impl StoreSize {
    pub const ALL: [StoreSize; 4] = [StoreSize::Merchant, StoreSize::Stand, StoreSize::Shop, StoreSize::Emporium];

    pub fn number(self) -> i64 {
        self as i64
    }

    pub fn from_number(n: i64) -> Option<StoreSize> {
        StoreSize::ALL.into_iter().find(|s| s.number() == n)
    }

    pub fn name(self, kind: StoreKind) -> &'static str {
        match (self, kind) {
            (StoreSize::Merchant, _) => "traveling merchant",
            (StoreSize::Stand, StoreKind::Medical) => "first aid station",
            (StoreSize::Shop, StoreKind::Medical) => "clinic",
            (StoreSize::Emporium, StoreKind::Medical) => "surgery center",
            (StoreSize::Stand, _) => "stand",
            (StoreSize::Shop, _) => "shop",
            (StoreSize::Emporium, _) => "emporium",
        }
    }

    /// Its Income rating; 0 for a merchant on the road.
    pub fn income(self, office: bool) -> u32 {
        match self {
            StoreSize::Merchant => 0,
            _ => self as u32 + u32::from(office),
        }
    }

    /// The highest rarity it has as standard. The books leave a traveling
    /// merchant's goods to the GM; 2 is a starting point.
    pub fn max_rarity(self, kind: StoreKind) -> i64 {
        match (self, kind) {
            (StoreSize::Merchant, _) => 2,
            (_, StoreKind::General) => self.number() - 1,
            _ => self.number(),
        }
    }

    /// How many different things to roll to begin with (not from the books).
    pub fn lines(self) -> u32 {
        [10, 8, 14, 20][self as usize]
    }

    /// "100+3d20"
    pub fn caps_dice(self, office: bool) -> (u32, u32) {
        match self.income(office) {
            0 => (0, 6),
            1 => (50, 1),
            2 => (100, 3),
            3 => (200, 5),
            _ => (300, 7),
        }
    }

    pub fn roll_caps(self, office: bool, rng: &mut Rng) -> i64 {
        let (base, dice) = self.caps_dice(office);
        i64::from(base) + (0..dice).map(|_| i64::from(rng.below(20)) + 1).sum::<i64>()
    }
}

/// Something that can be bought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Good {
    /// The table it's in, or "materials" (0 to 2).
    pub kind: String,
    pub id: i64,
    pub name: String,
    pub cost: i64,
    /// `None` for mods, which have none.
    pub rarity: Option<i64>,
    /// `consumables.type` or `apparel.type`.
    pub class: i64,
    pub book: Option<i64>,
    /// How many are found together ("10+5CD"), for ammunition.
    pub found: String,
    /// Ammunition that is itself the thrown weapon.
    pub thrown: bool,
}

impl Good {
    /// Can it turn up in a random stock? One-offs (rarity 9) and things
    /// without a price are only added by hand.
    fn random(&self) -> bool {
        self.cost > 0 && !self.thrown && self.rarity.is_some_and(|r| r <= 6)
    }
}

/// A line of a store's stock.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stock {
    /// As `Good::kind`, or "text" (`label`).
    pub kind: String,
    pub item: Option<i64>,
    pub label: String,
    /// Weapon (or apparel) mods on it.
    pub mods: Vec<i64>,
    /// What a loose mod is made for.
    pub for_item: Option<i64>,
    pub quantity: u32,
    /// Each; `None`: the book's price with the store's percentage.
    pub price: Option<i64>,
    /// From an availability roll.
    pub special: bool,
}

impl Stock {
    pub fn of(g: &Good, quantity: u32) -> Stock {
        Stock { kind: g.kind.clone(), item: Some(g.id), quantity, ..Default::default() }
    }

    /// This many of a specific material (5.3.0): a materials line with its name.
    pub fn of_material(m: Material, quantity: u32) -> Stock {
        Stock { kind: "materials".into(), item: Some(m.rarity() as i64), label: m.name().into(), quantity, ..Default::default() }
    }

    /// The specific material this is, if it's said.
    pub fn material(&self) -> Option<Material> {
        if self.kind == "materials" { Material::named(&self.label) } else { None }
    }

    /// Everything but the number: lines with the same key are one line.
    pub fn key(&self) -> String {
        format!(
            "{}/{:?}/{}/{:?}/{:?}/{:?}/{}",
            self.kind,
            self.item,
            self.label.to_lowercase(),
            self.mods,
            self.for_item,
            self.price,
            self.special
        )
    }

    fn same(&self, other: &Stock) -> bool {
        self.key() == other.key()
    }
}

/// Adds to a line that's the same, or as a new one.
pub fn add_stock(stock: &mut Vec<Stock>, new: Stock) {
    match stock.iter_mut().find(|s| s.same(&new)) {
        Some(s) => s.quantity = s.quantity.saturating_add(new.quantity),
        None => stock.push(new),
    }
}

/// Everything that can be sold, by kind and id.
#[derive(Debug, Clone, Default)]
pub struct Goods {
    pub list: Vec<Good>,
    index: HashMap<(String, i64), usize>,
}

impl Goods {
    pub fn new(list: Vec<Good>) -> Goods {
        let index = list.iter().enumerate().map(|(i, g)| ((g.kind.clone(), g.id), i)).collect();
        Goods { list, index }
    }

    pub fn get(&self, kind: &str, id: i64) -> Option<&Good> {
        self.index.get(&(kind.to_string(), id)).map(|i| &self.list[*i])
    }

    pub fn of(&self, s: &Stock) -> Option<&Good> {
        self.get(&s.kind, s.item?)
    }

    /// "Laser Gun"
    pub fn plain_name(&self, s: &Stock) -> String {
        if let Some(m) = s.material() {
            return m.name().to_string();
        }
        match self.of(s) {
            Some(g) => g.name.clone(),
            None if !s.label.is_empty() => s.label.clone(),
            None => format!("{} {}", s.kind, s.item.unwrap_or(0)),
        }
    }

    /// "Laser Gun with Long Barrel", "Hardened (for Pipe Gun)"
    pub fn stock_name(&self, s: &Stock) -> String {
        let mut name = self.plain_name(s);
        let (table, on) = match s.kind.as_str() {
            "apparel" | "apparel_mods" => ("apparel_mods", "apparel"),
            _ => ("weapon_mods", "weapons"),
        };
        let mods: Vec<&str> = s.mods.iter().filter_map(|m| self.get(table, *m)).map(|m| m.name.as_str()).collect();
        if !mods.is_empty() {
            name.push_str(&format!(" with {}", mods.join(", ")));
        }
        if let Some(g) = s.for_item.and_then(|i| self.get(on, i)) {
            name.push_str(&format!(" (for {})", g.name));
        }
        name
    }

    /// The book's price for one, with the mods on it.
    pub fn book_price(&self, s: &Stock) -> i64 {
        if let Some(m) = s.material() {
            return m.cost();
        }
        let table = if s.kind == "apparel" { "apparel_mods" } else { "weapon_mods" };
        let mods: i64 = s.mods.iter().filter_map(|m| self.get(table, *m)).map(|m| m.cost).sum();
        self.of(s).map(|g| g.cost).unwrap_or(0) + mods
    }

    /// What the store asks for one: fractions are rounded down, but nothing
    /// that has a price becomes free.
    pub fn price(&self, s: &Stock, percent: i64) -> i64 {
        s.price.unwrap_or_else(|| {
            let book = self.book_price(s);
            (book * percent / 100).max(i64::from(book > 0))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The core rulebook's loot tables.
    LootTables,
    /// Anything from the books at a rarity it sells, each as likely.
    Anything,
}

/// Rolls until there are this many new lines. Fewer come back when little
/// fits. `books`: the sourcebooks the party uses.
pub fn roll_stock(
    kind: StoreKind,
    max_rarity: i64,
    lines: u32,
    source: Source,
    goods: &Goods,
    tables: &LootTables,
    books: &[i64],
    rng: &mut Rng,
) -> Vec<Stock> {
    let fits = |g: &Good| {
        g.random() && kind.sells(g) && g.rarity.is_some_and(|r| r <= max_rarity) && g.book.is_none_or(|b| books.contains(&b))
    };
    let mut out: Vec<Stock> = Vec::new();
    match source {
        Source::LootTables => {
            let from: Vec<&str> = kind.tables().iter().copied().filter(|t| tables.tables.contains_key(*t)).collect();
            if from.is_empty() {
                return out;
            }
            let mut tries = 0;
            while (out.len() as u32) < lines && tries < lines * 60 {
                tries += 1;
                let table = from[rng.below(from.len() as u32) as usize];
                for d in tables.outcome(table, rng).drops {
                    let Some(g) = d.row.item.and_then(|i| goods.get(&d.row.kind, i)).filter(|g| fits(g)) else { continue };
                    let new = Stock { mods: d.row.mods.clone(), ..Stock::of(g, d.quantity.max(1)) };
                    // the same thing again would pile up on the few that fit
                    if !out.iter().any(|s| s.same(&new)) && (out.len() as u32) < lines {
                        out.push(new);
                    }
                }
            }
        }
        Source::Anything => {
            let mut left: Vec<&Good> = goods.list.iter().filter(|g| fits(g)).collect();
            while (out.len() as u32) < lines && !left.is_empty() {
                let g = left.swap_remove(rng.below(left.len() as u32) as usize);
                let quantity = match g.kind.as_str() {
                    "ammo" => roll_quantity(rng, &g.found),
                    "consumables" => roll_quantity(rng, "1+1CD"),
                    _ => 1,
                };
                out.push(Stock::of(g, quantity.max(1)));
            }
        }
    }
    out
}

/// An availability roll (core p. 85): a combat die for each point of LCK; the
/// Effects are the highest rarity they can find.
pub fn availability(luck: u32, rng: &mut Rng) -> i64 {
    i64::from(combat_total(&combat_dice(rng, luck)).1)
}

/// One thing above what the store has as standard, up to `found`.
pub fn special_item(kind: StoreKind, max_rarity: i64, found: i64, goods: &Goods, books: &[i64], rng: &mut Rng) -> Option<Stock> {
    let above: Vec<&Good> = goods
        .list
        .iter()
        .filter(|g| g.random() && kind.sells(g) && g.rarity.is_some_and(|r| r > max_rarity && r <= found))
        .filter(|g| g.book.is_none_or(|b| books.contains(&b)))
        .collect();
    if above.is_empty() {
        return None;
    }
    let g = above[rng.below(above.len() as u32) as usize];
    let quantity = if g.kind == "ammo" { roll_quantity(rng, &g.found).max(1) } else { 1 };
    Some(Stock { special: true, ..Stock::of(g, quantity) })
}

/// What else it offers for caps (Settler's Guide p. 50 and 52).
pub fn services(kind: StoreKind, size: StoreSize) -> Vec<String> {
    let n = size as usize;
    if size == StoreSize::Merchant {
        return Vec::new();
    }
    let mut out = Vec::new();
    if kind == StoreKind::Medical {
        out.push(format!("First Aid with a {}: {} caps", ["", "diluted stimpak", "stimpak", "super stimpak"][n], [0, 60, 100, 180][n]));
        out.push(format!("{} and purified water: {} caps", if n == 1 { "diluted RadAway" } else { "RadAway" }, [0, 70, 100, 100][n]));
        out.push("cure all addictions, 2+2 CD hours: 100 caps".into());
    }
    out.push(format!(
        "with a workbench: crafts up to complexity {} with perks up to rank {n}, no test: {} caps plus materials",
        n + 2,
        25 * n
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::{LootRow, LootTable};

    fn good(kind: &str, id: i64, class: i64, rarity: i64, cost: i64) -> Good {
        Good {
            kind: kind.into(),
            id,
            name: format!("{kind} {id}"),
            cost,
            rarity: Some(rarity),
            class,
            book: Some(1),
            found: "4".into(),
            thrown: false,
        }
    }

    fn goods() -> Goods {
        Goods::new(vec![
            good("weapons", 1, 0, 1, 50),
            good("weapons", 2, 0, 3, 100),
            good("weapons", 3, 0, 9, 500),
            good("ammo", 1, 0, 0, 1),
            good("consumables", 1, 1, 1, 20),
            good("consumables", 2, 2, 1, 5),
            good("apparel", 1, 4, 1, 30),
            good("apparel", 2, 1, 1, 10),
            Good { rarity: None, ..good("weapon_mods", 7, 0, 0, 15) },
            Good { book: Some(4), ..good("ammo", 9, 0, 0, 2) },
        ])
    }

    #[test]
    fn sizes_follow_the_book() {
        assert_eq!(StoreSize::Stand.max_rarity(StoreKind::General), 0);
        assert_eq!(StoreSize::Emporium.max_rarity(StoreKind::General), 2);
        assert_eq!(StoreSize::Emporium.max_rarity(StoreKind::Weapons), 3);
        assert_eq!(StoreSize::Shop.caps_dice(false), (100, 3));
        assert_eq!(StoreSize::Emporium.caps_dice(true), (300, 7));
        let mut rng = Rng::new(1);
        for _ in 0..50 {
            assert!((51..=70).contains(&StoreSize::Stand.roll_caps(false, &mut rng)));
        }
        assert!(services(StoreKind::Weapons, StoreSize::Shop)[0].contains("complexity 4 with perks up to rank 2, no test: 50 caps"));
        assert_eq!(services(StoreKind::Medical, StoreSize::Stand).len(), 4);
    }

    #[test]
    fn stock_fits_the_store() {
        let g = goods();
        let mut rng = Rng::new(2);
        let roll = |kind, rarity, rng: &mut Rng| roll_stock(kind, rarity, 20, Source::Anything, &g, &LootTables::default(), &[1], rng);
        let w = roll(StoreKind::Weapons, 1, &mut rng);
        // not the rare ones, the one-off, or another book's
        let mut ids: Vec<_> = w.iter().map(|s| (s.kind.as_str(), s.item.unwrap())).collect();
        ids.sort();
        assert_eq!(ids, [("ammo", 1), ("weapons", 1)]);
        assert_eq!(roll(StoreKind::Food, 3, &mut rng).len(), 1);
        assert_eq!(roll(StoreKind::General, 3, &mut rng).len(), 7);
        assert_eq!(roll(StoreKind::Clothing, 0, &mut rng).len(), 0);
    }

    #[test]
    fn loot_tables_keep_mods_and_stop() {
        let row = |low, high, item, mods: Vec<i64>| LootRow { low, high, kind: "weapons".into(), item: Some(item), mods, ..Default::default() };
        let table = LootTable {
            id: "core_ranged".into(),
            d20s: 1,
            rows: vec![row(1, 10, 1, vec![]), row(11, 15, 1, vec![7]), row(16, 20, 2, vec![])],
            ..Default::default()
        };
        let tables = LootTables { tables: [("core_ranged".to_string(), table)].into() };
        let g = goods();
        let got = roll_stock(StoreKind::Weapons, 1, 9, Source::LootTables, &g, &tables, &[1], &mut Rng::new(5));
        assert_eq!(got.len(), 2);
        let modded = got.iter().find(|s| s.mods == [7]).unwrap();
        assert_eq!(g.book_price(modded), 65);
    }

    #[test]
    fn prices_round_down_but_not_to_nothing() {
        let g = goods();
        let mut s = Stock::of(g.get("consumables", 2).unwrap(), 1);
        assert_eq!(g.price(&s, 150), 7);
        assert_eq!(g.price(&Stock::of(g.get("ammo", 1).unwrap(), 1), 50), 1);
        s.price = Some(0);
        assert_eq!(g.price(&s, 150), 0);
        assert_eq!(g.price(&Stock { kind: "text".into(), label: "a map".into(), ..Default::default() }, 100), 0);
    }

    #[test]
    fn a_special_item_is_above_the_usual() {
        let g = goods();
        let mut rng = Rng::new(4);
        assert_eq!(special_item(StoreKind::Weapons, 1, 1, &g, &[1], &mut rng), None);
        let s = special_item(StoreKind::Weapons, 1, 4, &g, &[1], &mut rng).unwrap();
        assert_eq!((s.item, s.special), (Some(2), true));
        assert_eq!(availability(0, &mut rng), 0);
    }

    #[test]
    fn the_same_line_adds_up() {
        let g = goods();
        let mut stock = Vec::new();
        add_stock(&mut stock, Stock::of(g.get("ammo", 1).unwrap(), 4));
        add_stock(&mut stock, Stock::of(g.get("ammo", 1).unwrap(), 6));
        add_stock(&mut stock, Stock { price: Some(3), ..Stock::of(g.get("ammo", 1).unwrap(), 1) });
        assert_eq!(stock.iter().map(|s| s.quantity).collect::<Vec<_>>(), [10, 1]);
    }
}
