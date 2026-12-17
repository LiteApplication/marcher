pub use super::object::*;

use std::collections::HashMap;

use crate::{
    fragment_shader_builder::materials::MaterialList,
    language::values::{Evaluable, Vec3},
    precompute::{bounds::Aabb, cost, sdf_grid::GridInfo},
};

#[derive(Debug)]
pub struct Scene {
    scene_objects: Vec<Box<dyn SceneObject>>,
    lights: Vec<Light>,
    /// The bounding box of the objects that have one, by function name, see [`set_object_bounds`](Self::set_object_bounds)
    object_bounds: HashMap<String, Aabb>,
    /// The box of every object (in the order of the scene) as found by the compute shader, for the SDF grid
    all_bounds: Vec<Option<Aabb>>,
    /// Where the precomputed SDF grid is, when there is one, see [`set_sdf_grid`](Self::set_sdf_grid)
    sdf_grid: Option<GridInfo>,
}

impl Scene {
    /// An empty scene, with no objects and no lights.
    pub fn new() -> Self {
        Self {
            scene_objects: Vec::new(),
            lights: Vec::new(),
            object_bounds: HashMap::new(),
            all_bounds: Vec::new(),
            sdf_grid: None,
        }
    }

    /// Gives the bounding box of every object, in the order of [`all_object`](Self::all_object) (`None` when
    /// it is not known), as found by the compute shader. The objects that have one, and a distance that is
    /// expensive enough to be worth it (see [`cost::bounding_box_pays_off`]), are skipped by the
    /// SDF when the ray is far from their box, see [`bounded_functions`](Self::bounded_functions).
    pub fn set_object_bounds(&mut self, bounds: Vec<Option<Aabb>>) {
        self.all_bounds = bounds.clone();
        self.object_bounds = self
            .scene_objects
            .iter()
            .zip(bounds)
            .filter(|(object, _)| !object.is_simple() && cost::bounding_box_pays_off(object.get_cost()))
            .filter_map(|(object, bound)| Some((object.get_function_name(), bound?)))
            .collect();
    }

    /// Where the SDF grid of [`sdf_grid_shader`](super::TestFragmentBuilder) should be: around the objects whose
    /// bounding box is known (see [`set_object_bounds`](Self::set_object_bounds))
    pub fn sdf_grid_domain(&self) -> Option<GridInfo> {
        GridInfo::around(&self.all_bounds)
    }

    /// Tells where the computed SDF grid is (`None` to not use one), for [`get_global_sdf`](Self::get_global_sdf)'s
    /// `bounded` variant to read it
    pub fn set_sdf_grid(&mut self, grid: Option<GridInfo>) {
        self.sdf_grid = grid;
    }

    /// The glsl that reads the SDF grid, see [`GridInfo::glsl`]
    pub fn sdf_grid_definition(&self) -> String {
        GridInfo::glsl(self.sdf_grid.as_ref())
    }

    /// The glsl expression of the exact distance to the closest object, with no shortcut: the grid has to be
    /// continuous (a lower bound that jumps to the real distance when close would not interpolate well).
    pub fn exact_sdf(&self) -> String {
        self.scene_objects
            .iter()
            .map(|o| o.get_sdf())
            .reduce(|a, b| format!("min({a},{b})"))
            .unwrap_or("1.0e30".to_string())
    }

    /// The glsl expression of the distance to an object for the SDF of the scene: through its bounding
    /// box when it has one
    fn sdf_call(&self, object: &dyn SceneObject, bounded: bool) -> String {
        let name = object.get_function_name();
        if bounded && self.object_bounds.contains_key(&name) {
            format!("bounded_{name}(ray)")
        } else {
            object.get_sdf()
        }
    }

