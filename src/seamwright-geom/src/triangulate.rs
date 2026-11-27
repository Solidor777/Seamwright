// SPDX-License-Identifier: GPL-3.0-only
//! Triangulation of polygons with holes.

use crate::error::GeomError;
use crate::tolerance::LENGTH_TOLERANCE;
use glam::{DVec2, dvec2};

/// A triangle mesh over a polygon.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::triangulate;
///
/// let t = triangulate(&[vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(0.0, 10.0)]]).unwrap();
/// assert_eq!(t.vertices.len(), 3);
/// assert_eq!(t.triangles.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Triangulation {
    /// The points of every ring in order: the outer ring, then each hole, in millimetres.
    pub vertices: Vec<DVec2>,
    /// Counter-clockwise triangles as indices into `vertices`.
    pub triangles: Vec<[u32; 3]>,
}

/// The z component of the cross product of `a` and `b`.
fn cross(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Twice the signed area, in square millimetres, of the triangle `a`, `b`, `c`; positive when
/// counter-clockwise.
fn orient(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    cross(b - a, c - a)
}

/// Whether `p`, known to be collinear with `a` and `b`, lies within their bounding box.
fn within_box(a: DVec2, b: DVec2, p: DVec2) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

/// Whether the closed segments `a`-`b` and `c`-`d` share any point, touching included.
fn segments_touch(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let (d1, d2, d3, d4) = (
        orient(c, d, a),
        orient(c, d, b),
        orient(a, b, c),
        orient(a, b, d),
    );
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && within_box(c, d, a))
        || (d2 == 0.0 && within_box(c, d, b))
        || (d3 == 0.0 && within_box(a, b, c))
        || (d4 == 0.0 && within_box(a, b, d))
}

/// Whether the turn at `b` of the path `a`, `b`, `c` is straight to within 1e-12 of the sine of
/// the angle, and in which sense: `Some(true)` continues forward, `Some(false)` doubles back.
fn straight(a: DVec2, b: DVec2, c: DVec2) -> Option<bool> {
    let (u, v) = (b - a, c - b);
    (cross(u, v).abs() <= 1e-12 * u.length() * v.length()).then(|| u.dot(v) > 0.0)
}

