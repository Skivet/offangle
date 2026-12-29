//! Finds walking routes. The map of walkable spots is built from the level's
//! collision, so new levels need no extra work.

use crate::arena::Level;
use crate::movement::{self, State};
use crate::portal::{HALF_HEIGHT, Pair, Portal};
use crate::{Hull, TICK, Tuning, World};
use glam::{Vec2, Vec3, vec2, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const SPACING: f32 = 48.0;
const STEP_UP: f32 = 18.0;
const WALKABLE_Y: f32 = 0.7;
/// Bots take a portal if it saves more than this.
const DOOR_COST: f32 = 150.0;
/// Climbing and dropping must save more than this over walking around.
const LEAP_COST: f32 = 50.0;
/// The highest ledge that hands can reach, and the longest a leap may take.
const LEAP_HEIGHT: f32 = 82.0;
const LEAP_TICKS: usize = 230;
/// Jump this far in front of a wall.
const LEAP_NEAR: f32 = 40.0;
/// Slightly wider than a person, so routes keep off corners.
const HULL: Hull = Hull {
    mins: vec3(-19.0, 0.0, -19.0),
    maxs: vec3(19.0, 72.0, 19.0),
};

/// A way through a pair of portals, in one direction.
#[derive(Clone, Debug)]
pub struct Door {
    /// Which pair, as in `Game::portals`.
    pub pair: usize,
    /// On the floor in front of the way in.
    pub front: Vec3,
    /// Into the wall.
    pub ahead: Vec3,
    entry: usize,
    exit: usize,
}

/// One point of a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub pos: Vec3,
    /// Behind the wall with a portal in it; the direction leads in.
    pub door: Option<Vec3>,
    /// Over a ledge: run straight at it, and jump where something is in the way.
    pub leap: bool,
}

pub struct Nav {
    pub nodes: Vec<Vec3>,
    links: Vec<Vec<(usize, f32)>>,
    /// Ways over ledges, in one direction each.
    leaps: Vec<Vec<(usize, f32)>>,
}

