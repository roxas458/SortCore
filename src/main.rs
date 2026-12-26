#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
use std::{fs, path::{Path, PathBuf}};
use serde::{Serialize, Deserialize};

#[derive(Clone, Serialize, Deserialize)]
struct Move { from: PathBuf, to: PathBuf }
#[derive(Default, Serialize, Deserialize)]
struct Settings { dark: bool, rules: Vec<(String,String)> }
fn category(path: &Path, rules: &[(String,String)]) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if matches!(ext.as_str(), "lnk"|"url"|"ini"|"sys"|"exe"|"msi"|"bat"|"cmd"|"ps1") { return None; }
    for (e,c) in rules {
        if e.eq_ignore_ascii_case(&ext) && valid_category(c) { return Some(c.clone()); }
    }
    Some(match ext.as_str() {
        "png"|"jpg"|"jpeg"|"gif"|"webp"|"bmp" => "Images",
        "mp4"|"mkv"|"avi"|"mov" => "Videos",
        "mp3"|"wav"|"flac"|"ogg" => "Music",
        "pdf"|"doc"|"docx"|"txt"|"xlsx"|"pptx"|"md" => "Documents",
        "zip"|"rar"|"7z"|"tar"|"gz" => "Archives",
        _ => return None,
    }.into())
}
fn valid_category(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') &&
    !matches!(s.to_ascii_uppercase().as_str(), "CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")
}
fn scan(root: &Path, rules: &[(String,String)]) -> std::io::Result<Vec<Move>> {
    let mut result = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() { continue; }
        let from = entry.path();
        if let Some(cat) = category(&from, rules) {
            let to = root.join(cat).join(entry.file_name());
            if !to.exists() { result.push(Move {from,to}); }
        }
    }
    result.sort_by(|a,b| a.from.cmp(&b.from));
    Ok(result)
}
fn move_file(m: &Move, root: &Path) -> std::io::Result<()> {
    let fail = || std::io::Error::other("Unsafe path or existing destination");
    if !fs::symlink_metadata(&m.from)?.file_type().is_file() { return Err(fail()); }
    let parent = m.to.parent().ok_or_else(fail)?;
    if !parent.exists() { fs::create_dir(parent)?; }
    if !fs::symlink_metadata(parent)?.file_type().is_dir() || !parent.canonicalize()?.starts_with(root.canonicalize()?) { return Err(fail()); }
    // Hard link creation fails if the destination exists, unlike rename on some platforms.
    fs::hard_link(&m.from, &m.to)?;
    if let Err(e) = fs::remove_file(&m.from) {
        let _ = fs::remove_file(&m.to);
        return Err(e);
    }
    Ok(())
}
struct App {
    root: Option<PathBuf>, preview: Vec<Move>, history: Vec<Move>, settings: Settings,
    config: Option<PathBuf>, status: String, extension: String, group: String,
}
impl App {
    fn new() -> Self {
        let config = dirs::config_dir().map(|p| p.join("SortCore").join("settings.json"));
        let settings = config.as_ref().and_then(|p| fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self {root: dirs::desktop_dir(), preview: vec![], history: vec![], settings, config, status: "Scan your desktop to preview changes.".into(), extension: String::new(), group: String::new()}
    }
    fn save(&mut self) {
        if let Some(p) = &self.config {
            let result = fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(p, serde_json::to_vec_pretty(&self.settings).map_err(std::io::Error::other)?));
            if let Err(e) = result { self.status = e.to_string(); }
        }
    }
    fn refresh(&mut self) {
        self.preview.clear();
        if let Some(root) = &self.root {
            match scan(root, &self.settings.rules) {
                Ok(v) => { self.status = format!("{} proposed moves",v.len()); self.preview = v; }
                Err(e) => self.status = e.to_string(),
            }
        } else { self.status = "Desktop directory unavailable".into(); }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.set_visuals(if self.settings.dark {egui::Visuals::dark()} else {egui::Visuals::light()});
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("SortCore");
            ui.label("Desktop organizer · 0.1.0");
            if ui.checkbox(&mut self.settings.dark,"Dark theme").changed() { self.save(); }
            ui.horizontal(|ui| {
                if ui.button("Scan desktop").clicked() { self.refresh(); }
                if ui.add_enabled(!self.preview.is_empty(),egui::Button::new("Apply preview")).clicked() {
                    let mut errors = 0;
                    if let Some(root) = &self.root {
                        for m in self.preview.drain(..) {
                            match move_file(&m,root) { Ok(()) => self.history.push(m), Err(_) => errors += 1 }
                        }
                    }
                    self.status = format!("Completed; {} failed. Undo available for {} moves.",errors,self.history.len());
                }
                if ui.add_enabled(!self.history.is_empty(),egui::Button::new("Undo moves")).clicked() {
                    let mut failed = Vec::new();
                    if let Some(root) = &self.root {
                        while let Some(m) = self.history.pop() {
                            let reverse = Move {from:m.to.clone(),to:m.from.clone()};
                            if move_file(&reverse,root).is_err() { failed.push(m); }
                        }
                    }
                    failed.reverse();
                    self.history = failed;
                    self.status = format!("Undo finished; {} unresolved moves.",self.history.len());
                }
            });
            ui.separator();
            ui.collapsing("Custom rules", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Extension"); ui.text_edit_singleline(&mut self.extension);
                    ui.label("Folder"); ui.text_edit_singleline(&mut self.group);
                });
                if ui.button("Add rule").clicked() && valid_category(&self.group) && self.extension.chars().all(|c| c.is_ascii_alphanumeric()) && !self.extension.is_empty() {
                    self.settings.rules.push((self.extension.to_ascii_lowercase(),self.group.clone()));
                    self.preview.clear(); self.save();
                }
                let mut remove = None;
                for (i,(e,c)) in self.settings.rules.iter().enumerate() {
                    ui.horizontal(|ui| {ui.label(format!("{e} → {c}")); if ui.small_button("Remove").clicked() {remove=Some(i);}});
                }
                if let Some(i)=remove {self.settings.rules.remove(i); self.preview.clear(); self.save();}
            });
            ui.label(&self.status);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for m in &self.preview { ui.label(format!("{} → {}",m.from.display(),m.to.display())); }
            });
        });
    }
}
fn main() -> eframe::Result<()> {
    eframe::run_native("SortCore",eframe::NativeOptions::default(),Box::new(|_| Ok(Box::new(App::new()))))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn protects_shortcuts() { assert_eq!(category(Path::new("test.lnk"),&[("lnk".into(),"Other".into())]),None); }
    #[test] fn categorizes_images() { assert_eq!(category(Path::new("test.JPG"),&[]).as_deref(),Some("Images")); }
    #[test] fn rejects_traversal() { assert!(!valid_category("../other")); assert!(!valid_category("CON")); }
}
