//! Convex brushes and swept-box traces, in the style of Quake and Source.

use glam::Vec3;

/// Traces stop this far short of a surface so the next one starts outside it.
const SURFACE_GAP: f32 = 1.0 / 32.0;

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
}

/// An axis-aligned box relative to its origin.
#[derive(Clone, Copy, Debug)]
pub struct Hull {
    pub mins: Vec3,
    pub maxs: Vec3,
}

#[derive(Clone, Debug)]
pub struct Brush {
    planes: Vec<Plane>,
    /// Outward-facing polygons, counter-clockwise, so visuals match collision.
    pub faces: Vec<Vec<Vec3>>,
    mins: Vec3,
    maxs: Vec3,
    /// Bullets go through, which costs them damage.
    pub wooden: bool,
}

/// A piece of wood on a bullet's way: how far it is to its front and its back,
/// and which way those face.
#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    pub enter: f32,
    pub leave: f32,
    pub front: Vec3,
    pub back: Vec3,
}

/// The direction in which a ramp climbs.
#[derive(Clone, Copy, Debug)]
pub enum Uphill {
    PosX,
    NegX,
    PosZ,
    NegZ,
}

impl Brush {
    pub fn cuboid(mins: Vec3, maxs: Vec3) -> Self {
        let c = |x: usize, y: usize, z: usize| {
            let pick = |i: usize, axis: usize| if i == 0 { mins[axis] } else { maxs[axis] };
            Vec3::new(pick(x, 0), pick(y, 1), pick(z, 2))
        };
        Self::from_faces(vec![
            vec![c(0, 0, 0), c(0, 0, 1), c(0, 1, 1), c(0, 1, 0)],
            vec![c(1, 0, 0), c(1, 0, 1), c(1, 1, 1), c(1, 1, 0)],
            vec![c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1)],
            vec![c(0, 1, 0), c(1, 1, 0), c(1, 1, 1), c(0, 1, 1)],
            vec![c(0, 0, 0), c(1, 0, 0), c(1, 1, 0), c(0, 1, 0)],
            vec![c(0, 0, 1), c(1, 0, 1), c(1, 1, 1), c(0, 1, 1)],
        ])
    }

    /// A wedge filling the box's lower half, climbing from floor to top.
    pub fn ramp(mins: Vec3, maxs: Vec3, uphill: Uphill) -> Self {
        let (lo, hi, side_a, side_b) = match uphill {
            Uphill::PosX => (mins.x, maxs.x, mins.z, maxs.z),
            Uphill::NegX => (maxs.x, mins.x, mins.z, maxs.z),
            Uphill::PosZ => (mins.z, maxs.z, mins.x, maxs.x),
            Uphill::NegZ => (maxs.z, mins.z, mins.x, maxs.x),
        };
        let p = |along: f32, y: f32, side: f32| match uphill {
            Uphill::PosX | Uphill::NegX => Vec3::new(along, y, side),
            Uphill::PosZ | Uphill::NegZ => Vec3::new(side, y, along),
        };
        let (la, lb) = (p(lo, mins.y, side_a), p(lo, mins.y, side_b));
        let (ha, hb) = (p(hi, mins.y, side_a), p(hi, mins.y, side_b));
        let (ta, tb) = (p(hi, maxs.y, side_a), p(hi, maxs.y, side_b));
        Self::from_faces(vec![
            vec![la, lb, hb, ha],
            vec![ha, hb, tb, ta],
            vec![la, lb, tb, ta],
            vec![la, ha, ta],
            vec![lb, hb, tb],
        ])
    }

    /// A solid box for collision only, without faces to draw.
    pub fn block(mins: Vec3, maxs: Vec3) -> Self {
        let sides = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|axis| {
            [(axis, maxs), (-axis, mins)].map(|(normal, corner)| Plane {
                normal,
                dist: normal.dot(corner),
            })
        });
        Self {
            planes: sides.collect(),
            faces: Vec::new(),
            mins,
            maxs,
            wooden: false,
        }
    }

    pub fn wooden(self) -> Self {
        Self {
            wooden: true,
            ..self
        }
    }

    /// Where a line of this length goes through, if it does.
    fn crossing(&self, from: Vec3, dir: Vec3, length: f32) -> Option<Crossing> {
        let mut found = Crossing {
            enter: 0.0,
            leave: length,
            front: Vec3::ZERO,
            back: Vec3::ZERO,
        };
        for plane in &self.planes {
            let away = from.dot(plane.normal) - plane.dist;
            let speed = -dir.dot(plane.normal);
            if speed.abs() < 1e-6 {
                if away > 0.0 {
                    return None;
                }
                continue;
            }
            let at = away / speed;
            if speed > 0.0 && at > found.enter {
                (found.enter, found.front) = (at, plane.normal);
            } else if speed < 0.0 && at < found.leave {
                (found.leave, found.back) = (at, plane.normal);
            }
        }
        (found.enter < found.leave).then_some(found)
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.mins, self.maxs)
    }

    /// The same brush turned half way around the middle of the map.
    pub fn turned_around(&self) -> Self {
        let turn = |v: &Vec3| Vec3::new(-v.x, v.y, -v.z);
        let faces = self.faces.iter();
        let turned = faces.map(|face| face.iter().map(turn).collect());
        Self {
            wooden: self.wooden,
            ..Self::from_faces(turned.collect())
        }
    }

    /// Builds a brush from the polygons of a convex solid, in any winding.
    ///
    /// The bounding-box planes added here are enough to sweep boxes against
    /// cuboids and axis-aligned ramps. Arbitrarily rotated brushes will also
    /// need edge bevels, or boxes will catch on their corners.
    fn from_faces(mut faces: Vec<Vec<Vec3>>) -> Self {
        let points = || faces.iter().flatten().copied();
        let mins = points().reduce(Vec3::min).expect("brush has faces");
        let maxs = points().reduce(Vec3::max).expect("brush has faces");
        let center = points().sum::<Vec3>() / points().count() as f32;

        let mut planes: Vec<Plane> = Vec::new();
        for face in &mut faces {
            let mut normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            if normal.dot(face[0] - center) < 0.0 {
                normal = -normal;
                face.reverse();
            }
            planes.push(Plane {
                normal,
                dist: normal.dot(face[0]),
            });
        }
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for (normal, corner) in [(axis, maxs), (-axis, mins)] {
                if !planes.iter().any(|p| p.normal.dot(normal) > 0.9999) {
                    planes.push(Plane {
                        normal,
                        dist: normal.dot(corner),
                    });
                }
            }
        }
        Self {
            planes,
            faces,
            mins,
            maxs,
            wooden: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Trace {
    /// How much of the move completed, from 0 to 1.
    pub fraction: f32,
    pub end: Vec3,
    /// The surface that was hit; zero if nothing was.
    pub normal: Vec3,
    pub start_solid: bool,
}

impl Trace {
    pub fn hit(&self) -> bool {
        self.fraction < 1.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub brushes: Vec<Brush>,
    /// Invisible, above the outer walls. It stops people and portals, but
    /// nothing that is thrown or shot.
    pub fence: Vec<Brush>,
}

impl World {
    /// A level whose outer walls are `half` away from the middle, and that high.
    pub fn walled(brushes: Vec<Brush>, half: Vec3) -> Self {
        // Nobody can fly higher or further than this.
        const FAR: f32 = 16384.0;
        let side = |mins: [f32; 2], maxs: [f32; 2]| {
            let low = Vec3::new(mins[0], half.y, mins[1]);
            Brush::block(low, Vec3::new(maxs[0], FAR, maxs[1]))
        };
        let fence = vec![
            side([half.x, -FAR], [FAR, FAR]),
            side([-FAR, -FAR], [-half.x, FAR]),
            side([-FAR, half.z], [FAR, FAR]),
            side([-FAR, -FAR], [FAR, -half.z]),
        ];
        Self { brushes, fence }
    }

    /// The height of the lowest floor. The street is at 0.
    pub fn bottom(&self) -> f32 {
        let tops = self.brushes.iter().map(|b| b.maxs.y);
        tops.fold(0.0, f32::min)
    }

    pub fn trace(&self, start: Vec3, end: Vec3, hull: Hull) -> Trace {
        Self::trace_brushes(self.brushes.iter(), start, end, hull)
    }

    /// Traces against a choice of brushes.
    pub fn trace_brushes<'a>(
        brushes: impl Iterator<Item = &'a Brush>,
        start: Vec3,
        end: Vec3,
        hull: Hull,
    ) -> Trace {
        let mut trace = Trace {
            fraction: 1.0,
            end,
            normal: Vec3::ZERO,
            start_solid: false,
        };
        let sweep_mins = start.min(end) + hull.mins - Vec3::ONE;
        let sweep_maxs = start.max(end) + hull.maxs + Vec3::ONE;
        let inverse = (end - start).recip();
        for brush in brushes {
            if brush.mins.cmple(sweep_maxs).all()
                && brush.maxs.cmpge(sweep_mins).all()
                && comes_near(brush, start, inverse, hull)
            {
                clip_to_brush(&mut trace, brush, start, end, hull);
            }
        }
        if trace.hit() {
            trace.end = start + (end - start) * trace.fraction;
        }
        trace
    }

    /// Like `trace` for a bullet, which wood doesn't stop.
    pub(crate) fn trace_bullet(&self, start: Vec3, end: Vec3) -> Trace {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let hard = self.brushes.iter().filter(|b| !b.wooden);
        Self::trace_brushes(hard, start, end, point)
    }

    /// All wood between two points, from the first to the last.
    pub fn wood_between(&self, from: Vec3, to: Vec3) -> Vec<Crossing> {
        let length = from.distance(to);
        let dir = (to - from).normalize_or_zero();
        let wood = self.brushes.iter().filter(|b| b.wooden);
        let mut found: Vec<Crossing> = wood.filter_map(|b| b.crossing(from, dir, length)).collect();
        found.sort_by(|a, b| a.enter.total_cmp(&b.enter));
        found
    }

    /// Whether nothing solid lies between two points.
    pub fn is_clear(&self, a: Vec3, b: Vec3) -> bool {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let (mins, maxs) = (a.min(b) - Vec3::ONE, a.max(b) + Vec3::ONE);
        let inverse = (b - a).recip();
        // The first thing in the way settles it.
        !self.brushes.iter().any(|brush| {
            let mut trace = Trace {
                fraction: 1.0,
                end: b,
                normal: Vec3::ZERO,
                start_solid: false,
            };
            if brush.mins.cmple(maxs).all()
                && brush.maxs.cmpge(mins).all()
                && comes_near(brush, a, inverse, point)
            {
                clip_to_brush(&mut trace, brush, a, b, point);
            }
            trace.hit()
        })
    }

    /// Whether a point is outside of everything solid.
    pub fn is_open(&self, point: Vec3) -> bool {
        let none = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        self.is_free(point, none)
    }

    pub fn is_free(&self, pos: Vec3, hull: Hull) -> bool {
        !self.trace(pos, pos, hull).start_solid
    }

    /// Whether a box is at least partly where people can't go.
    pub fn is_fenced(&self, pos: Vec3, hull: Hull) -> bool {
        Self::trace_brushes(self.fence.iter(), pos, pos, hull).start_solid
    }
}

/// Whether a sweep comes near a brush's box at all: a long diagonal misses most
/// of what lies between its ends. `inverse` is 1 / the way it goes.
fn comes_near(brush: &Brush, start: Vec3, inverse: Vec3, hull: Hull) -> bool {
    let low = (brush.mins - hull.maxs - Vec3::ONE - start) * inverse;
    let high = (brush.maxs - hull.mins + Vec3::ONE - start) * inverse;
    // Without movement along an axis these are infinite, which is right. NaN is
    // possible too, but only exactly one unit away, where either answer is.
    let enter = low.min(high).max_element().max(0.0);
    let leave = low.max(high).min_element().min(1.0);
    enter <= leave || enter.is_nan() || leave.is_nan()
}

fn clip_to_brush(trace: &mut Trace, brush: &Brush, start: Vec3, end: Vec3, hull: Hull) {
    let (mut enter, mut leave) = (-1.0f32, 1.0f32);
    let mut normal = Vec3::ZERO;
    let (mut starts_outside, mut ends_outside) = (false, false);

    for plane in &brush.planes {
        // Push the plane out by the hull, then treat the box as a point.
        let nearest = Vec3::select(plane.normal.cmplt(Vec3::ZERO), hull.maxs, hull.mins);
        let dist = plane.dist - nearest.dot(plane.normal);
        let d1 = start.dot(plane.normal) - dist;
        let d2 = end.dot(plane.normal) - dist;
        starts_outside |= d1 > 0.0;
        ends_outside |= d2 > 0.0;

        if d1 > 0.0 && (d2 >= SURFACE_GAP || d2 >= d1) {
            return;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            let f = ((d1 - SURFACE_GAP) / (d1 - d2)).max(0.0);
            if f > enter {
                enter = f;
                normal = plane.normal;
            }
        } else {
            // Exactly there. Any sooner, and someone who touches a slope right
            // at its edge would get inside.
            leave = leave.min(d1 / (d1 - d2));
        }
    }

    if !starts_outside {
        trace.start_solid = true;
        if !ends_outside {
            trace.fraction = 0.0;
        }
        return;
    }
    if enter < leave && enter > -1.0 && enter < trace.fraction {
        trace.fraction = enter;
        trace.normal = normal;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Map;
    use crate::random::Rng;

    /// Skipping what is out of the way must not change any answer.
    #[test]
    fn shortcuts_find_the_same_as_checking_every_brush() {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let body = Hull {
            mins: Vec3::new(-16.0, 0.0, -16.0),
            maxs: Vec3::new(16.0, 72.0, 16.0),
        };
        let (mut hits, mut misses) = (0, 0);
        for (seed, map) in Map::BOMB.into_iter().enumerate() {
            let world = map.load().world;
            let corners: Vec<Vec3> = world
                .brushes
                .iter()
                .flat_map(|b| b.faces.concat())
                .collect();
            let mut rng = Rng::new(seed as u64);
            let mut any = |size: f32| (rng.unit() * 2.0 - 1.0) * size;
            for turn in 0..60_000 {
                // Near corners, exactly on them, and along single axes.
                let at = ((any(0.5) + 0.5) * corners.len() as f32) as usize;
                let near = [0.0, 1.0, 40.0][turn % 3];
                let start = corners[at.min(corners.len() - 1)]
                    + Vec3::new(any(near), any(near), any(near)).round();
                let mut way = Vec3::new(any(1.0), any(0.4), any(1.0)) * [1500.0, 3.0][turn % 2];
                for axis in 0..3 {
                    if any(1.0) < -0.5 {
                        way[axis] = 0.0;
                    }
                }
                for hull in [point, body] {
                    let mut plain = Trace {
                        fraction: 1.0,
                        end: start + way,
                        normal: Vec3::ZERO,
                        start_solid: false,
                    };
                    for brush in &world.brushes {
                        clip_to_brush(&mut plain, brush, start, start + way, hull);
                    }
                    let quick = world.trace(start, start + way, hull);
                    let what = format!("{start} {way} {hull:?}");
                    assert_eq!(quick.fraction, plain.fraction, "{what}");
                    assert_eq!(quick.normal, plain.normal, "{what}");
                    assert_eq!(quick.start_solid, plain.start_solid, "{what}");
                    if hull.maxs == Vec3::ZERO {
                        assert_eq!(world.is_clear(start, start + way), !plain.hit(), "{what}");
                    }
                    *(if plain.hit() { &mut hits } else { &mut misses }) += 1;
                }
            }
        }
        assert!(
            hits > 20_000 && misses > 20_000,
            "{hits} hits, {misses} misses"
        );
    }
}