/// Even-odd point-in-polygon test of `p` against the ring `ring`.
fn inside_ring(p: DVec2, ring: &[DVec2]) -> bool {
    let mut inside = false;
    for (i, &a) in ring.iter().enumerate() {
        let Some(&b) = ring.get((i + 1) % ring.len()) else {
            continue;
        };
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Whether `p` lies inside or on the triangle `a`, `b`, `c` of either orientation.
fn in_triangle(a: DVec2, b: DVec2, c: DVec2, p: DVec2) -> bool {
    let (s1, s2, s3) = (orient(a, b, p), orient(b, c, p), orient(c, a, p));
    let negative = s1 < 0.0 || s2 < 0.0 || s3 < 0.0;
    let positive = s1 > 0.0 || s2 > 0.0 || s3 > 0.0;
    !(negative && positive)
}

/// Removes consecutive repeated points (and a last point equal to the first) from the ring of
/// global indices `ring`.
fn dedupe(vertices: &[DVec2], ring: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for i in ring {
        let Some(&p) = vertices.get(i) else { continue };
        let repeated = out
            .last()
            .and_then(|&l| vertices.get(l))
            .is_some_and(|q| q.distance(p) < LENGTH_TOLERANCE);
        if !repeated {
            out.push(i);
        }
    }
    let wraps = out
        .first()
        .zip(out.last())
        .and_then(|(&f, &l)| vertices.get(f).zip(vertices.get(l)))
        .is_some_and(|(f, l)| out.len() > 1 && f.distance(*l) < LENGTH_TOLERANCE);
    if wraps {
        out.pop();
    }
    out
}

/// Twice the signed area, in square millimetres, of a ring of global indices.
fn ring_area(vertices: &[DVec2], ring: &[usize]) -> f64 {
    ring.iter()
        .enumerate()
        .filter_map(|(i, &a)| {
            let b = ring.get((i + 1) % ring.len())?;
            Some(cross(*vertices.get(a)?, *vertices.get(*b)?))
        })
        .sum()
}

/// The segment from ring entry `i` to the next, as positions.
fn edge(vertices: &[DVec2], ring: &[usize], i: usize) -> Option<(DVec2, DVec2)> {
    let a = vertices.get(*ring.get(i)?)?;
    let b = vertices.get(*ring.get((i + 1) % ring.len())?)?;
    Some((*a, *b))
}

/// Whether any ring crosses, touches or doubles back on itself or another ring.
fn rings_intersect(vertices: &[DVec2], rings: &[Vec<usize>]) -> bool {
    for (ri, ring) in rings.iter().enumerate() {
        for i in 0..ring.len() {
            let Some((a, b)) = edge(vertices, ring, i) else {
                continue;
            };
            let next_pos = vertices.get(ring.get((i + 2) % ring.len()).copied().unwrap_or(0));
            if let Some(&c) = next_pos
                && straight(a, b, c) == Some(false)
            {
                return true;
            }
            for (rj, other) in rings.iter().enumerate().skip(ri) {
                let start = if rj == ri { i + 2 } else { 0 };
                for j in start..other.len() {
                    let wraps_to_start = rj == ri && i == 0 && j + 1 == ring.len();
                    if wraps_to_start {
                        continue;
                    }
                    let Some((c, d)) = edge(vertices, other, j) else {
                        continue;
                    };
                    let boxes_overlap = a.x.min(b.x) <= c.x.max(d.x)
                        && c.x.min(d.x) <= a.x.max(b.x)
                        && a.y.min(b.y) <= c.y.max(d.y)
                        && c.y.min(d.y) <= a.y.max(b.y);
                    if boxes_overlap && segments_touch(a, b, c, d) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// The position in `polygon` of a vertex visible from `m`, a point of a hole to the left of the
/// polygon boundary.
///
/// Algorithm: Eberly 2008, "Triangulation by Ear Clipping", Geometric Tools. A ray from `m` in
/// +x hits the nearest edge; the end of that edge with the larger x is visible unless a reflex
/// vertex lies in the triangle of `m`, the hit and that end, in which case the reflex vertex
/// with the smallest angle to the ray is.
fn visible_vertex(vertices: &[DVec2], polygon: &[usize], m: DVec2) -> Result<usize, GeomError> {
    let n = polygon.len();
    let pos = |k: usize| polygon.get(k % n).and_then(|&i| vertices.get(i)).copied();
    let mut hit: Option<(f64, usize)> = None;
    for k in 0..n {
        let (Some(a), Some(b)) = (pos(k), pos(k + 1)) else {
            continue;
        };
        if a.y == b.y || m.y < a.y.min(b.y) || m.y > a.y.max(b.y) {
            continue;
        }
        let x = a.x + (m.y - a.y) / (b.y - a.y) * (b.x - a.x);
        if x >= m.x && hit.is_none_or(|(hx, _)| x < hx) {
            hit = Some((x, k));
        }
    }
    let outside = GeomError::Triangulation {
        reason: "hole_outside",
    };
    let (ix, edge_start) = hit.ok_or(outside.clone())?;
    let (Some(a), Some(b)) = (pos(edge_start), pos(edge_start + 1)) else {
        return Err(outside);
    };
    let (p_at, p) = if a.x > b.x {
        (edge_start, a)
    } else {
        ((edge_start + 1) % n, b)
    };
    if p.y == m.y {
        return Ok(p_at);
    }
    let hit_point = dvec2(ix, m.y);
    let mut best: Option<(usize, f64, f64)> = None;
    for k in 0..n {
        let (Some(prev), Some(r), Some(next)) = (pos(k + n - 1), pos(k), pos(k + 1)) else {
            continue;
        };
        if k == p_at || r == p || cross(r - prev, next - r) >= 0.0 {
            continue;
        }
        if !in_triangle(m, hit_point, p, r) {
            continue;
        }
        let angle = (r.y - m.y).abs().atan2(r.x - m.x);
        let distance = r.distance_squared(m);
        let better = best.is_none_or(|(_, ba, bd)| angle < ba || (angle == ba && distance < bd));
        if better {
            best = Some((k, angle, distance));
        }
    }
    Ok(best.map_or(p_at, |(k, _, _)| k))
}

/// Joins every hole into the outer ring through a bridge to a visible vertex, largest x first.
fn bridge_holes(
    vertices: &[DVec2],
    mut polygon: Vec<usize>,
    mut holes: Vec<Vec<usize>>,
) -> Result<Vec<usize>, GeomError> {
    let max_x = |ring: &Vec<usize>| {
        ring.iter()
            .filter_map(|&i| vertices.get(i))
            .fold(f64::NEG_INFINITY, |m, p| m.max(p.x))
    };
    holes.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for hole in holes {
        let start = hole
            .iter()
            .enumerate()
            .filter_map(|(k, &i)| vertices.get(i).map(|p| (k, p.x)))
            .fold(None, |best: Option<(usize, f64)>, (k, x)| {
                best.filter(|&(_, bx)| bx >= x).or(Some((k, x)))
            })
            .map_or(0, |(k, _)| k);
        let Some(&m_index) = hole.get(start) else {
            continue;
        };
        let Some(&m) = vertices.get(m_index) else {
            continue;
        };
        let at = visible_vertex(vertices, &polygon, m)?;
        let Some(&bridge_end) = polygon.get(at) else {
            continue;
        };
        let mut insert: Vec<usize> = hole
            .iter()
            .skip(start)
            .chain(hole.iter().take(start))
            .copied()
            .collect();
        insert.push(m_index);
        insert.push(bridge_end);
        polygon.splice(at + 1..at + 1, insert);
    }
    Ok(polygon)
}

/// Whether the polygon vertex at `k` turns clockwise or straight.
fn is_reflex(vertices: &[DVec2], polygon: &[usize], k: usize) -> bool {
    let n = polygon.len();
    let at = |i: usize| polygon.get(i % n).and_then(|&v| vertices.get(v)).copied();
    match (at(k + n - 1), at(k), at(k + 1)) {
        (Some(a), Some(b), Some(c)) => cross(b - a, c - b) <= 0.0,
        _ => false,
    }
}

/// Cuts `polygon`, a counter-clockwise ring that may repeat bridge vertices, into triangles.
///
/// Algorithm: ear clipping (Eberly 2008, "Triangulation by Ear Clipping", Geometric Tools). A
/// vertex is an ear when it turns counter-clockwise and no reflex vertex lies in or on its
/// triangle, ignoring vertices at the triangle's own corner positions. A vertex on a straight
/// line between its neighbours is dropped without a triangle. A pass that finds no ear reports
/// `self_intersecting`.
fn clip_ears(vertices: &[DVec2], polygon: &mut Vec<usize>) -> Result<Vec<[usize; 3]>, GeomError> {
    let mut triangles = Vec::new();
    let mut cursor = 0;
    let failure = GeomError::Triangulation {
        reason: "self_intersecting",
    };
    while polygon.len() > 3 {
        let n = polygon.len();
        let mut clipped = false;
        for offset in 0..n {
            let i = (cursor + offset) % n;
            let (ip, inx) = ((i + n - 1) % n, (i + 1) % n);
            let ids = (polygon.get(ip), polygon.get(i), polygon.get(inx));
            let (Some(&pi), Some(&ci), Some(&ni)) = ids else {
                continue;
            };
            let (Some(&a), Some(&b), Some(&c)) =
                (vertices.get(pi), vertices.get(ci), vertices.get(ni))
            else {
                continue;
            };
            if straight(a, b, c) == Some(true) {
                polygon.remove(i);
                clipped = true;
                cursor = i.saturating_sub(1);
                break;
            }
            if cross(b - a, c - b) <= 0.0 {
                continue;
            }
            let blocked = polygon.iter().enumerate().any(|(k, &v)| {
                let Some(&p) = vertices.get(v) else {
                    return false;
                };
                p != a
                    && p != b
                    && p != c
                    && is_reflex(vertices, polygon, k)
                    && in_triangle(a, b, c, p)
            });
            if blocked {
                continue;
            }
            triangles.push([pi, ci, ni]);
            polygon.remove(i);
            clipped = true;
            cursor = i.saturating_sub(1);
            break;
        }
        if !clipped {
            return Err(failure);
        }
    }
    if let [pi, ci, ni] = polygon.as_slice()
        && let (Some(&a), Some(&b), Some(&c)) =
            (vertices.get(*pi), vertices.get(*ci), vertices.get(*ni))
        && orient(a, b, c) > 0.0
    {
        triangles.push([*pi, *ci, *ni]);
    }
    Ok(triangles)
}

/// Cuts a polygon with holes into counter-clockwise triangles.
///
/// `rings` holds the outer ring first, then the holes. Ring orientation is normalised
/// internally, and repeated points are tolerated. `vertices` of the result holds the rings'
/// points in order and the triangles index into it; a point on a straight line between its
/// neighbours belongs to no triangle.
///
/// Algorithm: ear clipping with holes joined by bridges (Eberly 2008, "Triangulation by Ear
/// Clipping", Geometric Tools). Holes are bridged in order of their largest x. A crossing
/// check over all ring edges runs before clipping, so a bad ring fails with a reason instead of
/// producing overlapping triangles.
///
/// # Errors
///
/// `GeomError::NonFinite` for a non-finite point;
/// `GeomError::Triangulation { reason: "too_few_points" }` for no ring or a ring of fewer than
/// 3 distinct points; `GeomError::Triangulation { reason: "self_intersecting" }` when any ring
/// crosses, touches or doubles back on itself or another ring; and
/// `GeomError::Triangulation { reason: "hole_outside" }` for a hole not inside the first ring.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_geom::triangulate;
///
/// let square = vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0), dvec2(0.0, 10.0)];
/// let t = triangulate(&[square]).unwrap();
/// assert_eq!(t.triangles.len(), 2);
/// ```
pub fn triangulate(rings: &[Vec<DVec2>]) -> Result<Triangulation, GeomError> {
    let vertices: Vec<DVec2> = rings.iter().flatten().copied().collect();
    if !vertices.iter().all(|p| p.is_finite()) {
        return Err(GeomError::NonFinite);
    }
    let mut cleaned: Vec<Vec<usize>> = Vec::with_capacity(rings.len());
    let mut offset = 0;
    for ring in rings {
        let c = dedupe(&vertices, offset..offset + ring.len());
        if c.len() < 3 {
            return Err(GeomError::Triangulation {
                reason: "too_few_points",
            });
        }
        cleaned.push(c);
        offset += ring.len();
    }
    if cleaned.is_empty() {
        return Err(GeomError::Triangulation {
            reason: "too_few_points",
        });
    }
    if rings_intersect(&vertices, &cleaned) {
        return Err(GeomError::Triangulation {
            reason: "self_intersecting",
        });
    }
    let outer_positions: Vec<DVec2> = cleaned
        .first()
        .map(|r| r.iter().filter_map(|&i| vertices.get(i).copied()).collect())
        .unwrap_or_default();
    for hole in cleaned.iter().skip(1) {
        let inside = hole
            .first()
            .and_then(|&i| vertices.get(i))
            .is_some_and(|&p| inside_ring(p, &outer_positions));
        if !inside {
            return Err(GeomError::Triangulation {
                reason: "hole_outside",
            });
        }
    }
    for (k, ring) in cleaned.iter_mut().enumerate() {
        let area = ring_area(&vertices, ring);
        if (k == 0) == (area < 0.0) {
            ring.reverse();
        }
    }
    let mut iter = cleaned.into_iter();
    let outer = iter.next().unwrap_or_default();
    let mut polygon = bridge_holes(&vertices, outer, iter.collect())?;
    let triangles = clip_ears(&vertices, &mut polygon)?
        .into_iter()
        .map(|t| {
            let to_u32 =
                |i: usize| u32::try_from(i).map_err(|_| GeomError::OutOfRange { what: "length" });
            Ok([to_u32(t[0])?, to_u32(t[1])?, to_u32(t[2])?])
        })
        .collect::<Result<Vec<_>, GeomError>>()?;
    Ok(Triangulation {
        vertices,
        triangles,
    })
}

#[cfg(test)]
mod tests;
