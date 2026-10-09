pub use super::object::*;

use crate::fragment_shader_builder::materials::MaterialList;

pub struct Scene {
    scene_objects: Vec<Box<dyn SceneObject>>,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            scene_objects: Vec::new(),
        }
    }

    pub fn add_object(&mut self, object: impl SceneObject + 'static) {
        self.scene_objects.push(Box::new(object));
    }

    pub fn get_global_sdf(&self) -> String {
        self.scene_objects
            .iter()
            .map(|obj| obj.get_sdf())
            .reduce(|e1, e2| format!("min({},{})", e1, e2))
            .unwrap_or("1".to_string())
    }

    pub fn all_object(&self) -> Vec<&dyn SceneObject> {
        self.scene_objects.iter().map(|obj| &**obj).collect()
    }

    pub fn define_collision_ids(&self, material_list: &MaterialList) -> String {
        self.scene_objects
            .iter()
            .map(|obj| {
                format!(
                    "#define COLLISION_{} {}",
                    obj.get_function_name(),
                    &material_list
                        .get_material_index(obj.get_material())
                        .expect("material was not found in the material list")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Defines NUM_LIGHTS and the LIGHT_* arrays used by the shaders that support lights.
    /// Every spherical object with an emissive material is a light.
    pub fn lights_definition(&self) -> String {
        // (center, radius, emission)
        let lights: Vec<_> = self
            .scene_objects
            .iter()
            .filter_map(|obj| {
                let (center, radius) = obj.get_sphere()?;
                let (r, g, b) = obj.get_material().get_emission();
                (r > 0.0 || g > 0.0 || b > 0.0).then_some((center, radius, [r, g, b]))
            })
            .collect();
        let vec3 = |v: [f32; 3]| format!("vec3({:?},{:?},{:?})", v[0], v[1], v[2]);
        // GLSL does not allow empty arrays
        let list = |f: &dyn Fn(&([f32; 3], f32, [f32; 3])) -> String| {
            if lights.is_empty() {
                return f(&([0.0; 3], 0.0, [0.0; 3]));
            }
            lights.iter().map(f).collect::<Vec<_>>().join(",")
        };
        let size = lights.len().max(1);
        format!(
            "#define NUM_LIGHTS {num}
const vec3 LIGHT_POSITIONS[{size}] = vec3[{size}]({positions});
const vec3 LIGHT_EMISSIONS[{size}] = vec3[{size}]({emissions});
const float LIGHT_RADII[{size}] = float[{size}]({radii});",
            num = lights.len(),
            positions = list(&|l| vec3(l.0)),
            emissions = list(&|l| vec3(l.2)),
            radii = list(&|l| format!("{:?}", l.1)),
        )
    }

    pub fn collision_checks(&self) -> String {
        self.scene_objects
            .iter()
            .map(|obj| {
                format!(
                    "if ({sdf_function_name}(ray) <= SURF_DIST * SURF_DIST_TOLERENCE) {{
        collisionInfo.hit = true;
        collisionInfo.materialId = {collision_id};
        collisionInfo.surfaceNormal = {surface_normals};
    }}",
                    sdf_function_name = obj.get_function_name(),
                    collision_id = "COLLISION_".to_string() + &obj.get_function_name(),
                    surface_normals = obj.get_normal()
                )
            })
            .collect::<Vec<_>>()
            .join("\n    else ") // Stop at the first light hit
    }
}