impl Nav {
    pub fn build(level: &Level) -> Self {
        let world = &level.world;
        let count = (level.half_size / SPACING) as i32;
        let mut nodes = Vec::new();
        let mut columns = std::collections::BTreeMap::<(i32, i32), Vec<usize>>::new();
        for ix in -count..=count {
            for iz in -count..=count {
                let column = columns.entry((ix, iz)).or_default();
                for floor in floors(world, ix as f32 * SPACING, iz as f32 * SPACING) {
                    column.push(nodes.len());
                    nodes.push(floor);
                }
            }
        }

        let mut links = vec![Vec::new(); nodes.len()];
        for (&(ix, iz), column) in &columns {
            for (dx, dz) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                let Some(neighbors) = columns.get(&(ix + dx, iz + dz)) else {
                    continue;
                };
                for &a in column {
                    for &b in neighbors {
                        let near = (nodes[a].y - nodes[b].y).abs() <= SPACING * 1.5;
                        if near && can_walk(world, nodes[a], nodes[b]) {
                            let length = nodes[a].distance(nodes[b]);
                            links[a].push((b, length));
                            links[b].push((a, length));
                        }
                    }
                }
            }
        }
        let mut nav = Self {
            nodes,
            links,
            leaps: Vec::new(),
        }
        .largest_connected_part();
        nav.find_leaps(world);
        nav
    }

    /// Drops places nobody can walk to, such as the tops of walls.
    fn largest_connected_part(self) -> Self {
        let mut group = vec![usize::MAX; self.nodes.len()];
        let mut sizes = Vec::new();
        for start in 0..self.nodes.len() {
            if group[start] != usize::MAX {
                continue;
            }
            let id = sizes.len();
            let mut size = 0;
            let mut open = vec![start];
            group[start] = id;
            while let Some(node) = open.pop() {
                size += 1;
                for &(next, _) in &self.links[node] {
                    if group[next] == usize::MAX {
                        group[next] = id;
                        open.push(next);
                    }
                }
            }
            sizes.push(size);
        }
        let Some(best) = (0..sizes.len()).max_by_key(|&i| sizes[i]) else {
            return self;
        };

        let mut new_index = vec![0; self.nodes.len()];
        let mut nodes = Vec::new();
        for (old, &node) in self.nodes.iter().enumerate() {
            if group[old] == best {
                new_index[old] = nodes.len();
                nodes.push(node);
            }
        }
        let mut links = Vec::with_capacity(nodes.len());
        for (old, from) in self.links.iter().enumerate() {
            if group[old] == best {
                links.push(
                    from.iter()
                        .map(|&(to, length)| (new_index[to], length))
                        .collect(),
                );
            }
        }
        Self {
            nodes,
            links,
            leaps: Vec::new(),
        }
    }

    /// Tries to climb or drop wherever walking straight on doesn't work, with
    /// the same movement everyone has, and keeps what saves a detour.
    fn find_leaps(&mut self, world: &World) {
        let cell = |pos: Vec3| {
            let grid = |v: f32| (v / SPACING).round() as i32;
            (grid(pos.x), grid(pos.z))
        };
        let mut columns = std::collections::BTreeMap::<(i32, i32), Vec<usize>>::new();
        for (node, pos) in self.nodes.iter().enumerate() {
            columns.entry(cell(*pos)).or_default().push(node);
        }
        let tuning = Tuning::default();
        let mut leaps = vec![Vec::new(); self.nodes.len()];
        for from in 0..self.nodes.len() {
            let start = self.nodes[from];
            let (x, z) = cell(start);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let mut next = self.links[from].iter();
                if next.any(|&(n, _)| cell(self.nodes[n]) == (x + dx, z + dz)) {
                    continue;
                }
                let dir = vec3(dx as f32, 0.0, dz as f32);
                let lands = |pos: Vec3| {
                    let near = columns.get(&cell(pos))?.iter().copied();
                    near.min_by(|&a, &b| {
                        let away = |n: usize| self.nodes[n].distance_squared(pos);
                        away(a).total_cmp(&away(b))
                    })
                    .filter(|&n| n != from && self.nodes[n].distance(pos) < 16.0)
                };
                let Some((to, ticks)) = leap(world, &tuning, start, dir, lands) else {
                    continue;
                };
                let cost = ticks as f32 * TICK * tuning.max_speed + LEAP_COST;
                if !self.is_nearer_than(from, to, cost) {
                    leaps[from].push((to, cost));
                }
            }
        }
        self.leaps = leaps;
    }

    /// Whether walking from one place to another is no further than `limit`.
    fn is_nearer_than(&self, from: usize, to: usize, limit: f32) -> bool {
        let mut far = std::collections::HashMap::from([(from, 0.0f32)]);
        let mut open = BinaryHeap::from([(Reverse(0u32), from)]);
        while let Some((_, node)) = open.pop() {
            if node == to {
                return true;
            }
            for &(next, length) in &self.links[node] {
                let new = far[&node] + length;
                if new <= limit && far.get(&next).is_none_or(|old| new < *old) {
                    far.insert(next, new);
                    open.push((Reverse((new * 8.0) as u32), next));
                }
            }
        }
        false
    }

    /// Every spot someone alone gets to from here, climbing included.
    pub fn reachable(&self, from: Vec3) -> Vec<Vec3> {
        let mut seen = vec![false; self.nodes.len()];
        let mut open = vec![self.nearest(from)];
        seen[open[0]] = true;
        while let Some(node) = open.pop() {
            for &(next, _) in self.links[node].iter().chain(&self.leaps[node]) {
                if !std::mem::replace(&mut seen[next], true) {
                    open.push(next);
                }
            }
        }
        let nodes = self.nodes.iter().zip(seen);
        nodes.filter_map(|(at, seen)| seen.then_some(*at)).collect()
    }

    /// How many ways over ledges there are.
    pub fn leaps(&self) -> impl Iterator<Item = (Vec3, Vec3)> {
        let from = self.leaps.iter().enumerate();
        from.flat_map(move |(a, to)| to.iter().map(move |&(b, _)| (self.nodes[a], self.nodes[b])))
    }

    pub fn nearest(&self, pos: Vec3) -> usize {
        // Being on the wrong floor is worse than being a little further away.
        let distance = |node: &Vec3| {
            let away = *node - pos;
            away.with_y(away.y * 4.0).length_squared()
        };
        (0..self.nodes.len())
            .min_by(|&a, &b| distance(&self.nodes[a]).total_cmp(&distance(&self.nodes[b])))
            .expect("level has walkable ground")
    }

    /// How far it is on foot to every spot, infinite where nobody gets.
    pub fn distances(&self, from: Vec3) -> Vec<f32> {
        let mut far = vec![f32::INFINITY; self.nodes.len()];
        let mut open = BinaryHeap::new();
        let start = self.nearest(from);
        far[start] = 0.0;
        open.push((Reverse(0u32), start));
        while let Some((Reverse(so_far), node)) = open.pop() {
            if so_far as f32 > far[node] * 8.0 + 1.0 {
                continue;
            }
            for &(next, length) in &self.links[node] {
                if far[node] + length < far[next] {
                    far[next] = far[node] + length;
                    open.push((Reverse((far[next] * 8.0) as u32), next));
                }
            }
        }
        far
    }

    /// The portals someone can walk into, in both directions.
    pub fn doors(&self, world: &World, portals: &[Pair]) -> Vec<Door> {
        let mut doors = Vec::new();
        for (pair, ends) in portals.iter().enumerate() {
            let [Some(a), Some(b)] = ends else { continue };
            for (entry, exit) in [(a, b), (b, a)] {
                doors.extend(self.door(world, pair, entry, exit));
            }
        }
        doors
    }

    fn door(&self, world: &World, pair: usize, entry: &Portal, exit: &Portal) -> Option<Door> {
        let floor = |portal: &Portal, deep: f32| {
            let from = portal.center + portal.normal * 40.0;
            let point = Hull {
                mins: Vec3::ZERO,
                maxs: Vec3::ZERO,
            };
            let down = world.trace(from, from - Vec3::Y * deep, point);
            let node = self.nearest(down.end);
            let near = self.nodes[node].distance(down.end) < 60.0;
            (down.hit() && near).then_some((down.end, node))
        };
        // The way in must be in a wall and no higher than a step.
        let (front, entry_node) = floor(entry, HALF_HEIGHT + STEP_UP - 2.0)?;
        let (_, exit_node) = floor(exit, 400.0)?;
        (entry.normal.y == 0.0).then_some(Door {
            pair,
            front,
            ahead: -entry.normal,
            entry: entry_node,
            exit: exit_node,
        })
    }

    /// Like `route`, but may lead through the given doors. With `via` it goes
    /// through that one in any case.
    pub fn route_through(
        &self,
        from: Vec3,
        to: Vec3,
        taste: u64,
        doors: &[&Door],
        via: Option<&Door>,
    ) -> Vec<Stop> {
        let walk = |a: usize, b: usize| self.search(a, b, taste, doors);
        let (start, goal) = (self.nearest(from), self.nearest(to));
        let Some(door) = via else {
            return walk(start, goal);
        };
        let mut route = self.search(start, door.entry, taste, &[]);
        if route.is_empty() {
            return walk(start, goal);
        }
        route.extend(door.stops());
        route.extend(walk(door.exit, goal));
        route
    }

    /// A route between two places. `taste` varies which of several similar
    /// routes is chosen, so bots don't all walk in a line.
    pub fn route(&self, from: Vec3, to: Vec3, taste: u64) -> Vec<Vec3> {
        let stops = self.search(self.nearest(from), self.nearest(to), taste, &[]);
        stops.into_iter().map(|stop| stop.pos).collect()
    }

    fn search(&self, start: usize, goal: usize, taste: u64, doors: &[&Door]) -> Vec<Stop> {
        // Which door led to a place, if any.
        let mut through: Vec<Option<&Door>> = vec![None; self.nodes.len()];
        let mut cost = vec![f32::INFINITY; self.nodes.len()];
        let mut came_from = vec![usize::MAX; self.nodes.len()];
        let mut leapt = vec![false; self.nodes.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0.0;
        open.push((Reverse(0u32), start));

        while let Some((_, node)) = open.pop() {
            if node == goal {
                break;
            }
            let ways = self.links[node]
                .iter()
                .map(|&(next, length)| (next, length, None, false));
            let leaps = self.leaps[node].iter();
            let leaps = leaps.map(|&(next, length)| (next, length, None, true));
            let shortcuts = doors.iter().filter(|door| door.entry == node);
            let shortcuts = shortcuts.map(|door| (door.exit, DOOR_COST, Some(*door), false));
            for (next, length, door, leap) in ways.chain(leaps).chain(shortcuts) {
                // The same dislike for a whole patch of ground, not per node.
                let at = self.nodes[next];
                let patch = ((at.x / 256.0).floor() as i64 as u64) << 32
                    ^ ((at.z / 256.0).floor() as i64 as u64 & 0xFFFF_FFFF);
                let dislike = 1.0 + crate::random::pair(patch ^ taste)[0] * 0.8;
                let new_cost = cost[node] + length * dislike;
                if new_cost < cost[next] {
                    cost[next] = new_cost;
                    came_from[next] = node;
                    through[next] = door;
                    leapt[next] = leap;
                    // Through a portal, the goal can be closer than it looks.
                    let left = at.distance(self.nodes[goal]);
                    let guess = new_cost + if doors.is_empty() { left } else { 0.0 };
                    open.push((Reverse((guess * 8.0) as u32), next));
                }
            }
        }

        if start != goal && came_from[goal] == usize::MAX {
            return Vec::new();
        }
        let stop = |node: usize| Stop {
            pos: self.nodes[node],
            door: None,
            leap: node != start && leapt[node],
        };
        let mut route = vec![stop(goal)];
        let mut node = goal;
        while node != start {
            if let Some(door) = through[node] {
                route.extend(door.stops().into_iter().rev());
            }
            node = came_from[node];
            route.push(stop(node));
        }
        route.reverse();
        route
    }
}

