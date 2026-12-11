//! Loading meshes on a background thread and preparing them for the viewport.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use umber_render::{MeshData, Vertex};

/// What the UI shows about the current mesh.
#[derive(Clone)]
pub struct MeshInfo {
    /// The file it was loaded from (saved in projects).
    pub path: PathBuf,
    pub name: String,
    pub format: &'static str,
    pub triangles: usize,
    pub vertices: usize,
    pub has_uvs: bool,
    pub notes: Vec<String>,
}

impl MeshInfo {
    pub fn summary(&self) -> String {
        format!("{} ({}) · {} tris", self.name, self.format, group_thousands(self.triangles))
    }
}

pub struct MeshLoader {
    ctx: egui::Context,
    tx: Sender<(PathBuf, Result<umber_mesh::Mesh, String>)>,
    rx: Receiver<(PathBuf, Result<umber_mesh::Mesh, String>)>,
    pub loading: Option<PathBuf>,
}

impl MeshLoader {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self { ctx, tx, rx, loading: None }
    }

    pub fn load(&mut self, path: PathBuf) {
        self.loading = Some(path.clone());
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::Builder::new()
            .name("umber-mesh".into())
            .spawn(move || {
                let r = umber_mesh::load(&path).map_err(|e| e.to_string());
                let _ = tx.send((path, r));
                ctx.request_repaint();
            })
            .expect("spawn mesh thread");
    }

    /// A finished load for the most recent request, if any.
    pub fn poll(&mut self) -> Option<(PathBuf, Result<umber_mesh::Mesh, String>)> {
        let mut latest = None;
        for (path, r) in self.rx.try_iter() {
            if self.loading.as_deref() == Some(path.as_path()) {
                latest = Some((path, r));
            }
        }
        if latest.is_some() {
            self.loading = None;
        }
        latest
    }
}

/// GPU vertex data for a mesh, centred on the origin and scaled to fit a
/// radius-1 sphere so the default camera frames it. The source mesh keeps its
/// real size for export.
pub fn to_gpu(mesh: &umber_mesh::Mesh) -> (MeshData, MeshInfo) {
    let (min, max) = mesh.bounds();
    let center = [0, 1, 2].map(|i| (min[i] + max[i]) * 0.5);
    let radius = (0..3).map(|i| (max[i] - min[i]) * 0.5).map(|h| h * h).sum::<f32>().sqrt().max(1e-6);
    let s = 1.0 / radius;
    let vertices = (0..mesh.positions.len())
        .map(|i| Vertex {
            position: [0, 1, 2].map(|c| (mesh.positions[i][c] - center[c]) * s),
            normal: mesh.normals[i],
            uv: mesh.uvs[i],
            tangent: mesh.tangents[i],
        })
        .collect();
    let info = MeshInfo {
        path: PathBuf::new(),
        name: mesh.name.clone(),
        format: mesh.format,
        triangles: mesh.triangle_count(),
        vertices: mesh.positions.len(),
        has_uvs: mesh.has_uvs,
        notes: mesh.notes.clone(),
    };
    (MeshData { vertices, indices: mesh.indices.clone() }, info)
}

pub fn is_mesh_path(p: &Path) -> bool {
    umber_mesh::is_mesh_file(p)
}

fn group_thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands() {
        assert_eq!(group_thousands(15744), "15,744");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn gpu_mesh_is_normalised() {
        let m = umber_mesh::Mesh {
            positions: vec![[10., 10., 10.], [14., 10., 10.], [10., 13., 10.]],
            normals: vec![[0., 0., 1.]; 3],
            uvs: vec![[0., 0.]; 3],
            tangents: vec![[1., 0., 0., 1.]; 3],
            indices: vec![0, 1, 2],
            ..Default::default()
        };
        let (gpu, info) = to_gpu(&m);
        assert_eq!(info.triangles, 1);
        let max_r = gpu.vertices.iter().map(|v| v.position.iter().map(|c| c * c).sum::<f32>().sqrt()).fold(0.0, f32::max);
        assert!(max_r <= 1.0 + 1e-5 && max_r > 0.5);
    }
}
