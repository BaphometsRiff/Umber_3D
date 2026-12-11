//! The `.umber` project file: a zip holding `project.json` (the layer stack,
//! mesh and library references) and one PNG per painted layer.
//!
//! Meshes and texture sets are referenced, not embedded: the mesh by path
//! (absolute, plus relative to the project file so a folder can be moved as
//! a whole), texture sets by library id plus the library folders that hold
//! them, which are added to the library when the project is opened.

use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use umber_core::{LayerId, Project};
use zip::write::SimpleFileOptions;

pub const EXTENSION: &str = "umber";
const FORMAT: &str = "umber-project";
const VERSION: u32 = 1;
const MANIFEST: &str = "project.json";

/// Where the project's mesh lives. `None` in [`ProjectFile::mesh`] means the
/// built-in preview sphere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshRef {
    pub path: PathBuf,
    /// Relative to the project file's folder, when it can be expressed so.
    #[serde(default)]
    pub relative: Option<PathBuf>,
}

impl MeshRef {
    pub fn new(mesh: &Path, project: &Path) -> Self {
        let relative = project.parent().and_then(|dir| relative_path(mesh, dir));
        Self { path: mesh.to_path_buf(), relative }
    }

    /// The mesh file to open: next to the project first (the folder may
    /// have moved), then the absolute path.
    pub fn resolve(&self, project: &Path) -> Option<PathBuf> {
        let near = self.relative.as_ref().and_then(|r| project.parent().map(|d| d.join(r)));
        near.into_iter().chain([self.path.clone()]).find(|p| p.is_file())
    }
}

#[derive(Serialize, Deserialize)]
struct PaintEntry {
    layer: LayerId,
    file: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    project: Project,
    #[serde(default)]
    mesh: Option<MeshRef>,
    #[serde(default)]
    library_folders: Vec<PathBuf>,
    #[serde(default)]
    paint: Vec<PaintEntry>,
}

/// Everything a project file holds, decoded.
#[derive(Debug)]
pub struct ProjectFile {
    pub project: Project,
    pub mesh: Option<MeshRef>,
    pub library_folders: Vec<PathBuf>,
    /// Paint per layer: RGBA8, red = painted, green = erased.
    pub paint: Vec<(LayerId, RgbaImage)>,
}

/// Writes the project next to `path` first, then renames it over `path`, so
/// a failed save never leaves a half-written file behind.
pub fn save(path: &Path, file: &ProjectFile) -> Result<(), String> {
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    let result = std::fs::File::create(&tmp)
        .map_err(|e| e.to_string())
        .and_then(|f| write(std::io::BufWriter::new(f), file));
    match result.and_then(|()| std::fs::rename(&tmp, path).map_err(|e| e.to_string())) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn load(path: &Path) -> Result<ProjectFile, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    read(std::io::BufReader::new(f))
}

fn write<W: Write + Seek>(w: W, file: &ProjectFile) -> Result<(), String> {
    let err = |e: zip::result::ZipError| e.to_string();
    let mut zip = zip::ZipWriter::new(w);
    let paint: Vec<PaintEntry> =
        file.paint.iter().map(|(id, _)| PaintEntry { layer: *id, file: format!("paint/layer_{}.png", id.0) }).collect();
    let manifest = Manifest {
        format: FORMAT.into(),
        version: VERSION,
        project: file.project.clone(),
        mesh: file.mesh.clone(),
        library_folders: file.library_folders.clone(),
        paint,
    };
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    zip.start_file(MANIFEST, SimpleFileOptions::default()).map_err(err)?;
    zip.write_all(&json).map_err(|e| e.to_string())?;
    // PNGs are already compressed.
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (entry, (_, img)) in manifest.paint.iter().zip(&file.paint) {
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        zip.start_file(entry.file.as_str(), stored).map_err(err)?;
        zip.write_all(&png).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(err)?.flush().map_err(|e| e.to_string())
}

fn read<R: Read + Seek>(r: R) -> Result<ProjectFile, String> {
    let mut zip = zip::ZipArchive::new(r).map_err(|_| "not a Umber project (not a zip file)".to_string())?;
    let json: serde_json::Value = {
        let entry = zip.by_name(MANIFEST).map_err(|_| "not a Umber project (no project.json)".to_string())?;
        serde_json::from_reader(entry).map_err(|e| format!("damaged project.json: {e}"))?
    };
    // Check the header before the rest, whose layout may differ in newer versions.
    if json.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err("not a Umber project".into());
    }
    let version = json.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
    if version > VERSION as u64 {
        return Err(format!("this project was saved by a newer Umber (format {version}); update to open it"));
    }
    let manifest: Manifest = serde_json::from_value(json).map_err(|e| format!("damaged project.json: {e}"))?;
    let mut project = manifest.project;
    project.sanitize();
    let mut paint = Vec::new();
    for e in manifest.paint {
        if project.layer(e.layer).is_none() {
            continue;
        }
        let mut bytes = Vec::new();
        zip.by_name(&e.file)
            .and_then(|mut f| Ok(f.read_to_end(&mut bytes)?))
            .map_err(|err| format!("missing {}: {err}", e.file))?;
        let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(|err| format!("damaged {}: {err}", e.file))?;
        paint.push((e.layer, img.to_rgba8()));
    }
    Ok(ProjectFile { project, mesh: manifest.mesh, library_folders: manifest.library_folders, paint })
}

