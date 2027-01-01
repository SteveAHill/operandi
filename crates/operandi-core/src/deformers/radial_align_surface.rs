//! Radial Align's Keep Curve: the circle is laid on the mesh's own
//! surface instead of on a flat plane, so a rounded patch keeps the curve it
//! sits on. Operandi's own addition (the maintainer, 2026-12-31); no
//! reference behaviour. Off by default.
//!
//! Each point still gets its place on the flat circle, arc or polygon. It is
//! then moved straight along the shape's own direction until it meets the
//! surface, as a drill would mark it: seen from straight on the shape is
//! exactly round. The surface is the mesh as it was, rounded between its
//! points ([`Surface::at`]), so a coarse cylinder doesn't get flats.
use super::deform_finish::{MovedLead, RadialAlignOptions, Run, SharedRadius};
use super::deform_finish::{radial_targets, run_normal};
use crate::Mesh;
use crate::background_constraint::closest_on_triangle;
use crate::fxhash::{FxHashMap, FxHashSet};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, BTreeSet};

/// Polygons that meet at more than this are a corner, not a curve. 8-sided
/// cylinders (45°) are still round; 6-sided ones keep their flats.
const CREASE_DEGREES: f64 = 50.;
/// A polygon counts as facing the circle when its normal leans at least
/// this much toward it (a cosine).
const FACING: f64 = 1e-3;
/// A loop none of whose polygons lean toward it by this much (a cosine)
/// runs round the shape, like a ring on a tube.
const LEANS: f64 = 0.2;
/// How far past the points and their targets the surface is looked at, as a
/// multiple: a point can be deeper than it is far out.
const REACH: f64 = 1.5;
/// Off the mesh's open border the surface goes on straight, unless it is
/// this steep (a cosine).
const STEEP: f64 = 0.2;
/// Passes that bring a point back in line after the surface's own rounding
/// moved it sideways; each one shrinks the error many times.
const LINE_UP_PASSES: usize = 16;
/// In line enough, as a part of the reach.
const IN_LINE: f64 = 1e-12;
/// An inner point this far (as a part of the reach) from where the drill
/// meets the surface is under an overhang.
const OVERHANG: f64 = 1e-6;
/// Slack at triangle edges, so a line along a shared edge isn't lost.
const EDGE_SLACK: f64 = 1e-9;

/// The way the circle faces and the flat directions across it.
#[derive(Clone, Copy)]
struct Frame {
    origin: DVec3,
    u: DVec3,
    v: DVec3,
    /// Out of the surface.
    out: DVec3,
}
impl Frame {
    fn flat(&self, p: DVec3) -> DVec2 {
        let d = p - self.origin;
        DVec2::new(d.dot(self.u), d.dot(self.v))
    }
    fn depth(&self, p: DVec3) -> f64 {
        (p - self.origin).dot(self.out)
    }
    fn point(&self, flat: DVec2) -> DVec3 {
        self.origin + self.u * flat.x + self.v * flat.y
    }
}

struct Triangle {
    points: [DVec3; 3],
    normals: [DVec3; 3],
    /// Its corners seen along the frame.
    flat: [DVec2; 3],
    middle: DVec3,
    size: f64,
    /// Which sides (0-1, 1-2, 2-0) are the mesh's open border.
    open: [bool; 3],
}

/// Triangles filed by where they lie in the frame, so a point only looks at
/// the few under it.
struct Grid {
    low: DVec2,
    cell: DVec2,
    side: usize,
    cells: Vec<Vec<u32>>,
}
impl Grid {
    /// More cells than this only cost memory.
    const MAX_SIDE: usize = 256;

    fn new(triangles: &[Triangle]) -> Self {
        let corners = || triangles.iter().flat_map(|t| t.flat);
        let low = corners().fold(DVec2::INFINITY, DVec2::min);
        let high = corners().fold(DVec2::NEG_INFINITY, DVec2::max);
        let side = ((triangles.len() as f64).sqrt().ceil() as usize).clamp(1, Self::MAX_SIDE);
        let mut grid = Self {
            low,
            cell: ((high - low) / side as f64).max(DVec2::splat(f64::MIN_POSITIVE)),
            side,
            cells: vec![Vec::new(); side * side],
        };
        for (i, t) in triangles.iter().enumerate() {
            let (x0, y0) = grid.at(t.flat[0].min(t.flat[1]).min(t.flat[2]));
            let (x1, y1) = grid.at(t.flat[0].max(t.flat[1]).max(t.flat[2]));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.cells[y * side + x].push(i as u32);
                }
            }
        }
        grid
    }
    fn at(&self, p: DVec2) -> (usize, usize) {
        let c = (p - self.low) / self.cell;
        let index = |x: f64| (x.max(0.) as usize).min(self.side - 1);
        (index(c.x), index(c.y))
    }
    fn under(&self, p: DVec2) -> &[u32] {
        let (x, y) = self.at(p);
        &self.cells[y * self.side + x]
    }
}