impl Door {
    /// Up to the wall, then into it.
    fn stops(&self) -> [Stop; 2] {
        let stop = |pos, door| Stop {
            pos,
            door,
            leap: false,
        };
        [
            stop(self.front, None),
            stop(self.front + self.ahead * 90.0, Some(self.ahead)),
        ]
    }
}

/// How to get over a ledge while running at it: whether to jump now.
pub fn should_jump(world: &World, body: &State, dir: Vec3) -> bool {
    let from = body.pos + Vec3::Y * STEP_UP;
    let hull = body.hull();
    let hull = Hull {
        maxs: hull.maxs - Vec3::Y * STEP_UP,
        ..hull
    };
    body.on_ground && world.trace(from, from + dir * LEAP_NEAR, hull).hit()
}

/// Runs straight ahead, over whatever can be climbed, until `lands` knows the
/// place. Returns that and how many ticks it took.
fn leap(
    world: &World,
    tuning: &Tuning,
    start: Vec3,
    dir: Vec3,
    lands: impl Fn(Vec3) -> Option<usize>,
) -> Option<(usize, usize)> {
    // Most walls are simply too high, which is quicker to find out this way.
    let above = start + Vec3::Y * LEAP_HEIGHT;
    if world.trace(above, above + dir * SPACING, HULL).hit() {
        return None;
    }
    let mut body = State::at(start + Vec3::Y * 0.05);
    let mut left_ground = false;
    for ticks in 0..LEAP_TICKS {
        let jump = should_jump(world, &body, dir);
        let input = movement::Input {
            forward: 1.0,
            yaw: (-dir.x).atan2(-dir.z),
            jump_pressed: jump,
            jump_held: true,
            ..Default::default()
        };
        body = movement::step(world, tuning, &body, &input, TICK);
        left_ground |= !body.on_ground;
        if left_ground
            && body.on_ground
            && let Some(node) = lands(body.pos)
        {
            return Some((node, ticks));
        }
        // Bumped into something that can't be climbed.
        let far = (body.pos - start).dot(dir);
        if ticks > 90 && far < 24.0 {
            return None;
        }
    }
    None
}

