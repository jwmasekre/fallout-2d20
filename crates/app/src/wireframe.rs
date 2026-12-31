//! Line drawings of items for the mods window (8.27.0): SVG files whose parts
//! are named after the mod slots. Only the lines are used, and they take the
//! theme's color. How to make one: `assets/wireframes/README.md`.

use std::collections::BTreeMap;

use eframe::egui::{self, pos2, vec2, Pos2, Rect, Vec2};
use fallout_db::ModKind;
use usvg::tiny_skia_path::{PathSegment, Point};

/// `(folder/name, svg)` of every drawing in `assets/wireframes`, from build.rs.
const BUILT_IN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/wireframes.rs"));

/// One unbroken line.
struct Line {
    points: Vec<Pos2>,
    width: f32,
    opacity: f32,
    /// The slot whose part it is.
    slot: Option<String>,
}

pub struct Drawing {
    lines: Vec<Line>,
    /// Where the lines to the slots start, when the drawing says so.
    dots: BTreeMap<String, Pos2>,
    /// Around everything drawn: the empty edges of the page don't count.
    bounds: Rect,
}

/// "10mm Pistol" -> "10mm-pistol": the file's name, and a slot's in it.
pub fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .replace(['\'', '\u{2019}'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.join("-")
}

/// What a name in the file stands for: ("slot" or "dot", the slot). Drawing
/// programs change names: Illustrator writes `-` as `_x2D_` and adds numbers
/// to those used twice.
fn meaning(name: &str) -> Option<(&'static str, String)> {
    let name = slug(&name.to_lowercase().replace("_x2d_", "-").replace("_x5f_", "-").replace("_x20_", "-"));
    let (what, slot) = [("slot-", "slot"), ("dot-", "dot")].iter().find_map(|(p, what)| Some((*what, name.strip_prefix(p)?)))?;
    let slot = slot.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
    (!slot.is_empty()).then(|| (what, slot.to_string()))
}

impl Drawing {
    pub fn parse(svg: &str) -> Result<Drawing, String> {
        let doc = usvg::roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
        // the names of layers: Inkscape and Illustrator keep them beside the id
        let mut labels = BTreeMap::new();
        for n in doc.descendants() {
            let label = n.attributes().find(|a| matches!(a.name(), "label" | "data-name")).map(|a| a.value());
            if let (Some(id), Some(label)) = (n.attribute("id"), label) {
                labels.insert(id.to_string(), label.to_string());
            }
        }
        let tree = usvg::Tree::from_xmltree(&doc, &usvg::Options::default()).map_err(|e| e.to_string())?;
        let mut read = Reader { labels, lines: Vec::new(), dots: BTreeMap::new() };
        read.group(tree.root(), None, 1.0);
        let mut bounds = Rect::NOTHING;
        read.lines.iter().flat_map(|l| &l.points).for_each(|p| bounds.extend_with(*p));
        if read.lines.is_empty() || !bounds.is_finite() || bounds.width() < 1.0 || bounds.height() < 1.0 {
            return Err("there are no lines in it".into());
        }
        Ok(Drawing { lines: read.lines, dots: read.dots, bounds })
    }

    pub fn aspect(&self) -> f32 {
        self.bounds.width() / self.bounds.height()
    }

    fn part(&self, slot: &str) -> Option<Rect> {
        let mut around = Rect::NOTHING;
        self.lines.iter().filter(|l| l.slot.as_deref() == Some(slot)).flat_map(|l| &l.points).for_each(|p| around.extend_with(*p));
        around.is_finite().then_some(around)
    }

    /// Where a slot's line starts: its dot, or the middle of its part.
    fn anchor(&self, slot: &str) -> Option<Pos2> {
        self.dots.get(slot).copied().or_else(|| Some(self.part(slot)?.center()))
    }

    pub fn has(&self, slot: &str) -> bool {
        self.anchor(slot).is_some()
    }

    /// Shares the slots (by their slugs) out above and below the drawing, each
    /// row from left to right. Those the drawing doesn't have come last.
    pub fn sides(&self, slots: &[String]) -> (Vec<usize>, Vec<usize>) {
        let place = |i: &usize| self.anchor(&slots[*i]);
        let by = |f: fn(Pos2) -> f32| move |a: &usize, b: &usize| place(a).map_or(f32::MAX, f).total_cmp(&place(b).map_or(f32::MAX, f));
        let mut above: Vec<usize> = (0..slots.len()).collect();
        above.sort_by(by(|p| p.y));
        let mut below = above.split_off(slots.len().div_ceil(2));
        above.sort_by(by(|p| p.x));
        below.sort_by(by(|p| p.x));
        (above, below)
    }

    /// The drawing's place inside `rect`, as large as fits.
    pub fn fit(&self, rect: Rect) -> Placed<'_> {
        let scale = (rect.width() / self.bounds.width()).min(rect.height() / self.bounds.height());
        Placed { drawing: self, scale, corner: rect.center() - self.bounds.size() * scale / 2.0 }
    }
}