/// The mesh's surface near one run.
struct Surface {
    frame: Frame,
    /// The run goes round the shape, so nothing faces it: points go to the
    /// nearest place on the surface instead of along the frame.
    wraps: bool,
    reach: f64,
    triangles: Vec<Triangle>,
    grid: Grid,
}

/// Polygon normals (unit) and areas, worked out when first asked for.
struct Normals<'a> {
    mesh: &'a Mesh,
    known: FxHashMap<u32, (DVec3, f64)>,
}
impl Normals<'_> {
    fn of(&mut self, f: u32) -> (DVec3, f64) {
        *self.known.entry(f).or_insert_with(|| {
            let mesh = self.mesh;
            if mesh.is_polyline(f as usize) {
                return (DVec3::ZERO, 0.);
            }
            let ring = &mesh.faces[f as usize].vertices;
            let sum = crate::geometry::polygon_maths::cross_sum_indexed(&mesh.vertices, ring);
            (sum.normalize_or_zero(), sum.length())
        })
    }

    /// The surface's direction at polygon `f`'s corner on `point`: the
    /// polygons around it that aren't across a corner of the shape, by area
    /// and angle, so a thin bevel doesn't tip the flat beside it.
    fn corner(&mut self, f: u32, point: u32, around: &[u32]) -> DVec3 {
        let (own, _) = self.of(f);
        let limit = CREASE_DEGREES.to_radians().cos();
        let mut sum = DVec3::ZERO;
        for &g in around {
            let (n, area) = self.of(g);
            if n.dot(own) >= limit {
                sum += n * area * corner_angle(self.mesh, g, point);
            }
        }
        let n = sum.normalize_or_zero();
        if n == DVec3::ZERO { own } else { n }
    }
}

fn corner_angle(mesh: &Mesh, f: u32, point: u32) -> f64 {
    let ring = &mesh.faces[f as usize].vertices;
    let n = ring.len();
    let Some(i) = ring.iter().position(|&v| v == point) else {
        return 0.;
    };
    let at = |i: usize| mesh.vertices[ring[i % n] as usize];
    let (a, b) = (at(i + 1) - at(i), at(i + n - 1) - at(i));
    a.cross(b).length().atan2(a.dot(b))
}

/// The polygons joined to the ones on `points` that come within `reach` of
/// `middle`. Other parts of the mesh are left out, however close they are.
fn nearby_faces(mesh: &Mesh, points: &[u32], middle: DVec3, reach: f64) -> Vec<u32> {
    let around = mesh.point_faces();
    let mates = mesh.side_mates();
    let near = |f: u32| {
        let ring = &mesh.faces[f as usize].vertices;
        let c = mesh.center(f as usize);
        let size = (ring.iter())
            .map(|&v| mesh.vertices[v as usize].distance(c))
            .fold(0., f64::max);
        c.distance(middle) <= reach + size
    };
    let mut seen: FxHashSet<u32> = FxHashSet::default();
    let mut found: Vec<u32> = (points.iter())
        .flat_map(|&v| around.of(v))
        .copied()
        .filter(|&f| !mesh.is_polyline(f as usize) && seen.insert(f))
        .collect();
    let mut next = 0;
    while next < found.len() {
        let f = found[next] as usize;
        next += 1;
        for side in 0..mesh.faces[f].vertices.len() {
            if let Some((g, _)) = mates.of(f, side) {
                let g = g as u32;
                if !seen.contains(&g) && near(g) {
                    seen.insert(g);
                    found.push(g);
                }
            }
        }
    }
    found
}

