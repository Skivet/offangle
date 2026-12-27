use crate::to_meters;
use godot::classes::mesh::PrimitiveType;
use godot::classes::{IMeshInstance3D, Material, MeshInstance3D, SurfaceTool};
use godot::prelude::*;

/// Draws the arena from the same brushes the player collides with.
#[derive(GodotClass)]
#[class(init, base = MeshInstance3D)]
struct ArenaMesh {
    #[export]
    surface: Option<Gd<Material>>,
    base: Base<MeshInstance3D>,
}

#[godot_api]
impl IMeshInstance3D for ArenaMesh {
    fn ready(&mut self) {
        let mut tool = SurfaceTool::new_gd();
        tool.begin(PrimitiveType::TRIANGLES);
        for face in sim::arena::gray_room()
            .brushes
            .iter()
            .flat_map(|b| &b.faces)
        {
            let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            for i in 1..face.len() - 1 {
                // Godot treats clockwise triangles as front-facing.
                for vertex in [face[0], face[i + 1], face[i]] {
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
