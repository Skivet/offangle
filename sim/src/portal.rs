//! Portals, and the world as seen by things that can go through them.
//!
//! Portals sit on flat walls, floors and ceilings. People, bullets, grenades,
//! smoke and sight all use the same rules here.

use crate::rifle::Aim;
use crate::world::{Brush, Hull, Trace, World};
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

pub const HALF_WIDTH: f32 = 32.0;
pub const HALF_HEIGHT: f32 = 56.0;
/// How many portals one bullet or line of sight may pass.
const MAX_HOPS: usize = 6;

/// One end of a pair. `up` and `normal` always lie along world axes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Portal {
    pub center: Vec3,
    /// Points out of the wall, into the room.
    pub normal: Vec3,
    pub up: Vec3,
}

/// A fighter's two portals. They work once both are placed.
pub type Pair = [Option<Portal>; 2];

impl Portal {
    /// To the right for someone looking at the portal.
    pub fn right(&self) -> Vec3 {
        self.up.cross(self.normal)
    }

    /// Right, up, and distance in front.
    fn local(&self, point: Vec3) -> Vec3 {
        let away = point - self.center;
        vec3(
            away.dot(self.right()),
            away.dot(self.up),
            away.dot(self.normal),
        )
    }

    pub(crate) fn unfold(self, v: Vec3) -> Vec3 {
        self.center + self.right() * v.x + self.up * v.y + self.normal * v.z
    }

    /// Where a point ends up after going into `self` and out of `exit`.
    pub fn carry_point(&self, exit: &Portal, point: Vec3) -> Vec3 {
        let v = self.local(point);
        exit.unfold(vec3(-v.x, v.y, -v.z))
    }

    pub fn carry_dir(&self, exit: &Portal, dir: Vec3) -> Vec3 {
        let (x, y, z) = (
            dir.dot(self.right()),
            dir.dot(self.up),
            dir.dot(self.normal),
        );
        exit.up * y - exit.right() * x - exit.normal * z
    }

    /// The opening is an ellipse for anything thin.
    pub fn contains(&self, local: Vec3) -> bool {
        let (x, y) = (local.x / HALF_WIDTH, local.y / HALF_HEIGHT);
        x * x + y * y < 1.0
    }

    fn is_behind(&self, brush: &Brush) -> bool {
        let (mins, maxs) = brush.bounds();
        let front = Vec3::select(self.normal.cmpgt(Vec3::ZERO), maxs, mins);
        (front - self.center).dot(self.normal) < 0.5
    }

    /// The edges of the hole, as four blocks reaching into the wall.
    fn frame(&self) -> [Brush; 4] {
        const REACH: f32 = 128.0;
        const DEPTH: f32 = 80.0;
        let block = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let a = self.unfold(vec3(x0, y0, -DEPTH));
            let b = self.unfold(vec3(x1, y1, 0.0));
            Brush::block(a.min(b), a.max(b))
        };
        let (w, h) = (HALF_WIDTH, HALF_HEIGHT);
        [
            block(-REACH, -w, -REACH, REACH),
            block(w, REACH, -REACH, REACH),
            block(-w, w, -REACH, -h),
            block(-w, w, h, REACH),
        ]
    }

    fn overlaps(&self, other: &Portal) -> bool {
        let half = |p: &Portal| p.right().abs() * HALF_WIDTH + p.up.abs() * HALF_HEIGHT;
        let apart = (other.center - self.center).abs();
        let touching = apart.cmplt(half(self) + half(other) + self.normal.abs());
        self.normal.dot(other.normal) > 0.9 && touching.all()
    }
}

/// How the aim changes when something carries a view through a portal.
pub fn carry_aim(entry: &Portal, exit: &Portal, aim: Aim) -> Aim {
    if entry.normal.y == 0.0 && exit.normal.y == 0.0 {
        // Between walls it is a plain turn, which stays exact when looking
        // straight up or down.
        let yaw = |dir: Vec3| (-dir.x).atan2(-dir.z);
        return Aim {
            yaw: aim.yaw + yaw(exit.normal) - yaw(-entry.normal),
            pitch: aim.pitch,
        };
    }
    Aim::towards(entry.carry_dir(exit, aim.dir()))
}

/// The world together with its open portals.
#[derive(Clone, Copy)]
pub struct Space<'a> {
    pub world: &'a World,
    pub portals: &'a [Pair],
}

impl<'a> From<&'a World> for Space<'a> {
    fn from(world: &'a World) -> Self {
        Self {
            world,
            portals: &[],
        }
    }
}

/// One straight piece of a path that may lead through portals.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub from: Vec3,
    pub to: Vec3,
}

#[derive(Clone, Debug)]
pub struct Path {
    pub legs: Vec<Leg>,
    /// Which way it goes in the end.
    pub dir: Vec3,
    /// The surface at the end; zero if nothing was hit.
    pub normal: Vec3,
}