struct Reader {
    labels: BTreeMap<String, String>,
    lines: Vec<Line>,
    dots: BTreeMap<String, Pos2>,
}

impl Reader {
    fn meaning(&self, id: &str) -> Option<(&'static str, String)> {
        meaning(id).or_else(|| meaning(self.labels.get(id)?))
    }

    fn group(&mut self, g: &usvg::Group, slot: Option<&str>, opacity: f32) {
        for node in g.children() {
            let named = self.meaning(node.id());
            if let Some((_, slot)) = named.as_ref().filter(|(what, _)| *what == "dot") {
                let b = node.abs_bounding_box();
                self.dots.insert(slot.clone(), pos2(b.x() + b.width() / 2.0, b.y() + b.height() / 2.0));
                continue;
            }
            let slot = named.as_ref().map(|(_, s)| s.as_str()).or(slot);
            match node {
                usvg::Node::Group(g) => self.group(g, slot, opacity * g.opacity().get()),
                usvg::Node::Path(p) => self.path(p, slot, opacity),
                // pictures and text aren't lines
                _ => {}
            }
        }
    }

    fn path(&mut self, p: &usvg::Path, slot: Option<&str>, opacity: f32) {
        let t = p.abs_transform();
        // a shape that's only filled gets a thin outline
        let (width, own) = p.stroke().map_or((1.0, 1.0), |s| (s.width().get(), s.opacity().get()));
        let width = width * (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
        let Some(path) = p.data().clone().transform(t) else { return };
        for points in flatten(path.segments()) {
            self.lines.push(Line { points, width, opacity: opacity * own, slot: slot.map(str::to_string) });
        }
    }
}

/// Curves as short straight lines.
fn flatten(segments: impl Iterator<Item = PathSegment>) -> Vec<Vec<Pos2>> {
    const STEPS: usize = 16;
    let at = |p: Point| pos2(p.x, p.y);
    let mut out: Vec<Vec<Pos2>> = Vec::new();
    let mut now: Vec<Pos2> = Vec::new();
    for s in segments {
        let from = now.last().copied().unwrap_or_default();
        let steps = (1..=STEPS).map(|i| i as f32 / STEPS as f32);
        match s {
            PathSegment::MoveTo(p) => out.push(std::mem::replace(&mut now, vec![at(p)])),
            PathSegment::LineTo(p) => now.push(at(p)),
            PathSegment::QuadTo(a, b) => now.extend(steps.map(|t| {
                let (p, q) = (from.lerp(at(a), t), at(a).lerp(at(b), t));
                p.lerp(q, t)
            })),
            PathSegment::CubicTo(a, b, c) => now.extend(steps.map(|t| {
                let (p, q, r) = (from.lerp(at(a), t), at(a).lerp(at(b), t), at(b).lerp(at(c), t));
                p.lerp(q, t).lerp(q.lerp(r, t), t)
            })),
            PathSegment::Close => {
                if let Some(first) = now.first().copied() {
                    now.push(first);
                    out.push(std::mem::replace(&mut now, vec![first]));
                }
            }
        }
    }
    out.push(now);
    out.retain(|l| l.len() > 1);
    out
}

/// A drawing at its place on the screen.
pub struct Placed<'a> {
    drawing: &'a Drawing,
    scale: f32,
    corner: Pos2,
}