impl Surface {
    /// The surface round `run`; `also` are more places it has to reach (the
    /// targets, and the points inside the run).
    fn new(mesh: &Mesh, run: &Run, also: impl Iterator<Item = DVec3>) -> Self {
        let pos: Vec<DVec3> = (run.points.iter())
            .map(|&v| mesh.vertices[v as usize])
            .collect();
        let origin = pos.iter().sum::<DVec3>() / pos.len() as f64;
        let reach = (pos.iter().copied().chain(also))
            .map(|p| p.distance(origin))
            .fold(0., f64::max)
            * REACH;
        let mut normals = Normals {
            mesh,
            known: FxHashMap::default(),
        };
        let (out, wraps) = facing(mesh, run, run_normal(&pos), &mut normals);
        let u = out.any_orthonormal_vector();
        let frame = Frame {
            origin,
            u,
            v: out.cross(u),
            out,
        };
        let around = mesh.point_faces();
        let mates = mesh.side_mates();
        let mut triangles = Vec::new();
        for f in nearby_faces(mesh, &run.points, origin, reach) {
            if !wraps && normals.of(f).0.dot(out) < FACING {
                continue;
            }
            let ring = &mesh.faces[f as usize].vertices;
            let corners: Vec<DVec3> = (ring.iter())
                .map(|&v| normals.corner(f, v, around.of(v)))
                .collect();
            // A polygon too broken to split has no surface to follow.
            for t in mesh.surface_triangles(f as usize).unwrap_or_default() {
                let points = t.map(|i| mesh.vertices[ring[i] as usize]);
                let middle = points.iter().sum::<DVec3>() / 3.;
                let open = |a: usize, b: usize| {
                    let n = ring.len();
                    ((a + 1) % n == b && mates.of(f as usize, a).is_none())
                        || ((b + 1) % n == a && mates.of(f as usize, b).is_none())
                };
                triangles.push(Triangle {
                    points,
                    normals: t.map(|i| corners[i]),
                    flat: points.map(|p| frame.flat(p)),
                    middle,
                    size: points.iter().map(|p| p.distance(middle)).fold(0., f64::max),
                    open: [open(t[0], t[1]), open(t[1], t[2]), open(t[2], t[0])],
                });
            }
        }
        Self {
            frame,
            wraps,
            reach,
            grid: Grid::new(&triangles),
            triangles,
        }
    }

    /// The rounded surface over triangle `t` at the corner weights `w`, and
    /// its direction there. Each corner says how far the surface has curved
    /// away from the flat triangle; on a sphere or a cylinder the answer is
    /// exactly on it, at any coarseness, and on a flat it is the triangle.
    fn at(&self, t: usize, w: DVec3) -> (DVec3, DVec3) {
        let t = &self.triangles[t];
        let blend = |of: &[DVec3; 3]| of[0] * w.x + of[1] * w.y + of[2] * w.z;
        let flat = blend(&t.points);
        let normal = blend(&t.normals);
        let length = normal.length();
        let rise: f64 = (0..3)
            .map(|i| w[i] * (t.points[i] - flat).dot(t.normals[i]))
            .sum();
        let normal = normal.normalize_or_zero();
        (flat + normal * (rise / (1. + length)), normal)
    }

    /// The triangle a line through `flat` along the frame meets, the one
    /// closest to `depth` when there are several.
    fn hit(&self, flat: DVec2, depth: f64) -> Option<(usize, DVec3)> {
        let mut best: Option<(f64, usize, DVec3)> = None;
        for &i in self.grid.under(flat) {
            let t = &self.triangles[i as usize];
            let [a, b, c] = t.flat;
            let area = (b - a).perp_dot(c - a);
            if area == 0. {
                continue;
            }
            let y = (flat - a).perp_dot(c - a) / area;
            let z = (b - a).perp_dot(flat - a) / area;
            let w = DVec3::new(1. - y - z, y, z);
            if w.min_element() < -EDGE_SLACK {
                continue;
            }
            let at = (0..3).map(|k| t.points[k] * w[k]).sum::<DVec3>();
            let off = (self.frame.depth(at) - depth).abs();
            if best.is_none_or(|(o, ..)| off < o) {
                best = Some((off, i as usize, w));
            }
        }
        best.map(|(_, i, w)| (i, w))
    }

    /// The nearest place on the surface: its triangle and corner weights.
    fn nearest(&self, p: DVec3) -> Option<(usize, DVec3)> {
        let mut best: Option<(f64, usize, DVec3)> = None;
        for (i, t) in self.triangles.iter().enumerate() {
            let far = best.map_or(f64::INFINITY, |(d, ..)| d);
            if p.distance(t.middle) - t.size >= far {
                continue;
            }
            let [a, b, c] = t.points;
            let q = closest_on_triangle(p, a, b, c);
            let d = q.distance(p);
            if d < far {
                let n = (b - a).cross(c - a);
                let area = n.length_squared();
                if area > 0. {
                    let y = (q - a).cross(c - a).dot(n) / area;
                    let z = (b - a).cross(q - a).dot(n) / area;
                    best = Some((d, i, DVec3::new(1. - y - z, y, z)));
                }
            }
        }
        best.map(|(_, i, w)| (i, w))
    }

