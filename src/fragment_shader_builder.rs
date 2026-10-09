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

    fn debug_print(&self) -> () {
        let result = self.export();
        // not going to run this on a 16 bit machine because it probably does not have OpenGL support
        let width: usize = result.lines().count().to_string().len();
        let _ = result
            .lines()
            .enumerate()
            .map(|(number, line)| {
                let n = number + 1;
                println!("{n:0width$} |{line}")
            })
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

    fn scene_objects_function_def(&self) -> String {
        self.scene
            .all_object()
            .iter()
            .map(|so| so.get_sdf_function())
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
                    lights_definition = self.scene.lights_definition()
                ),
            ),
            ("path_tracing", fill!(self, "../shaders/path_tracing.glsl")),
        ]
    }
}
