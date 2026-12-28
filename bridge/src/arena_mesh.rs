use crate::{METERS_PER_UNIT, to_meters};
use godot::classes::mesh::PrimitiveType;
use godot::classes::{Material, MeshInstance3D, SurfaceTool};
use godot::prelude::*;
use sim::{Brush, World};

/// Draws a level from the same brushes that everyone collides with.
#[derive(GodotClass)]
#[class(init, base = MeshInstance3D)]
pub struct ArenaMesh {
    #[export]
    surface: Option<Gd<Material>>,
    base: Base<MeshInstance3D>,
}

impl ArenaMesh {
    pub fn show_world(&mut self, world: &World) {
        let mut tool = SurfaceTool::new_gd();
        tool.begin(PrimitiveType::TRIANGLES);
        for (index, face) in world
            .brushes
            .iter()
            .enumerate()
            .flat_map(|(i, b)| b.faces.iter().map(move |face| (i, face)))
        {
            let color = look(index, &world.brushes[index]);
            let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            // Where a point lies on the face, from its lower left corner.
            let right = if normal.y.abs() > 0.9 {
                sim::Vec3::X
            } else {
                sim::Vec3::Y.cross(normal).normalize()
            };
            let up = if normal.y.abs() > 0.9 {
                sim::Vec3::NEG_Z
            } else {
                normal.cross(right)
            };
            let on_face = |p: sim::Vec3| Vector2::new(p.dot(right), p.dot(up)) * METERS_PER_UNIT;
            let points = || face.iter().map(|p| on_face(*p));
            let low = points().fold(Vector2::INF, |a, b| a.coord_min(b));
            let high = points().fold(-Vector2::INF, |a, b| a.coord_max(b));
            for i in 1..face.len() - 1 {
                // Godot treats clockwise triangles as front-facing.
                for vertex in [face[0], face[i + 1], face[i]] {
                    tool.set_color(color);
                    tool.set_uv(on_face(vertex) - low);
                    tool.set_uv2(high - low);
                    tool.set_normal(Vector3::new(normal.x, normal.y, normal.z));
                    tool.add_vertex(to_meters(vertex));
                }
            }
        }
        let mesh = tool.commit();
        let surface = self.surface.clone();
        self.base_mut().set_mesh(mesh.as_ref());
        self.base_mut().set_material_override(surface.as_ref());
    }
}

/// What a brush is made of, for the shader: red is the floor (0), a wall or
/// platform (0.25 or 0.5) or a trunk (0.75), green tells brushes apart.
fn look(index: usize, brush: &Brush) -> Color {
    let points = || brush.faces.iter().flatten().copied();
    let mins = points().fold(sim::Vec3::INFINITY, sim::Vec3::min);
    let maxs = points().fold(sim::Vec3::NEG_INFINITY, sim::Vec3::max);
    let size = maxs - mins;
    let kind = if maxs.y <= 0.0 {
        0.0
    } else if size.y >= 200.0 {
        0.25
    } else if size.x.max(size.z) <= 145.0 && size.y >= 60.0 {
        0.75
    } else {
        0.5
    };
    Color::from_rgb(kind, (index as f32 * 0.618_034).fract(), 0.0)
}
