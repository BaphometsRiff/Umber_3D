//! The imported material library: folders, scanned texture sets, thumbnails,
//! and the background worker that produces them.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui;
use umber_assets::{AssetWorker, EnvironmentFile, Job, JobResult, PreviewMaps, TextureSet};
use umber_ui::{ImportedItem, ImportedLibrary};

/// Results the app needs to act on.
pub enum LibraryEvent {
    Scanned { folder: PathBuf, count: usize },
    Preview { id: String, maps: Result<PreviewMaps, String> },
}

pub struct Library {
    ctx: egui::Context,
    worker: AssetWorker,
    folders: Vec<PathBuf>,
    /// Scanned sets per folder, in `folders` order once scanned.
    sets: HashMap<PathBuf, Vec<TextureSet>>,
    /// HDR environments found per folder.
    environments: HashMap<PathBuf, Vec<EnvironmentFile>>,
    thumbs: HashMap<String, egui::TextureHandle>,
    pending_scans: usize,
}

impl Library {
    pub fn new(ctx: egui::Context, folders: Vec<PathBuf>) -> Self {
        let repaint = ctx.clone();
        let worker = AssetWorker::new(move || repaint.request_repaint());
        let mut lib = Self { ctx, worker, folders: Vec::new(), sets: HashMap::new(), environments: HashMap::new(), thumbs: HashMap::new(), pending_scans: 0 };
        for f in folders {
            lib.add_folder(f);
        }
        lib
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Adds and scans a folder; `false` if it was already present.
    pub fn add_folder(&mut self, folder: PathBuf) -> bool {
        if self.folders.contains(&folder) {
            return false;
        }
        self.folders.push(folder.clone());
        self.pending_scans += 1;
        self.worker.submit(Job::Scan(folder));
        true
    }

    /// Removes a folder from the library (files on disk are untouched).
    pub fn remove_folder(&mut self, index: usize) {
        if index < self.folders.len() {
            let f = self.folders.remove(index);
            self.sets.remove(&f);
            self.environments.remove(&f);
        }
    }

    pub fn rescan(&mut self) {
        for f in &self.folders {
            self.pending_scans += 1;
            self.worker.submit(Job::Scan(f.clone()));
        }
    }

    fn all_sets(&self) -> impl Iterator<Item = &TextureSet> {
        self.folders.iter().filter_map(|f| self.sets.get(f)).flatten()
    }

    /// The library folder a texture set was found in.
    pub fn folder_of(&self, id: &str) -> Option<&PathBuf> {
        self.folders.iter().find(|f| self.sets.get(*f).is_some_and(|sets| sets.iter().any(|s| s.id == id)))
    }

    /// HDR environments in all library folders, sorted by name.
    pub fn environments(&self) -> Vec<&EnvironmentFile> {
        let mut v: Vec<&EnvironmentFile> =
            self.folders.iter().filter_map(|f| self.environments.get(f)).flatten().collect();
        v.sort_by_key(|e| e.display_name.to_lowercase());
        v.dedup_by(|a, b| a.path == b.path);
        v
    }

    pub fn scanning(&self) -> bool {
        self.pending_scans > 0
    }

    pub fn get(&self, id: &str) -> Option<&TextureSet> {
        self.all_sets().find(|s| s.id == id)
    }

    /// First set whose name contains `query` (case-insensitive).
    pub fn find(&self, query: &str) -> Option<String> {
        let q = query.to_lowercase();
        self.all_sets()
            .find(|s| s.display_name.to_lowercase().contains(&q) || s.name.to_lowercase().contains(&q))
            .map(|s| s.id.clone())
    }

    pub fn thumbnail(&self, id: &str) -> Option<egui::TextureId> {
        self.thumbs.get(id).map(|t| t.id())
    }

    /// Queues loading a set's preview textures; `false` if the set is unknown.
    pub fn request_preview(&self, id: &str, max_size: u32) -> bool {
        match self.get(id) {
            Some(set) => {
                self.worker.submit(Job::Preview(set.clone(), max_size));
                true
            }
            None => false,
        }
    }

    pub fn poll(&mut self) -> Vec<LibraryEvent> {
        let mut events = Vec::new();
        for r in self.worker.poll() {
            match r {
                JobResult::Scanned { folder, sets, environments } => {
                    self.pending_scans = self.pending_scans.saturating_sub(1);
                    if !self.folders.contains(&folder) {
                        continue; // removed while scanning
                    }
                    for s in &sets {
                        if !self.thumbs.contains_key(&s.id) {
                            self.worker.submit(Job::Thumbnail(s.clone()));
                        }
                    }
                    events.push(LibraryEvent::Scanned { folder: folder.clone(), count: sets.len() });
                    self.environments.insert(folder.clone(), environments);
                    self.sets.insert(folder, sets);
                }
                JobResult::Thumbnail { id, image } => match image {
                    Ok(img) => {
                        let size = [img.width() as usize, img.height() as usize];
                        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                        let handle = self.ctx.load_texture(format!("thumb:{id}"), color, egui::TextureOptions::LINEAR);
                        self.thumbs.insert(id, handle);
                    }
                    Err(e) => log::warn!("thumbnail for {id} failed: {e}"),
                },
                JobResult::Preview { id, maps } => events.push(LibraryEvent::Preview { id, maps }),
            }
        }
        events
    }

    /// Snapshot for the library panel, sorted by name.
    pub fn view(&self) -> ImportedLibrary<'_> {
        let mut sets: Vec<&TextureSet> = self.all_sets().collect();
        sets.sort_by_key(|s| s.display_name.to_lowercase());
        ImportedLibrary {
            folders: &self.folders,
            items: sets
                .into_iter()
                .map(|s| ImportedItem {
                    id: &s.id,
                    name: &s.display_name,
                    detail: match &s.resolution {
                        Some(r) => format!("{r} · {}", s.summary()),
                        None => s.summary(),
                    },
                    thumb: self.thumbnail(&s.id),
                })
                .collect(),
            scanning: self.pending_scans > 0,
        }
    }
}