    /// Where a point that was at `from` goes for the flat place `to`.
    fn place(&self, from: DVec3, to: DVec3) -> DVec3 {
        if self.wraps {
            return self.nearest(to).map_or(from, |(t, w)| self.at(t, w).0);
        }
        let want = self.frame.flat(to);
        let depth = self.frame.depth(from);
        let mut aim = want;
        let mut best: Option<(f64, DVec3)> = None;
        for _ in 0..LINE_UP_PASSES {
            let Some((t, w)) = self.hit(aim, depth) else {
                break;
            };
            let p = self.at(t, w).0;
            let off = self.frame.flat(p) - want;
            if best.is_none_or(|(o, _)| off.length() < o) {
                best = Some((off.length(), p));
            }
            if off.length() <= self.reach * IN_LINE {
                break;
            }
            aim -= off;
        }
        match best {
            Some((_, p)) => p,
            None => self.past_the_edge(from, want, depth),
        }
    }

    /// A place the surface doesn't reach: off an open border it goes on
    /// straight; past a corner or the shape's outline the point stops there.
    fn past_the_edge(&self, from: DVec3, want: DVec2, depth: f64) -> DVec3 {
        let wanted = self.frame.point(want) + self.frame.out * depth;
        let Some((t, w)) = self.nearest(wanted) else {
            return from;
        };
        let (p, normal) = self.at(t, w);
        let on = |side: usize| w[(side + 2) % 3] <= EDGE_SLACK;
        let open = (0..3).any(|side| self.triangles[t].open[side] && on(side));
        let lean = normal.dot(self.frame.out);
        if !open || lean < STEEP {
            return p;
        }
        let base = self.frame.point(want);
        base + self.frame.out * ((p - base).dot(normal) / lean)
    }
}

/// The run's normal turned to point out of the surface, and whether the run
/// goes round the shape instead of lying on one side of it.
fn facing(mesh: &Mesh, run: &Run, normal: DVec3, normals: &mut Normals) -> (DVec3, bool) {
    let around = mesh.point_faces();
    let faces: BTreeSet<u32> = (run.points.iter())
        .flat_map(|&v| around.of(v))
        .copied()
        .collect();
    let (mut toward, mut away) = (0., 0.);
    for f in faces {
        let (n, area) = normals.of(f);
        let lean = n.dot(normal);
        if lean >= LEANS {
            toward += area * lean;
        } else if lean <= -LEANS {
            away -= area * lean;
        }
    }
    let out = if away > toward { -normal } else { normal };
    // Both ways about as much is a loop round the widest part of a ball.
    (out, f64::max(toward, away) <= 2. * f64::min(toward, away))
}

/// Points inside the runs that hang together, and the runs round them.
struct Inside {
    points: Vec<u32>,
    runs: BTreeSet<usize>,
    /// Each point's neighbours along the mesh's edges.
    rings: BTreeMap<u32, Vec<u32>>,
}

fn insides(mesh: &Mesh, runs: &[Run], inner: &[u32]) -> Vec<Inside> {
    let around = mesh.point_faces();
    let ring = |v: u32| -> Vec<u32> {
        let mut out = BTreeSet::new();
        for &f in around.of(v) {
            let c = &mesh.faces[f as usize].vertices;
            for i in (0..c.len()).filter(|&i| c[i] == v) {
                out.insert(c[(i + 1) % c.len()]);
                out.insert(c[(i + c.len() - 1) % c.len()]);
            }
        }
        out.into_iter().collect()
    };
    let run_of: FxHashMap<u32, usize> = (runs.iter().enumerate())
        .flat_map(|(i, r)| r.points.iter().map(move |&v| (v, i)))
        .collect();
    let mut left: BTreeSet<u32> = inner.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut patch = Inside {
            points: vec![first],
            runs: BTreeSet::new(),
            rings: BTreeMap::new(),
        };
        let mut next = 0;
        while next < patch.points.len() {
            let v = patch.points[next];
            next += 1;
            let ring = ring(v);
            for u in &ring {
                if left.remove(u) {
                    patch.points.push(*u);
                } else if let Some(&r) = run_of.get(u) {
                    patch.runs.insert(r);
                }
            }
            patch.rings.insert(v, ring);
        }
        out.push(patch);
    }
    out
}

