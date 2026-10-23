use std::{fs, io::Write, path};

use anyhow::Context;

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

    /// Output the fragment shader called `shader` (see [`export_all`](Self::export_all)) to a file
    fn debug_print(&self, destination: path::PathBuf, shader: &str) -> anyhow::Result<()> {
        let shaders = self.export_all();
        let Some((_, source)) = shaders.iter().find(|(name, _)| *name == shader) else {
            let names: Vec<_> = shaders.iter().map(|(name, _)| *name).collect();
            anyhow::bail!("unknown shader {shader:?}, available: {names:?}");
        };
        let mut file = fs::File::create(&destination).with_context(|| {
            format!("Could not open {} for debug output", destination.display())
        })?;
        for line in source.lines() {
            writeln!(file, "{line}")?;
        }
        Ok(())
    }
}

/// A fragment shader that was generated before (see `--fragment-shader-output`), used as it is:
/// nothing is generated, so no scene is needed.
pub struct PregeneratedFragmentBuilder {
    name: &'static str,
    source: String,
}

impl PregeneratedFragmentBuilder {
    /// Reads the shader in `file`. `name` is the shader whose settings (`max_steps`...) it uses, see `settings_for`.
    pub fn from_file(file: &path::Path, name: &str) -> std::io::Result<Self> {
        Ok(Self {
            // leaked once, the name has to live as long as the program
            name: Box::leak(name.to_string().into_boxed_str()),
            source: fs::read_to_string(file)?,
        })
    }
}

impl FragmentBuilder for PregeneratedFragmentBuilder {
    fn export(&self) -> String {
        self.source.clone()
    }

    fn export_all(&self) -> Vec<(&'static str, String)> {
        vec![(self.name, self.source.clone())]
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
            (
                "normal",
                fill!(
                    self,
                    "../shaders/normal.glsl",
                    collision_checks = self.scene.collision_checks(),
                    normal_functions = self.scene.normal_functions()
                ),
            ),
            (
                "pbr",
                fill!(
                    self,
                    "../shaders/pbr.glsl",
                    collision_checks = self.scene.collision_checks(),
                    normal_functions = self.scene.normal_functions()
                ),
            ),
            (
                "pbr_lights",
                fill!(
                    self,
                    "../shaders/pbr_lights.glsl",
                    collision_checks = self.scene.collision_checks(),
                    normal_functions = self.scene.normal_functions(),
                    lights_definition = self.scene.lights_definition(),
                    scene_bounds_definition = self.scene.scene_bounds_definition()
                ),
            ),
            (
                "path_tracing",
                fill!(
                    self,
                    "../shaders/path_tracing.glsl",
                    collision_checks = self.scene.collision_checks(),
                    normal_functions = self.scene.normal_functions(),
                    lights_definition = self.scene.lights_definition()
                ),
            ),
        ]
    }
}