/// The wood a bullet went through.
#[derive(Clone, Debug)]
pub struct Wood {
    pierce: f32,
    /// How far it had travelled at the front and back of each piece.
    parts: Vec<[f32; 2]>,
}

impl Wood {
    /// The share of the damage that is left this far along the way.
    pub fn left_at(&self, travelled: f32) -> f32 {
        let inside = |[a, b]: &[f32; 2]| (travelled.min(*b) - a).max(0.0);
        1.0 - self.parts.iter().map(inside).sum::<f32>() / self.pierce.max(1.0)
    }
}

impl<'a> Space<'a> {
    /// Every way in, with its way out.
    pub fn doors(&self) -> impl Iterator<Item = (&'a Portal, &'a Portal)> + use<'a> {
        self.portals.iter().flat_map(|pair| {
            let both = pair[0].as_ref().zip(pair[1].as_ref());
            both.into_iter().flat_map(|(a, b)| [(a, b), (b, a)])
        })
    }

    /// Like `World::trace`, except that portals are holes in their walls.
    pub fn trace(&self, start: Vec3, end: Vec3, hull: Hull) -> Trace {
        self.trace_with(&[], start, end, hull)
    }

    /// The same for people, who can't leave the level above its walls.
    pub fn trace_person(&self, start: Vec3, end: Vec3, hull: Hull) -> Trace {
        self.trace_with(&self.world.fence, start, end, hull)
    }

    fn trace_with(&self, fence: &[Brush], start: Vec3, end: Vec3, hull: Hull) -> Trace {
        // Usually none, but someone can stand in two at once, in a corner.
        let open: Vec<&Portal> = self.doorways(start, end, hull).collect();
        if open.is_empty() {
            let solid = self.world.brushes.iter().chain(fence);
            return World::trace_brushes(solid, start, end, hull);
        }
        let frames: Vec<Brush> = open.iter().flat_map(|portal| portal.frame()).collect();
        let solid = self.world.brushes.iter();
        let solid = solid.filter(|brush| !open.iter().any(|portal| portal.is_behind(brush)));
        World::trace_brushes(solid.chain(&frames).chain(fence), start, end, hull)
    }

    /// Whether a person fits there.
    pub fn is_free(&self, pos: Vec3, hull: Hull) -> bool {
        !self.trace_person(pos, pos, hull).start_solid
    }

    /// The portals a box is entering or leaving.
    fn doorways(
        &self,
        start: Vec3,
        end: Vec3,
        hull: Hull,
    ) -> impl Iterator<Item = &'a Portal> + use<'a> {
        let (middle, half) = ((hull.mins + hull.maxs) / 2.0, (hull.maxs - hull.mins) / 2.0);
        self.doors().map(|(entry, _)| entry).filter(move |portal| {
            let depth = half.dot(portal.normal.abs());
            let (a, b) = (portal.local(start + middle), portal.local(end + middle));
            a.x.abs() < HALF_WIDTH
                && a.y.abs() < HALF_HEIGHT
                && a.z > -depth - 1.0
                && a.z.min(b.z) - depth < 1.0
        })
    }

    /// The door whose surface a moving point crossed.
    pub fn crossed(&self, before: Vec3, after: Vec3) -> Option<(&'a Portal, &'a Portal)> {
        self.doors().find(|(entry, _)| {
            let (a, b) = (entry.local(before), entry.local(after));
            let inside = b.x.abs() < HALF_WIDTH && b.y.abs() < HALF_HEIGHT;
            a.z >= 0.0 && b.z < 0.0 && inside
        })
    }

    /// Follows a straight line through any portals in its way.
    pub fn ray(&self, from: Vec3, dir: Vec3, range: f32) -> Path {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        self.follow(from, dir, range, |a, b| self.world.trace(a, b, point))
    }

    /// The way of a bullet that gets through `pierce` units of wood. Also says
    /// how much of its damage is left along the way.
    pub fn bullet(&self, from: Vec3, dir: Vec3, range: f32, pierce: f32) -> (Path, Wood) {
        let mut path = self.follow(from, dir, range, |a, b| self.world.trace_bullet(a, b));
        let mut wood = Wood {
            pierce,
            parts: Vec::new(),
        };
        let (mut before, mut used) = (0.0, 0.0);
        for i in 0..path.legs.len() {
            let leg = path.legs[i];
            for part in self.world.wood_between(leg.from, leg.to) {
                used += part.leave - part.enter;
                if used >= pierce {
                    // Too much for it, so it stays in the front.
                    let dir = (leg.to - leg.from).normalize_or_zero();
                    path.legs.truncate(i + 1);
                    path.legs[i].to = leg.from + dir * (part.enter - 0.05).max(0.0);
                    path.dir = dir;
                    path.normal = part.front;
                    return (path, wood);
                }
                wood.parts.push([before + part.enter, before + part.leave]);
            }
            before += leg.from.distance(leg.to);
        }
        (path, wood)
    }

    fn follow(
        &self,
        from: Vec3,
        dir: Vec3,
        range: f32,
        trace: impl Fn(Vec3, Vec3) -> Trace,
    ) -> Path {
        let (mut from, mut dir, mut left) = (from, dir, range);
        let mut legs = Vec::new();
        loop {
            let wall = trace(from, from + dir * left);
            let length = left * wall.fraction;
            let entered = self
                .doors()
                .filter_map(|(entry, exit)| {
                    let start = entry.local(from);
                    let speed = -dir.dot(entry.normal);
                    let at = start.z / speed;
                    let ahead = speed > 1e-5 && start.z > 0.0 && at <= length + 1.0;
                    (ahead && entry.contains(entry.local(from + dir * at)))
                        .then_some((at, entry, exit))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            match entered.filter(|_| legs.len() < MAX_HOPS) {
                Some((at, entry, exit)) => {
                    let to = from + dir * at;
                    legs.push(Leg { from, to });
                    from = entry.carry_point(exit, to) + exit.normal * 0.05;
                    dir = entry.carry_dir(exit, dir);
                    left = (left - at).max(0.01);
                }
                None => {
                    legs.push(Leg { from, to: wall.end });
                    return Path {
                        legs,
                        dir,
                        normal: wall.normal,
                    };
                }
            }
        }
    }

    /// Where a sound from `source` seems to come from, and whether nothing
    /// muffles it. A portal you could see lets it through: then it comes from
    /// the opening, as far off as it really travelled.
    pub fn hear(&self, ear: Vec3, source: Vec3) -> (Vec3, bool) {
        // Walls make a way seem longer.
        let effort = |far: f32, clear: bool| far * if clear { 1.0 } else { 1.6 };
        let clear = self.world.is_clear(ear, source);
        let mut best = (source, clear);
        let mut least = effort(ear.distance(source), clear);
        let front = |portal: &Portal| portal.center + portal.normal * 2.0;
        for (entry, exit) in self.doors() {
            let way = front(entry) - ear;
            let far = way.length() + exit.center.distance(source);
            if far >= least || !self.world.is_clear(ear, front(entry)) {
                continue;
            }
            let clear = self.world.is_clear(front(exit), source);
            if effort(far, clear) < least {
                least = effort(far, clear);
                best = (ear + way.normalize_or(-entry.normal) * far, clear);
            }
        }
        best
    }

    /// Whether a line could go through any opening. A quick look before `ray`,
    /// so it ignores walls and is a little generous.
    fn meets_door(&self, from: Vec3, way: Vec3) -> bool {
        // As far behind the end as `follow` still looks.
        let last = 1.0 + 1.0 / way.length();
        self.doors().any(|(entry, _)| {
            let (start, speed) = (entry.local(from), -way.dot(entry.normal));
            let at = start.z / speed;
            let ahead = speed > 0.0 && start.z > 0.0 && at <= last;
            let spot = entry.local(from + way * at);
            ahead && spot.x.abs() < HALF_WIDTH + 1.0 && spot.y.abs() < HALF_HEIGHT + 1.0
        })
    }

    /// Where `point` appears to be from `eye`: at its real place, or behind a
    /// portal through which it can be seen. `None` if it is out of sight.
    pub fn sight(&self, eye: Vec3, point: Vec3) -> Option<Vec3> {
        if self.world.is_clear(eye, point) {
            return Some(point);
        }
        self.doors().find_map(|(entry, exit)| {
            let image = exit.carry_point(entry, point);
            let away = image - eye;
            let in_front = entry.local(eye).z > 0.0 && entry.local(image).z < 0.0;
            if !in_front || !self.meets_door(eye, away) {
                return None;
            }
            let path = self.ray(eye, away.normalize(), away.length());
            let arrives = path.legs.len() > 1 && path.legs.last()?.to.distance(point) < 3.0;
            arrives.then_some(image)
        })
    }
}

/// Finds the spot for a portal shot along `dir`, moving it a little if it
/// would not fit exactly where it hit. `taken` are portals to keep clear of.
pub fn place(
    world: &World,
    from: Vec3,
    dir: Vec3,
    taken: impl Iterator<Item = Portal> + Clone,
) -> Option<Portal> {
    let point = Hull {
        mins: Vec3::ZERO,
        maxs: Vec3::ZERO,
    };
    let hit = world.trace(from, from + dir * 8192.0, point);
    if !hit.hit() || hit.normal.abs().max_element() < 0.999 {
        return None;
    }
    let normal = hit.normal.round();
    let up = if normal.y == 0.0 {
        Vec3::Y
    } else if dir.x.abs() > dir.z.abs() {
        Vec3::X * dir.x.signum()
    } else {
        Vec3::Z * dir.z.signum()
    };
    // The trace stops just short of the wall; sit exactly on it.
    let on_wall = world.trace(hit.end, hit.end - normal, point);
    let gap = (on_wall.end - hit.end).dot(-normal) + 1.0 / 32.0;
    let center = hit.end - normal * gap.min(0.1);

    let base = Portal { center, normal, up };
    let fits = |portal: &Portal| {
        let mut edge = [-1.0, 0.0, 1.0].into_iter().flat_map(|x| {
            [-1.0, 0.0, 1.0].map(|y| (x * (HALF_WIDTH - 0.5), y * (HALF_HEIGHT - 0.5)))
        });
        let backed = edge.all(|(x, y)| {
            let start = portal.unfold(vec3(x, y, 2.0));
            let back = world.trace(start, start - normal * 4.0, point);
            back.hit() && !back.start_solid && (back.fraction * 4.0 - 2.0).abs() < 0.2
        });
        let a = portal.unfold(vec3(0.5 - HALF_WIDTH, 0.5 - HALF_HEIGHT, 1.0));
        let b = portal.unfold(vec3(HALF_WIDTH - 0.5, HALF_HEIGHT - 0.5, 12.0));
        let room = Hull {
            mins: a.min(b),
            maxs: a.max(b),
        };
        backed
            && world.is_free(Vec3::ZERO, room)
            && !world.is_fenced(Vec3::ZERO, room)
            && !taken.clone().any(|other| portal.overlaps(&other))
    };

    let mut shifts: Vec<(f32, f32)> = (-17..=17)
        .flat_map(|x| (-14..=14).map(move |y| (x as f32 * 4.0, y as f32 * 4.0)))
        .collect();
    shifts.sort_by(|a, b| (a.0.hypot(a.1)).total_cmp(&b.0.hypot(b.1)));
    let shifted = |x: f32, y: f32| Portal {
        center: base.unfold(vec3(x, y, 0.0)),
        ..base
    };
    let mut portal = shifts
        .into_iter()
        .map(|(x, y)| shifted(x, y))
        .find(|p| fits(p))?;

    // Close to the floor, stand on it, so walking in needs no jump. It may also
    // have ended up slightly inside the floor, where nobody could walk out.
    if normal.y == 0.0 {
        let middle = portal.unfold(Vec3::Z * 2.0);
        let floor = world.trace(middle, middle - Vec3::Y * (HALF_HEIGHT + 24.0), point);
        if floor.hit() && !floor.start_solid {
            let standing = Portal {
                center: portal.center.with_y(floor.end.y + HALF_HEIGHT),
                ..portal
            };
            portal = if fits(&standing) { standing } else { portal };
        }
    }
    Some(portal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Map;
    use crate::random::Rng;

    /// The quick look before following a line through portals must never hide
    /// anything.
    #[test]
    fn a_line_that_goes_through_portals_meets_a_door() {
        let mut through = 0;
        for (seed, map) in Map::BOMB.into_iter().enumerate() {
            let level = map.load();
            let mut rng = Rng::new(seed as u64);
            let mut any = |size: f32| (rng.unit() * 2.0 - 1.0) * size;
            for _ in 0..20 {
                let mut portals: Vec<Pair> = vec![[None; 2]; 4];
                for _ in 0..60 {
                    let from = vec3(any(1200.0), any(60.0) + 80.0, any(1200.0));
                    let dir = vec3(any(1.0), any(0.3), any(1.0)).normalize();
                    let taken = portals.iter().flatten().flatten().copied();
                    let taken: Vec<Portal> = taken.collect();
                    let free = portals.iter_mut().flatten().find(|p| p.is_none());
                    let Some(free) = free.filter(|_| level.world.is_open(from)) else {
                        continue;
                    };
                    *free = place(&level.world, from, dir, taken.into_iter());
                }
                let space = Space {
                    world: &level.world,
                    portals: &portals,
                };
                for (entry, _) in space.doors() {
                    for _ in 0..200 {
                        let from = entry.unfold(vec3(any(90.0), any(90.0), any(200.0) + 201.0));
                        let aim = entry.unfold(vec3(any(40.0), any(64.0), 0.0));
                        let way = (aim - from) * (1.0 + any(0.2));
                        let path = space.ray(from, way.normalize(), way.length());
                        if path.legs.len() > 1 {
                            through += 1;
                            assert!(space.meets_door(from, way), "{from} {way}");
                        }
                    }
                }
            }
        }
        assert!(through > 10_000, "only {through} lines went through");
    }
}
