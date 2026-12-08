//! Umber's panels and theme (egui). The 3D viewport itself lives in the
//! app crate because it needs the wgpu renderer.

mod panels;
pub mod theme;
mod widgets;

pub use panels::{layers_panel, library_panel, properties_panel, status_bar, toolbar};

use std::path::PathBuf;

use umber_assets::{Category, LibrarySource, MaterialEntry};

/// One imported texture set as the library panel shows it.
pub struct ImportedItem<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// e.g. "4k · Color · Rough · Normal".
    pub detail: String,
    /// `None` while the thumbnail is still loading.
    pub thumb: Option<egui::TextureId>,
}

/// What the library panel needs to know about imported folders.
pub struct ImportedLibrary<'a> {
    pub folders: &'a [PathBuf],
    pub items: Vec<ImportedItem<'a>>,
    pub scanning: bool,
}

/// Requests from the library panel, handled by the app.
pub enum LibraryAction {
    ApplyBuiltin(MaterialEntry),
    ApplyImported(String),
    ImportFolder,
    RemoveFolder(usize),
    Rescan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Paint,
    Erase,
    Fill,
    Mask,
    Clone,
    Picker,
}

impl Tool {
    pub const ALL: [Tool; 7] = [Tool::Select, Tool::Paint, Tool::Erase, Tool::Fill, Tool::Mask, Tool::Clone, Tool::Picker];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Paint => "Paint",
            Tool::Erase => "Erase",
            Tool::Fill => "Fill",
            Tool::Mask => "Mask",
            Tool::Clone => "Clone",
            Tool::Picker => "Picker",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Tool::Select => "V",
            Tool::Paint => "B",
            Tool::Erase => "E",
            Tool::Fill => "G",
            Tool::Mask => "M",
            Tool::Clone => "S",
            Tool::Picker => "I",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyTab {
    Material,
    Mask,
    Adjust,
}

/// UI-only state that isn't part of the document.
pub struct UiState {
    pub tool: Tool,
    pub brush_size: f32,
    pub brush_strength: f32,
    pub brush_hardness: f32,
    pub brush_spacing: f32,
    pub symmetry_x: bool,
    pub library_source: LibrarySource,
    pub library_filter: Option<Category>,
    pub library_search: String,
    pub library_selected: Option<usize>,
    pub library_selected_imported: Option<String>,
    pub property_tab: PropertyTab,
    pub status: String,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            tool: Tool::Paint,
            brush_size: 48.0,
            brush_strength: 0.8,
            brush_hardness: 0.6,
            brush_spacing: 0.15,
            symmetry_x: false,
            library_source: LibrarySource::Local,
            library_filter: None,
            library_search: String::new(),
            library_selected: None,
            library_selected_imported: None,
            property_tab: PropertyTab::Material,
            status: "Ready".into(),
        }
    }
}