/// `path` relative to `base` (both absolute), with `..` where needed; `None`
/// on different drives.
fn relative_path(path: &Path, base: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let a: Vec<Component> = path.components().collect();
    let b: Vec<Component> = base.components().collect();
    if a.first() != b.first() {
        return None;
    }
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &a[common..] {
        out.push(c);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ProjectFile {
        let project = Project::demo();
        let wear = project.layers.iter().find(|l| l.name == "Edge Wear").unwrap().id;
        let mut img = RgbaImage::new(64, 64);
        img.put_pixel(3, 5, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(60, 9, image::Rgba([0, 200, 0, 128]));
        ProjectFile {
            project,
            mesh: Some(MeshRef { path: PathBuf::from("C:/assets/robot.fbx"), relative: Some("robot.fbx".into()) }),
            library_folders: vec![PathBuf::from("D:/materials")],
            paint: vec![(wear, img)],
        }
    }

    #[test]
    fn round_trip() {
        let f = sample();
        let mut buf = std::io::Cursor::new(Vec::new());
        write(&mut buf, &f).unwrap();
        buf.set_position(0);
        let back = read(buf).unwrap();
        assert_eq!(back.project, f.project);
        assert_eq!(back.mesh, f.mesh);
        assert_eq!(back.library_folders, f.library_folders);
        assert_eq!(back.paint.len(), 1);
        assert_eq!(back.paint[0].0, f.paint[0].0);
        assert_eq!(back.paint[0].1, f.paint[0].1);
    }

    #[test]
    fn paint_for_missing_layers_is_dropped() {
        let mut f = sample();
        f.paint[0].0 = LayerId(999);
        let mut buf = std::io::Cursor::new(Vec::new());
        write(&mut buf, &f).unwrap();
        buf.set_position(0);
        assert!(read(buf).unwrap().paint.is_empty());
    }

    #[test]
    fn rejects_other_files() {
        assert!(read(std::io::Cursor::new(b"hello".to_vec())).unwrap_err().contains("not a Umber project"));
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut buf);
        zip.start_file(MANIFEST, SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"format":"umber-project","version":99,"project":{}}"#).unwrap();
        zip.finish().unwrap();
        buf.set_position(0);
        assert!(read(buf).unwrap_err().contains("newer Umber"));
    }

    #[test]
    fn save_writes_atomically_and_loads() {
        let dir = std::env::temp_dir().join(format!("umber_project_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.umber");
        save(&path, &sample()).unwrap();
        assert!(!path.with_extension("umber.tmp").exists());
        assert_eq!(load(&path).unwrap().project, Project::demo());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn relative_paths() {
        let base = Path::new("D:/work/proj");
        assert_eq!(relative_path(Path::new("D:/work/proj/m/a.fbx"), base), Some(PathBuf::from("m/a.fbx")));
        assert_eq!(relative_path(Path::new("D:/work/other/a.fbx"), base), Some(PathBuf::from("../other/a.fbx")));
        assert_eq!(relative_path(Path::new("C:/a.fbx"), base), None);
    }
}