/// Every height at a spot where a person could stand, from the top down.
fn floors(world: &World, x: f32, z: f32) -> Vec<Vec3> {
    let mut found = Vec::new();
    let mut y = 600.0;
    let bottom = world.bottom();
    while y > bottom {
        let start = vec3(x, y, z);
        let down = world.trace(start, vec3(x, bottom - 32.0, z), HULL);
        if down.start_solid {
            y -= 16.0;
            continue;
        }
        if !down.hit() {
            break;
        }
        if down.normal.y >= WALKABLE_Y {
            found.push(down.end);
        }
        y = down.end.y - 16.0;
    }
    found
}

/// Whether walking straight from `a` ends up at `b`, stairs and ramps
/// included, and without dropping off anything.
pub fn can_walk(world: &World, a: Vec3, b: Vec3) -> bool {
    let flat: Vec2 = vec2(b.x - a.x, b.z - a.z);
    let steps = (flat.length() / 12.0).ceil().max(1.0);
    let stride = vec3(flat.x, 0.0, flat.y) / steps;
    let rise = Vec3::Y * STEP_UP;
    let mut pos = a;
    for _ in 0..steps as usize {
        let up = world.trace(pos, pos + rise, HULL).end;
        let across = world.trace(up, up + stride, HULL);
        if across.hit() || across.start_solid {
            return false;
        }
        let down = world.trace(across.end, across.end - rise * 2.0, HULL);
        if !down.hit() || down.start_solid || down.normal.y < WALKABLE_Y {
            return false;
        }
        pos = down.end;
    }
    (pos.y - b.y).abs() < 6.0
}
