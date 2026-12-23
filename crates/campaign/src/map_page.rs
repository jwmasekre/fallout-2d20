//! The quests as boxes, with what leads to what.

use std::collections::HashMap;

use eframe::egui::{self, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use fallout_app::scale::px;
use fallout_app::widgets::header;
use fallout_core::campaign::{layout, Kind, Link, LinkKind};
use fallout_db::new_id;

use crate::open::Open;
use crate::parts::status_color;

/// From one box to the next, and a box, in layout pixels.
const CELL: Vec2 = vec2(270.0, 104.0);
const BOX: Vec2 = vec2(200.0, 72.0);
/// Where links are pulled from.
const HANDLE: f32 = 7.0;

pub struct MapPage {
    pan: Vec2,
    /// `None`: as much as it takes to show everything.
    zoom: Option<f32>,
    /// What that came to, the last time it was drawn.
    shown: f32,
    /// The box a new link starts at.
    linking: Option<String>,
    link: Option<String>,
}

impl Default for MapPage {
    fn default() -> MapPage {
        MapPage { pan: Vec2::ZERO, zoom: None, shown: 1.0, linking: None, link: None }
    }
}

/// One line of text, cut to fit a width.
fn line_in(ui: &egui::Ui, painter: &egui::Painter, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping { overflow_character: Some('.'), ..egui::text::TextWrapping::truncate_at_width(width) };
    painter.galley(at, ui.fonts(|f| f.layout_job(job)), color);
}

fn curve(a: Pos2, b: Pos2) -> [Pos2; 4] {
    let bend = vec2(((b.x - a.x).abs() * 0.5).max(30.0), 0.0);
    [a, a + bend, b - bend, b]
}

/// From one box to another: out of its right edge, or down (or up) to one
/// that isn't further right. The last is the way the arrow points.
fn between(a: &Rect, b: &Rect) -> ([Pos2; 4], Vec2) {
    if b.left() > a.right() {
        return (curve(a.right_center(), b.left_center()), vec2(1.0, 0.0));
    }
    let down = if b.center().y >= a.center().y { 1.0 } else { -1.0 };
    let (from, to) = if down > 0.0 { (a.center_bottom(), b.center_top()) } else { (a.center_top(), b.center_bottom()) };
    let bend = vec2(0.0, ((to.y - from.y).abs() * 0.5).max(20.0) * down);
    ([from, from + bend, to - bend, to], vec2(0.0, down))
}

fn point_on(c: &[Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    let v = c[0].to_vec2() * (u * u * u) + c[1].to_vec2() * (3.0 * u * u * t) + c[2].to_vec2() * (3.0 * u * t * t) + c[3].to_vec2() * (t * t * t);
    v.to_pos2()
}

impl MapPage {
    /// Returns a quest to open.
    pub fn show(&mut self, ui: &mut egui::Ui, open: &mut Open) -> Option<String> {
        ui.horizontal_wrapped(|ui| {
            if ui.button("-").clicked() {
                self.zoom = Some((self.shown / 1.2).max(0.3));
            }
            if ui.button("+").clicked() {
                self.zoom = Some((self.shown * 1.2).min(2.5));
            }
            if ui.button("show everything").clicked() {
                (self.zoom, self.pan) = (None, Vec2::ZERO);
            }
            if ui.button("arrange").on_hover_text("puts every box back in its column").clicked() {
                open.o.nodes.iter_mut().for_each(|n| n.place = None);
            }
            ui.weak("drag a box to move it, pull a line from its right edge to link it, double-click to open it");
        });
        self.link_ui(ui, open);
        let (area, back) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let places = layout::places(&open.o, &open.pace);
        let unit = px(ui, 1.0);
        let cell = CELL * unit;
        let bounds = places.values().fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_size((vec2(p.0, p.1) * cell).to_pos2(), BOX * unit)));
        let zoom = self.zoom.unwrap_or_else(|| {
            if places.is_empty() {
                return 1.0;
            }
            let room = area.size() - vec2(60.0, 80.0) * unit;
            (room.x / bounds.width()).min(room.y / bounds.height()).clamp(0.3, 1.0)
        });
        if back.dragged() {
            self.pan += back.drag_delta();
        }
        if back.clicked() {
            (self.linking, self.link) = (None, None);
        }
        if back.contains_pointer() {
            let (scroll, pinch, at) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.latest_pos()));
            let by = if pinch != 1.0 { pinch } else { (scroll.y * 0.002).exp() };
            if let Some(at) = at.filter(|_| by != 1.0) {
                let new = (zoom * by).clamp(0.3, 2.5);
                // what's under the pointer stays there
                let origin = area.min + self.pan;
                self.pan += (at - origin) * (1.0 - new / zoom);
                self.zoom = Some(new);
            }
        }
        let zoom = self.zoom.unwrap_or(zoom);
        self.shown = zoom;
        let min = if places.is_empty() { Pos2::ZERO } else { bounds.min };
        let origin = area.min + vec2(30.0, 50.0) * unit + self.pan;
        let screen = |p: (f32, f32)| origin + ((vec2(p.0, p.1) * cell).to_pos2() - min) * zoom;
        let size = BOX * unit * zoom;
        let painter = ui.painter_at(area);
        let font = |s: f32| FontId::monospace(egui::TextStyle::Body.resolve(ui.style()).size * s * zoom);
        let boxes: HashMap<&str, Rect> = places.iter().map(|(id, p)| (id.as_str(), Rect::from_min_size(screen(*p), size))).collect();
        let line = ui.visuals().text_color();

        for c in open.o.children(None).into_iter().filter(|n| n.kind == Kind::Chapter) {
            let top = open.o.children(Some(&c.id)).iter().filter_map(|q| boxes.get(q.id.as_str())).fold(Rect::NOTHING, |r, b| r.union(*b));
            if top.is_positive() {
                painter.text(top.left_top() - vec2(0.0, 6.0 * zoom), Align2::LEFT_BOTTOM, &c.title, font(1.0), ui.visuals().strong_text_color());
            }
        }

        // links under the boxes
        for l in &open.o.links {
            let (Some(a), Some(b)) = (boxes.get(l.from.as_str()), boxes.get(l.to.as_str())) else { continue };
            let (points, way) = between(a, b);
            let chosen = self.link.as_deref() == Some(&l.id);
            let color = if chosen { ui.visuals().selection.stroke.color } else { line.gamma_multiply(if l.kind == LinkKind::Leads { 0.4 } else { 0.75 }) };
            let stroke = Stroke::new(if chosen { 3.0 } else { 1.5 }, color);
            let path: Vec<Pos2> = (0..=24).map(|k| point_on(&points, k as f32 / 24.0)).collect();
            if l.kind == LinkKind::Unlocks {
                painter.add(egui::Shape::line(path, stroke));
            } else {
                painter.extend(egui::Shape::dashed_line(&path, stroke, 7.0, 5.0));
            }
            let (tip, side) = (points[3], vec2(way.y, way.x) * 5.0);
            painter.add(egui::Shape::convex_polygon(vec![tip, tip - way * 9.0 - side, tip - way * 9.0 + side], color, Stroke::NONE));
            let mid = point_on(&points, 0.5);
            let label = match (l.label.trim(), l.kind) {
                ("", LinkKind::Choice) if l.likely => "likely",
                ("", LinkKind::Choice) => "or",
                ("", _) => "",
                (t, _) => t,
            };
            if !label.is_empty() {
                painter.text(mid - vec2(0.0, 5.0), Align2::CENTER_BOTTOM, label, font(0.8), color);
            }
            let r = ui.interact(Rect::from_center_size(mid, vec2(26.0, 26.0)).intersect(area), ui.id().with(("link", &l.id)), Sense::click());
            painter.circle_filled(mid, if r.hovered() || chosen { 5.0 } else { 3.0 }, color);
            if r.on_hover_text(format!("{}: click to change it", l.kind.label())).clicked() {
                self.link = Some(l.id.clone());
            }
        }

        let mut go = None;
        let mut moved: Option<(String, (f32, f32))> = None;
        let mut made: Option<(String, String)> = None;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        for id in &open.pace.order {
            let (Some(n), Some(rect)) = (open.o.node(id), boxes.get(id.as_str())) else { continue };
            if !area.intersects(*rect) {
                continue;
            }
            let at = open.pace.at.get(id).copied().unwrap_or_default();
            let r = ui.interact(rect.intersect(area), ui.id().with(("box", id)), Sense::click_and_drag());
            let color = status_color(ui, n.status).gamma_multiply(if at.counted { 1.0 } else { 0.55 });
            let fill = if r.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().panel_fill };
            let selected = open.selected.as_deref() == Some(id);
            painter.rect_filled(*rect, 4.0, fill);
            painter.rect_stroke(*rect, 4.0, Stroke::new(if n.optional { 1.0 } else { 2.5 } + if selected { 1.0 } else { 0.0 }, color), StrokeKind::Inside);
            let pad = vec2(8.0, 6.0) * unit * zoom;
            let room = rect.width() - pad.x * 2.0;
            line_in(ui, &painter, rect.min + pad, &n.title, font(0.9), color, room);
            let gap = open.pace.gaps.iter().any(|g| g.node.as_deref() == Some(id));
            let level = format!("level {}{}", at.level, n.levels_text().map(|t| format!(", for {}", t.trim_start_matches("levels ").trim_start_matches("level "))).unwrap_or_default());
            line_in(ui, &painter, rect.min + pad + vec2(0.0, rect.height() * 0.36), &level, font(0.8), if gap { crate::parts::WARN } else { line }, room);
            let kind = format!("{}{}", if n.optional { "side" } else { "main" }, if n.status == Default::default() { String::new() } else { format!(", {}", n.status.label()) });
            painter.text(rect.min + pad + vec2(0.0, rect.height() * 0.62), Align2::LEFT_TOP, kind, font(0.8), line.gamma_multiply(0.6));
            if r.double_clicked() {
                go = Some(id.clone());
            }
            if r.dragged() && r.drag_delta() != Vec2::ZERO {
                let p = places[id];
                let by = r.drag_delta() / (cell * zoom);
                moved = Some((id.clone(), (p.0 + by.x, p.1 + by.y)));
            }
            r.on_hover_text(n.title.as_str());
            // the handle, on top of the box
            let handle = rect.right_center();
            let h = ui.interact(Rect::from_center_size(handle, Vec2::splat(HANDLE * 2.6)).intersect(area), ui.id().with(("handle", id)), Sense::drag());
            painter.circle(handle, if h.hovered() { HANDLE } else { HANDLE * 0.65 }, fill, Stroke::new(1.5, color));
            if h.drag_started() {
                self.linking = Some(id.clone());
            }
            if self.linking.as_deref() == Some(id) {
                if let Some(p) = pointer {
                    painter.add(egui::Shape::line((0..=16).map(|k| point_on(&curve(handle, p), k as f32 / 16.0)).collect::<Vec<_>>(), Stroke::new(2.0, ui.visuals().selection.stroke.color)));
                }
                if h.drag_stopped() {
                    let to = pointer.and_then(|p| boxes.iter().find(|(i, b)| **i != id && b.contains(p)));
                    made = to.map(|(to, _)| (id.clone(), to.to_string()));
                    self.linking = None;
                }
            }
        }
        painter.rect_stroke(area, 0.0, Stroke::new(1.0, Color32::from(ui.visuals().widgets.noninteractive.bg_stroke.color)), StrokeKind::Inside);
        if let Some((id, p)) = moved {
            // from here on the others stay where they are too
            for (i, at) in &places {
                if let Some(n) = open.o.node_mut(i) {
                    n.place = Some(if *i == id { p } else { *at });
                }
            }
        }
        if let Some((from, to)) = made {
            let there = open.o.links.iter().find(|l| l.from == from && l.to == to).map(|l| l.id.clone());
            self.link = Some(there.unwrap_or_else(|| {
                let id = new_id();
                open.o.links.push(Link { id: id.clone(), from, to, ..Default::default() });
                id
            }));
        }
        go
    }

    fn link_ui(&mut self, ui: &mut egui::Ui, open: &mut Open) {
        let Some(k) = self.link.as_ref().and_then(|id| open.o.links.iter().position(|l| l.id == *id)) else { return };
        let title = |id: &str| open.o.node(id).map_or("", |n| n.title.as_str()).to_string();
        let (from, to) = (title(&open.o.links[k].from), title(&open.o.links[k].to));
        let mut likely = None;
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            let l = &mut open.o.links[k];
            ui.label(header(ui, "LINK"));
            ui.strong(from);
            egui::ComboBox::from_id_salt("link_kind").selected_text(l.kind.label()).show_ui(ui, |ui| {
                for kind in LinkKind::ALL {
                    ui.selectable_value(&mut l.kind, *kind, kind.label());
                }
            });
            ui.strong(to);
            ui.label("when");
            ui.add(egui::TextEdit::singleline(&mut l.label).hint_text("if they side with...").desired_width(px(ui, 220.0)));
            if l.kind == LinkKind::Choice {
                let mut on = l.likely;
                if ui.checkbox(&mut on, "the likely one").on_hover_text("levels are worked out as if they go this way").changed() {
                    likely = Some(on);
                }
            }
            remove = ui.button("remove").clicked();
            if ui.add(fallout_app::widgets::inverted(ui, "done")).clicked() {
                self.link = None;
            }
        });
        if let Some(on) = likely {
            let from = open.o.links[k].from.clone();
            for (i, l) in open.o.links.iter_mut().enumerate().filter(|(_, l)| l.from == from) {
                l.likely = on && i == k;
            }
        }
        if remove {
            open.o.links.remove(k);
            self.link = None;
        }
    }
}
