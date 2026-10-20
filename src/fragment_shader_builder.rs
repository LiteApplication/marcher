use std::{fs, io::Write, path};

use crate::fragment_shader_builder::{materials::MaterialList, scene::Scene};

pub mod materials;
pub mod object;
pub mod scene;

/// This is the trait that will build the vertex shader, which when executed will do all the rendering of the scene
pub trait FragmentBuilder {
    fn export(&self) -> String;

    /// Every selectable fragment shader, as (name, source)
    fn export_all(&self) -> Vec<(&'static str, String)> {
        vec![("default", self.export())]
    }

    /// Output the fragment shader to a file
    fn debug_print(&self, destination: path::PathBuf) -> () {
        let result = self.export();
        let destination =
            fs::File::create(destination).expect("Could not open the file for debug ouput");
        let _ = result
            .lines()
            .map(|line| writeln!(&destination, "{line}"))
            .collect::<Vec<_>>();
    }
}

pub struct TestFragmentBuilder {
    materials: MaterialList,
    scene: Scene,
}

impl TestFragmentBuilder {
    pub fn new(materials: MaterialList, scene: Scene) -> Self {
        Self { materials, scene }
    }

    /// Build the GLSL function sections with:
    /// - All the objects types from [Scene::all_object]s
    /// - All the objects
    /// - All the grouped objects
    fn scene_objects_function_def(&self) -> String {
        let objects = self.scene.all_object();
        let mut helpers: Vec<(String, String)> = Vec::new();
        for (name, code) in objects
            .iter()
            .flat_map(|object| object.get_helper_functions())
        {
            if !helpers.iter().any(|(n, _)| *n == name) {
                helpers.push((name, code));
            }
        }
        helpers
            .into_iter()
            .map(|(_, code)| code)
            .chain(objects.iter().map(|so| so.get_sdf_function()))
            .chain([self.scene.group_functions()])
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn material_list_def(&self) -> String {
        format!(
            "const Material MATERIAL_LIST[{len}] = Material[{len}]({content})",
            len = self.materials.size(),
            content = self
                .materials
                .all_materials()
                .iter()
                .map(|mat| mat.get_struct())
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}

macro_rules! fill {
    ($self:ident, $path:literal $(, $name:ident = $value:expr)*) => {
        format!(
            include_str!($path),
            material_list_definition = $self.material_list_def(),
            scene_objects_function_definition = $self.scene_objects_function_def(),
            scene_unified_sdf = $self.scene.get_global_sdf(),
            collision_checks = $self.scene.collision_checks(),
            object_collision_id_definition = $self.scene.define_collision_ids(&$self.materials)
            $(, $name = $value)*
        )
    };
}

impl FragmentBuilder for TestFragmentBuilder {
    fn export(&self) -> String {
        fill!(self, "../shaders/depth.glsl")
    }

    fn export_all(&self) -> Vec<(&'static str, String)> {
        vec![
            ("depth", fill!(self, "../shaders/depth.glsl")),
            ("normal", fill!(self, "../shaders/normal.glsl")),
            ("pbr", fill!(self, "../shaders/pbr.glsl")),
            (
                "pbr_lights",
                fill!(
                    self,
                    "../shaders/pbr_lights.glsl",
                    lights_definition = self.scene.lights_definition(),
                    scene_bounds_definition = self.scene.scene_bounds_definition()
                ),
            ),
            ("path_tracing", fill!(self, "../shaders/path_tracing.glsl")),
        ]
    }
}
