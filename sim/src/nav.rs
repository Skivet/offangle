//! Finds walking routes. The map of walkable spots is built from the level's
//! collision, so new levels need no extra work.

use crate::arena::Level;
use crate::{Hull, World};
use glam::{Vec2, Vec3, vec2, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const SPACING: f32 = 48.0;
const STEP_UP: f32 = 18.0;
const WALKABLE_Y: f32 = 0.7;
/// Slightly wider than a person, so routes keep off corners.
const HULL: Hull = Hull {
    mins: vec3(-19.0, 0.0, -19.0),
    maxs: vec3(19.0, 72.0, 19.0),
};

pub struct Nav {
    pub nodes: Vec<Vec3>,
    links: Vec<Vec<(usize, f32)>>,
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
        Self { nodes, links }.largest_connected_part()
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
        Self { nodes, links }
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

    /// A route between two places. `taste` varies which of several similar
    /// routes is chosen, so bots don't all walk in a line.
    pub fn route(&self, from: Vec3, to: Vec3, taste: u64) -> Vec<Vec3> {
        let (start, goal) = (self.nearest(from), self.nearest(to));
        let mut cost = vec![f32::INFINITY; self.nodes.len()];
        let mut came_from = vec![usize::MAX; self.nodes.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0.0;
        open.push((Reverse(0u32), start));

        while let Some((_, node)) = open.pop() {
            if node == goal {
                break;
            }
            for &(next, length) in &self.links[node] {
                // The same dislike for a whole patch of ground, not per node.
                let at = self.nodes[next];
                let patch = ((at.x / 256.0).floor() as i64 as u64) << 32
                    ^ ((at.z / 256.0).floor() as i64 as u64 & 0xFFFF_FFFF);
                let dislike = 1.0 + crate::random::pair(patch ^ taste)[0] * 0.8;
                let new_cost = cost[node] + length * dislike;
                if new_cost < cost[next] {
                    cost[next] = new_cost;
                    came_from[next] = node;
                    let guess = new_cost + at.distance(self.nodes[goal]);
                    open.push((Reverse((guess * 8.0) as u32), next));
                }
            }
        }

        if start != goal && came_from[goal] == usize::MAX {
            return Vec::new();
        }
        let mut route = vec![self.nodes[goal]];
        let mut node = goal;
        while node != start {
            node = came_from[node];
            route.push(self.nodes[node]);
        }
        route.reverse();
        route
    }
}

/// Every height at a spot where a person could stand, from the top down.
fn floors(world: &World, x: f32, z: f32) -> Vec<Vec3> {
    let mut found = Vec::new();
    let mut y = 600.0;
    while y > 0.0 {
        let start = vec3(x, y, z);
        let down = world.trace(start, vec3(x, -32.0, z), HULL);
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
