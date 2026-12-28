//! The campaign as a document.

use eframe::egui;
use crate::files;
use crate::scale::px;
use fallout_core::campaign::export::markdown;
use fallout_core::campaign::Kind;

use super::open::Open;

#[derive(Default)]
pub struct ExportPage {
    /// One quest, or everything.
    only: Option<String>,
    last: String,
}

/// A title that's safe as a file's name.
fn file_name(title: &str) -> String {
    let safe: String = title.chars().map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { ' ' }).collect();
    let safe = safe.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}.md", if safe.is_empty() { "campaign" } else { &safe })
}

impl ExportPage {
    pub fn show(&mut self, ui: &mut egui::Ui, open: &mut Open) {
        if self.only.as_ref().is_some_and(|id| open.o.node(id).is_none()) {
            self.only = None;
        }
        let title = self.only.as_deref().and_then(|id| open.o.node(id)).map_or(open.o.campaign.name.clone(), |n| n.title.clone());
        let text = markdown(&open.o, &open.pace, self.only.as_deref());
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("only").width(px(ui, 260.0)).selected_text(if self.only.is_none() { "everything" } else { title.as_str() }).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.only, None, "everything");
                for n in open.pace.order.iter().filter_map(|id| open.o.node(id)).filter(|n| matches!(n.kind, Kind::Chapter | Kind::Quest)) {
                    let name = if n.kind == Kind::Quest { format!("  {}", n.title) } else { n.title.clone() };
                    ui.selectable_value(&mut self.only, Some(n.id.clone()), name);
                }
            });
            if ui.button("save as...").clicked() {
                let near = std::path::Path::new(&self.last).with_file_name(file_name(&title));
                // (a browser has its own way of asking where)
                if cfg!(target_arch = "wasm32") {
                    if let Err(e) = files::give(&file_name(&title), &text) {
                        open.say(false, format!("not saved: {e}"));
                    }
                } else if let Some(path) = files::save_file("save the campaign", &files::MARKDOWN, &near.to_string_lossy()) {
                    match std::fs::write(&path, &text) {
                        Ok(()) => open.say(true, format!("saved as {path}")),
                        Err(e) => open.say(false, format!("not saved: {e}")),
                    }
                    self.last = path;
                }
            }
            if ui.button("copy").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            ui.weak("Markdown: plain text that most editors and wikis can show with headings");
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add(egui::Label::new(text).wrap().selectable(true));
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles_become_file_names() {
        assert_eq!(super::file_name("War: what is it / good for?"), "War what is it good for.md");
        assert_eq!(super::file_name("???"), "campaign.md");
    }
}