    /// A function `bounded_*` per object that has a bounding box: when the ray is far from the box, the
    /// distance to the box is returned instead of the one of the object (it is never bigger).
    pub fn bounded_functions(&self) -> String {
        self.scene_objects
            .iter()
            .filter_map(|object| {
                let name = object.get_function_name();
                let aabb = self.object_bounds.get(&name)?;
                let (lo, hi) = aabb.glsl_corners();
                // Within this distance of the box the exact distance is computed, so the objects that the ray is
                // about to hit are not approximated
                let margin = 0.05;
                Some(format!(
                    "float bounded_{name}(vec3 ray) {{
    float bound = boxDistance(ray, {lo}, {hi});
    if (bound > {margin:?}) {{
        return bound;
    }}
    return {sdf};
}}",
                    sdf = object.get_sdf()
                ))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The `case` lines of the glsl `switch` of the bounds compute shader that give the distance to
    /// the object with that index, one per object.
    pub fn object_distance_cases(&self) -> String {
        self.scene_objects
            .iter()
            .enumerate()
            .map(|(i, object)| format!("        case {i}: return {}(ray);", object.get_function_name()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Adds what an `object` of the language gave: objects go to the SDF like [`add_object`](Self::add_object),
    /// lights are only kept for [`lights_definition`](Self::lights_definition) and cannot be hit by a ray.
    pub fn add_item(&mut self, item: SceneItem) {
        match item {
            SceneItem::Object(object) => self.add_object(object),
            SceneItem::Light(light) => self.lights.push(light),
        }
    }

    /// The lights added with [`add_item`](Self::add_item), only needed by the tests.
    /// It does not include the emissive objects, which are found in `lights_definition`.
    #[cfg(test)]
    pub fn lights(&self) -> &[Light] {
        &self.lights
    }

    /// Adds an object to the scene. It is boxed, so any [`SceneObject`] can be added.
    pub fn add_object(&mut self, object: impl SceneObject + 'static) {
        self.scene_objects.push(Box::new(object));
    }

    /// The materials used by the objects, each one once. They are named after the way the objects
    /// reference them in the language (`mat::Gold`)
    pub fn material_list(&self) -> MaterialList {
        let mut list = MaterialList::new();
        for (i, object) in self.scene_objects.iter().enumerate() {
            let material = object.get_material();
            if list.get_material_index(material).is_none() {
                let name = object
                    .get_material_name()
                    .unwrap_or_else(|| format!("material_{i}"));
                list.add_shared_material(name, material.clone());
            }
        }
        list
    }

    /// The objects of the scene, grouped: the objects that come from the same `object` of the language
    /// and have a known bound go together, the others are alone. Keeps the order of the scene.
    fn groups(&self) -> Vec<(Option<u32>, Vec<&dyn SceneObject>)> {
        let mut groups: Vec<(Option<u32>, Vec<&dyn SceneObject>)> = Vec::new();
        for obj in self.scene_objects.iter().map(|o| &**o) {
            let grouped = obj
                .get_group()
                .filter(|_| matches!(obj.get_bound(), Bound::Sphere { .. }));
            match grouped.and_then(|g| groups.iter_mut().find(|(id, _)| *id == Some(g))) {
                Some((_, members)) => members.push(obj),
                None => groups.push((grouped, vec![obj])),
            }
        }
        groups
    }

    /// A function per group of several objects, that doesn't look at the objects when the ray is far
    /// from the sphere that contains all of them
    pub fn group_functions(&self) -> String {
        self.groups()
            .into_iter()
            .filter_map(|(id, members)| {
                let id = id.filter(|_| members.len() > 1)?;
                let Bound::Sphere { center, radius } =
                    members.iter().map(|m| m.get_bound()).reduce(Bound::merge)?
                else {
                    return None;
                };
                let distances = members
                    .iter()
                    .map(|m| m.get_sdf())
                    .reduce(|a, b| format!("min({a}, {b})"))?;
                // Past this distance from the sphere the real distance is not needed, the one of the
                // sphere is never bigger than it
                let margin = 0.5 + 0.25 * radius;
                Some(format!(
                    "float sdf_group_{id}(vec3 ray) {{
    float bound = length(ray - vec3({:?}, {:?}, {:?})) - {radius:?};
    if (bound > {margin:?}) {{
        return bound;
    }}
    return {distances};
}}",
                    center[0], center[1], center[2]
                ))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The glsl expression of the distance to the closest thing in the scene: the `min` of every
    /// object, where a group of several objects is replaced by a call to its `sdf_group_*` function.
    /// It is `1` when the scene is empty.
    ///
    /// With `bounded`, the objects that have a bounding box are skipped when the ray is far from it, which
    /// makes the result a lower bound of the distance: fine to march with, but not to measure how close a ray
    /// passes to an object (soft shadows).
    pub fn get_global_sdf(&self, bounded: bool) -> String {
        self.groups()
            .into_iter()
            .flat_map(|(id, members)| match id.filter(|_| members.len() > 1) {
                Some(id) => vec![format!("sdf_group_{id}(ray)")],
                None => members.iter().map(|m| self.sdf_call(*m, bounded)).collect(),
            })
            .reduce(|e1, e2| format!("min({},{})", e1, e2))
            .unwrap_or("1".to_string())
    }

    /// Defines SCENE_BOUNDED, and SCENE_CENTER and SCENE_RADIUS (a sphere that contains every object
    /// that can throw a shadow) when it is known. Floors are not counted: nothing is under them.
    pub fn scene_bounds_definition(&self) -> String {
        let bound = self
            .scene_objects
            .iter()
            .map(|o| o.get_bound())
            .filter(|b| *b != Bound::Floor)
            .reduce(Bound::merge);
        match bound {
            Some(Bound::Sphere { center, radius }) => format!(
                "#define SCENE_BOUNDED 1\nconst vec3 SCENE_CENTER = vec3({:?}, {:?}, {:?});\nconst float SCENE_RADIUS = {radius:?};",
                center[0], center[1], center[2]
            ),
            _ => "#define SCENE_BOUNDED 0\nconst vec3 SCENE_CENTER = vec3(0.0);\nconst float SCENE_RADIUS = 0.0;".to_string(),
        }
    }

    /// Every object of the scene, in the order they were added. Lights are not included.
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
    /// Every spherical object with an emissive material is a light, and so is every
    /// `PointLight` and `SphereLight` (whose emission is the color of their material).
    pub fn lights_definition(&self) -> String {
        // (center, radius, emission)
        let lights: Vec<_> = self
            .scene_objects
            .iter()
            .filter_map(|obj| {
                let (center, radius) = obj.get_sphere()?;
                match obj.get_material().get_emission() {
                    Evaluable::Literal(Vec3(r, g, b)) => {
                        (r > 0.0 || g > 0.0 || b > 0.0).then_some((center, radius, [r, g, b]))
                    }
                    _ => None,
                }
            })
            .chain(self.lights.iter().filter_map(|light| {
                let (center, radius) = light.placed();
                match light.get_material()?.get_emission() {
                    Evaluable::Literal(Vec3(r, g, b)) => Some((center, radius, [r, g, b])),
                    _ => None,
                }
            }))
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

    /// The glsl that the shaders need to compute normals: the step of the finite differences, and one
    /// function per object (see [`SceneObject::get_normal_function`]). Has to come after the SDF functions.
    pub fn normal_functions(&self) -> String {
        let mut code = String::from("#define NORMAL_CALCULATION_VECTOR vec2(0.001, 0.0)");
        for object in &self.scene_objects {
            code += "\n";
            code += &object.get_normal_function();
        }
        code
    }

    /// Finds the object that is the closest to `ray`, so that overlapping objects don't depend on
    /// their order, and gives the material and the normal of that object if it is close enough.
    pub fn collision_checks(&self) -> String {
        let mut objects = self.scene_objects.iter();
        let Some(first) = objects.next() else {
            return String::new();
        };
        let mut code = format!(
            "float bestDist = {}(ray);\n    int bestIndex = 0;",
            first.get_function_name()
        );
        for (i, obj) in objects.enumerate() {
            code += &format!(
                "\n    {{ float d = {}(ray); if (d < bestDist) {{ bestDist = d; bestIndex = {}; }} }}",
                obj.get_function_name(),
                i + 1
            );
        }
        code += "\n    if (bestDist <= SURF_DIST * SURF_DIST_TOLERENCE) {\n        collisionInfo.hit = true;\n        switch (bestIndex) {";
        for (i, obj) in self.scene_objects.iter().enumerate() {
            code += &format!(
                "\n        case {i}: collisionInfo.materialId = COLLISION_{name}; collisionInfo.surfaceNormal = {normal}; break;",
                name = obj.get_function_name(),
                normal = obj.get_normal()
            );
        }
        code += "\n        }\n    }";
        code
    }
}