/// Spreads the points inside a run evenly between its moved border and lays
/// them on the surface. Smoothing happens flat, as with Flatten, so it
/// evens out the spacing and leaves the curve to the surface.
fn place_inside(
    mesh: &Mesh,
    out: &mut Mesh,
    patch: &Inside,
    surface: &Surface,
    iterations: u32,
    lead: Option<&MovedLead>,
    weight: &dyn Fn(u32) -> f64,
) {
    let old = |v: u32| mesh.vertices[v as usize];
    let overhang = surface.wraps
        || (patch.points.iter())
            .any(|&v| surface.place(old(v), old(v)).distance(old(v)) > surface.reach * OVERHANG);
    // Seen along the frame an overhang would fold up, so there each pass
    // slides the points along the surface itself.
    let settle = |p: DVec3| {
        if !overhang {
            return surface.frame.point(surface.frame.flat(p));
        }
        (surface.nearest(p)).map_or(p, |(t, w)| surface.at(t, w).0)
    };
    let mut at: FxHashMap<u32, DVec3> = FxHashMap::default();
    for (&v, ring) in &patch.rings {
        let shift = (lead.filter(|l| l.inner.contains(&v))).map_or(DVec3::ZERO, |l| l.offset);
        at.insert(v, settle(old(v) + shift));
        for &u in ring.iter().filter(|u| !patch.rings.contains_key(u)) {
            let p = out.vertices[u as usize];
            at.insert(u, if overhang { p } else { settle(p) });
        }
    }
    for _ in 0..iterations {
        let moved: Vec<(u32, DVec3)> = (patch.rings.iter())
            .map(|(&v, ring)| {
                let sum = ring.iter().map(|u| at[u]).sum::<DVec3>();
                let middle = sum / ring.len() as f64;
                (v, if overhang { settle(middle) } else { middle })
            })
            .collect();
        at.extend(moved);
    }
    for &v in &patch.points {
        let (p, k) = (old(v), weight(v));
        if k == 0. {
            continue;
        }
        let to = p + (at[&v] - p) * k;
        out.vertices[v as usize] = if overhang {
            settle(to)
        } else {
            surface.place(p, to)
        };
    }
}

/// Radial Align with Keep Curve on: each run on its own circle, laid on
/// the surface, and the points inside spread between.
pub(super) fn keep_curve(
    mesh: &Mesh,
    runs: &[Run],
    inner: &[u32],
    o: &RadialAlignOptions,
    weight: &dyn Fn(u32) -> f64,
    (lead, shared): (Option<&MovedLead>, Option<&SharedRadius>),
) -> Mesh {
    let mut out = mesh.clone();
    let patches = insides(mesh, runs, inner);
    let mut surfaces: BTreeMap<usize, Surface> = BTreeMap::new();
    for (index, run) in runs.iter().enumerate().filter(|(_, r)| r.points.len() >= 3) {
        let pos: Vec<DVec3> = (run.points.iter())
            .map(|&v| mesh.vertices[v as usize])
            .collect();
        let own = shared.map_or(*o, |s| s.options(index, &pos, o));
        let offset = (lead.filter(|l| l.run == index)).map_or(DVec3::ZERO, |l| l.offset);
        let targets: Vec<DVec3> = (radial_targets(&pos, run.closed, &own).into_iter())
            .map(|t| t + offset)
            .collect();
        let inside = (patches.iter().filter(|p| p.runs.contains(&index)))
            .flat_map(|p| p.points.iter().map(|&v| mesh.vertices[v as usize]));
        let surface = Surface::new(mesh, run, targets.iter().copied().chain(inside));
        for ((&v, &p), t) in run.points.iter().zip(&pos).zip(&targets) {
            let k = weight(v);
            if k != 0. {
                out.vertices[v as usize] = surface.place(p, p + (*t - p) * k);
            }
        }
        surfaces.insert(index, surface);
    }
    for patch in &patches {
        // A patch with a hole has two borders; the outer one sets the way
        // it faces.
        let outer = (patch.runs.iter())
            .filter_map(|r| surfaces.get(r))
            .max_by(|a, b| a.reach.total_cmp(&b.reach));
        if let Some(surface) = outer {
            place_inside(
                mesh,
                &mut out,
                patch,
                surface,
                o.smoothing_iterations,
                lead,
                weight,
            );
        }
    }
    out
}
