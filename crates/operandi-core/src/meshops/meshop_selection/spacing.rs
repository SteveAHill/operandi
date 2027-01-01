//! Seeded minimum-distance selection for the Select menu and Mesh Stack.
use super::{Elements, SelKind, SelOp, SelectionSpace, resolve_in};
use crate::meshop_types::SelElement;
use crate::select_tools::Picked;
use crate::{Mode, Result, Scene};
use glam::{DMat4, DVec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Polygons,
    Vertices,
    PolygonIslands,
}

impl Target {
    pub fn label(self) -> &'static str {
        match self {
            Self::Polygons => "Select Polygons by Spacing",
            Self::Vertices => "Select Vertices by Spacing",
            Self::PolygonIslands => "Select Polygon Islands by Spacing",
        }
    }

    pub fn kind(self, options: Options) -> SelKind {
        match self {
            Self::Polygons => SelKind::PolygonsBySpacing(options),
            Self::Vertices => SelKind::VerticesBySpacing(options),
            Self::PolygonIslands => SelKind::PolygonIslandsBySpacing(options),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub seed: u32,
    pub number: u32,
    pub percent: f64,
    pub min_distance: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 0,
            number: 0,
            percent: 10.,
            min_distance: 0.,
        }
    }
}

/// The cell width equals the exclusion distance. Only accepted points in
/// the same cell and its 26 neighbours can rule out a candidate.
#[derive(Default)]
struct Grid(HashMap<[i64; 3], Vec<DVec3>>);

impl Grid {
    fn accept(&mut self, p: DVec3, distance: f64) -> bool {
        if distance == 0. {
            return true;
        }
        let cell = (p / distance).floor().to_array().map(|v| v as i64);
        let [x, y, z] = cell;
        for i in x.saturating_sub(1)..=x.saturating_add(1) {
            for j in y.saturating_sub(1)..=y.saturating_add(1) {
                for k in z.saturating_sub(1)..=z.saturating_add(1) {
                    if self
                        .0
                        .get(&[i, j, k])
                        .is_some_and(|points| points.iter().any(|&q| p.distance(q) < distance))
                    {
                        return false;
                    }
                }
            }
        }
        self.0.entry(cell).or_default().push(p);
        true
    }
}

impl Options {
    fn choose(self, count: usize, position: impl Fn(usize) -> DVec3) -> Result<Vec<bool>> {
        if !self.min_distance.is_finite() || self.min_distance < 0. {
            return Err("Minimum Distance must be finite and non-negative".into());
        }
        if !(0.0..=100.0).contains(&self.percent) {
            return Err("Percentage must be between 0 and 100".into());
        }
        let mut remaining = if self.number == 0 {
            (count as f64 * self.percent / 100.).round() as usize
        } else {
            self.number as usize
        };
        let mut selected = vec![false; count];
        if remaining == 0 {
            return Ok(selected);
        }
        // The same seed visits candidates in the same order for every count.
        let mut order: Vec<_> = (0..count).collect();
        order.sort_unstable_by_key(|&i| {
            let key = (u64::from(self.seed) << 32) | i as u64;
            (crate::vertex_map_texture::random01(key).to_bits(), i)
        });
        let mut grid = Grid::default();
        for i in order {
            if grid.accept(position(i), self.min_distance) {
                selected[i] = true;
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
        Ok(selected)
    }
}

impl Elements<'_> {
    pub(super) fn spaced(&self, target: Target, options: Options) -> Result<Vec<bool>> {
        let mesh = self.mesh;
        match target {
            Target::Vertices => {
                let points = options.choose(mesh.vertices.len(), |i| mesh.vertices[i])?;
                Ok(self.of_points(&points))
            }
            Target::Polygons => {
                let faces = options.choose(mesh.faces.len(), |i| mesh.center(i))?;
                Ok(self.of_polygons(&faces))
            }
            Target::PolygonIslands => {
                let (islands, count) = self.parts();
                let mut sums = vec![(DVec3::ZERO, 0usize); count as usize];
                let mut seen = vec![false; mesh.vertices.len()];
                for (face, &island) in mesh.faces.iter().zip(&islands) {
                    let (sum, n) = &mut sums[island as usize];
                    for &v in &face.vertices {
                        let i = v as usize;
                        if !seen[i] {
                            seen[i] = true;
                            *sum += mesh.vertices[i];
                            *n += 1;
                        }
                    }
                }
                let chosen = options.choose(sums.len(), |i| sums[i].0 / sums[i].1.max(1) as f64)?;
                let faces: Vec<_> = islands.iter().map(|&id| chosen[id as usize]).collect();
                Ok(self.of_polygons(&faces))
            }
        }
    }
}

fn apply<T: Copy + Eq + std::hash::Hash>(old: &[T], picks: Vec<T>, deselect: bool) -> Vec<T> {
    if !deselect {
        return picks;
    }
    let remove: HashSet<_> = picks.into_iter().collect();
    old.iter()
        .copied()
        .filter(|i| !remove.contains(i))
        .collect()
}

/// Run the same row as the stack so conversions and measurement space agree.
pub(crate) fn picked(
    scene: &Scene,
    target: Target,
    options: Options,
    space: SelectionSpace,
    deselect: bool,
) -> Result<Picked> {
    let item = scene
        .active()
        .filter(|i| i.is_mesh())
        .ok_or("Select a mesh first")?;
    let s = &scene.selection;
    let mode = match target {
        Target::Vertices => Mode::Vertex,
        Target::Polygons => Mode::Polygon,
        Target::PolygonIslands => match s.mode {
            Mode::Vertex | Mode::Edge => s.mode,
            _ => Mode::Polygon,
        },
    };
    let element = match mode {
        Mode::Vertex => SelElement::Point,
        Mode::Edge => SelElement::Edge,
        _ => SelElement::Polygon,
    };
    let mut row = SelOp::new(target.kind(options));
    row.space = Some(space);
    let matrix = if space == SelectionSpace::World {
        scene.world_matrix(item.id)?
    } else {
        DMat4::IDENTITY
    };
    let ids = resolve_in(&[row], &item.mesh, element, matrix)?.unwrap_or_default();
    let mut out = Picked {
        mode: Some(mode),
        ..Default::default()
    };
    match element {
        SelElement::Point => out.vertices = Some(apply(&s.vertices, ids, deselect)),
        SelElement::Polygon => out.faces = Some(apply(&s.faces, ids, deselect)),
        SelElement::Edge => {
            let edges = item.mesh.edges();
            let pairs = ids.into_iter().map(|i| edges[i as usize]).collect();
            out.edges = Some(apply(&s.edges, pairs, deselect));
        }
    }
    Ok(out)
}

pub(crate) fn has_spacing(scene: &Scene) -> bool {
    scene.selection_items.items.iter().any(|row| {
        matches!(
            row.kind,
            SelKind::VerticesBySpacing(_)
                | SelKind::PolygonsBySpacing(_)
                | SelKind::PolygonIslandsBySpacing(_)
        )
    })
}