impl Placed<'_> {
    fn on_screen(&self, p: Pos2) -> Pos2 {
        self.corner + (p - self.drawing.bounds.min) * self.scale
    }

    pub fn anchor(&self, slot: &str) -> Option<Pos2> {
        Some(self.on_screen(self.drawing.anchor(slot)?))
    }

    /// The part under the pointer: the smallest one, where they overlap.
    pub fn part_at(&self, slots: &[String], at: Pos2) -> Option<usize> {
        let area = |i: usize| {
            let part = self.drawing.part(&slots[i])?;
            let on = Rect::from_min_max(self.on_screen(part.min), self.on_screen(part.max)).expand(2.0);
            on.contains(at).then(|| (i, on.area()))
        };
        (0..slots.len()).filter_map(area).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// Draws it in `color`, and the part of `chosen` thicker in `accent`.
    pub fn paint(&self, painter: &egui::Painter, color: egui::Color32, accent: egui::Color32, chosen: Option<&str>) {
        for l in &self.drawing.lines {
            let lit = chosen.is_some() && l.slot.as_deref() == chosen;
            let width = (l.width * self.scale).clamp(0.8, 4.0) + if lit { 0.8 } else { 0.0 };
            let color = if lit { accent } else { color }.gamma_multiply(l.opacity);
            painter.add(egui::Shape::line(l.points.iter().map(|p| self.on_screen(*p)).collect(), egui::Stroke::new(width, color)));
        }
    }
}

/// How large to draw: as wide as `room`, but no taller than `most`.
pub fn size(drawing: &Drawing, room: f32, most: f32) -> Vec2 {
    vec2(room, (room / drawing.aspect()).min(most))
}

// ------------------------------------------------------------------ files

fn folder(kind: ModKind) -> &'static str {
    match kind {
        ModKind::Weapon => "weapons",
        ModKind::Apparel => "apparel",
    }
}

/// Where the user's own drawings go. They're used instead of the built-in
/// ones, and read again when they change.
pub fn own_folder() -> Option<std::path::PathBuf> {
    if cfg!(any(test, not(computer))) {
        return None;
    }
    Some(crate::platform::config_dir()?.join("wireframes"))
}

/// The drawing of an item, kept while a window shows it.
#[derive(Default)]
pub struct Shelf {
    item: Option<(ModKind, String)>,
    pub drawing: Option<Drawing>,
    /// The user's own file, when there is one.
    pub own: Option<std::path::PathBuf>,
    /// What's wrong with it.
    pub error: Option<String>,
    changed: Option<std::time::SystemTime>,
    looked: f64,
}

impl Shelf {
    /// Finds the drawing for an item; `now` is egui's time in seconds.
    pub fn find(&mut self, kind: ModKind, name: &str, now: f64) {
        self.find_in(own_folder(), kind, name, now);
    }

    fn find_in(&mut self, folder_of_theirs: Option<std::path::PathBuf>, kind: ModKind, name: &str, now: f64) {
        let same = self.item.as_ref().is_some_and(|(k, n)| *k == kind && n == name);
        if same && now - self.looked < 1.0 {
            return;
        }
        self.looked = now;
        let file = format!("{}/{}", folder(kind), slug(name));
        let own = folder_of_theirs.map(|d| d.join(format!("{file}.svg")));
        let changed = own.as_ref().and_then(|p| std::fs::metadata(p).ok()?.modified().ok());
        if same && changed == self.changed {
            return;
        }
        *self = Shelf { item: Some((kind, name.to_string())), changed, looked: now, ..Shelf::default() };
        if let Some(path) = own.filter(|_| changed.is_some()) {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| Drawing::parse(&s)) {
                Ok(d) => self.drawing = Some(d),
                Err(e) => self.error = Some(e),
            }
            self.own = Some(path);
        }
        if self.drawing.is_none() {
            self.drawing = BUILT_IN.iter().find(|(n, _)| *n == file).and_then(|(_, svg)| Drawing::parse(svg).ok());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_and_part_names() {
        assert_eq!(slug("10mm Pistol"), "10mm-pistol");
        assert_eq!(slug("Kellogg\u{2019}s Pistol (.44)"), "kelloggs-pistol-44");
        for name in ["slot-barrel", "Slot Barrel", "slot_x2D_barrel", "slot-barrel-2", "slot-barrel_00000012_"] {
            assert_eq!(meaning(name), Some(("slot", "barrel".into())), "{name}");
        }
        assert_eq!(meaning("dot-grip"), Some(("dot", "grip".into())));
        assert_eq!((meaning("trigger"), meaning("slot-")), (None, None));
    }

    #[test]
    fn parts_dots_and_moved_groups() {
        let d = Drawing::parse(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 900 900">
              <g id="layer1" inkscape:label="slot-stock" transform="translate(100 100) scale(2)"><rect width="50" height="10" fill="none" stroke="red" stroke-width="3"/></g>
              <circle id="slot-sights" cx="300" cy="50" r="10"/>
              <circle id="dot-sights" cx="305" cy="45" r="2"/>
              <path d="M100 120 Q 200 200 300 120" stroke="black" fill="none"/>
            </svg>"#,
        )
        .unwrap();
        assert_eq!(d.part("stock").unwrap(), Rect::from_min_max(pos2(100.0, 100.0), pos2(200.0, 120.0)));
        assert_eq!(d.lines[0].width, 6.0);
        assert_eq!(d.anchor("stock"), Some(pos2(150.0, 110.0)));
        assert!(d.anchor("sights").unwrap().distance(pos2(305.0, 45.0)) < 0.1);
        assert!(!d.has("grip"));
        // the page is 900 wide, the drawing isn't, and the dot isn't drawn
        assert!((d.bounds.width() - 210.0).abs() < 0.5, "{:?}", d.bounds);
        assert_eq!(d.lines.len(), 3);
        assert_eq!(d.sides(&["grip".into(), "stock".into(), "sights".into()]), (vec![1, 2], vec![0]));
        assert!(Drawing::parse("<svg").is_err());
        assert!(Drawing::parse(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#).is_err());
    }

    #[test]
    fn their_own_file_goes_first_and_is_read_again() {
        let dir = std::env::temp_dir().join(format!("wireframes_own_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("weapons")).unwrap();
        let file = dir.join("weapons/10mm-pistol.svg");
        let mut shelf = Shelf::default();
        let mut look = |now: f64| {
            shelf.find_in(Some(dir.clone()), ModKind::Weapon, "10mm Pistol", now);
            (shelf.own.is_some(), shelf.error.is_some(), shelf.drawing.as_ref().map(|d| d.lines.len()))
        };
        let write = |text: &str, age: u64| {
            std::fs::write(&file, text).unwrap();
            let when = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options().write(true).open(&file).unwrap().set_modified(when).unwrap();
        };
        let built_in = look(0.0);
        assert!(!built_in.0 && built_in.2.unwrap() > 10);
        write(r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><path d="M0 0 L9 9"/></svg>"#, 30);
        assert_eq!(look(0.5), built_in); // looks once a second
        assert_eq!(look(2.0), (true, false, Some(1)));
        // broken: said, and the built-in one is back
        write("<svg", 20);
        assert_eq!(look(4.0), (true, true, built_in.2));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(look(6.0), built_in);
    }

    #[test]
    fn every_built_in_drawing_can_be_read() {
        assert!(BUILT_IN.iter().any(|(n, _)| *n == "weapons/10mm-pistol"));
        for (name, svg) in BUILT_IN {
            if let Err(e) = Drawing::parse(svg) {
                panic!("{name}.svg: {e}");
            }
        }
    }

    /// Each is named after an item, and has all of its slots and no others.
    #[test]
    #[ignore]
    fn built_in_drawings_fit_their_items() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let from = std::env::var("FALLOUT_DB").expect("FALLOUT_DB");
        let file = std::env::temp_dir().join(format!("wireframes_{}.db", std::process::id()));
        std::fs::copy(from, &file).unwrap();
        let (details, names) = rt.block_on(async {
            let db = fallout_db::Db::open_and_migrate(&file).await.unwrap();
            (db.load_item_details().await.unwrap(), db.load_item_names().await.unwrap())
        });
        let _ = std::fs::remove_file(&file);
        for (name, svg) in BUILT_IN {
            let (kind, item) = name.split_once('/').unwrap();
            let (items, slots, slot_names) = match kind {
                "weapons" => (&names.weapons, &details.weapon_mod_slots, &details.weapon_slot_names),
                _ => (&names.apparel, &details.apparel_mod_slots, &details.apparel_slot_names),
            };
            let id = items.iter().find(|(id, n)| slug(n) == item && slots.contains_key(id)).unwrap_or_else(|| panic!("no moddable item for {name}.svg")).0;
            let wanted: std::collections::BTreeSet<String> = slots[id].iter().map(|s| slug(&slot_names[&s.slot_id])).collect();
            let d = Drawing::parse(svg).unwrap();
            let drawn = d.lines.iter().filter_map(|l| l.slot.clone()).chain(d.dots.keys().cloned()).collect();
            assert_eq!(wanted, drawn, "{name}.svg");
        }
    }
}
