use std::{fs, io::Write, path};

use anyhow::Context;

use crate::{
    fragment_shader_builder::{materials::MaterialList, scene::Scene},
    precompute::{
        bounds::{Aabb, CELLS},
        sdf_grid::GridInfo,
    },
};

pub mod materials;
pub mod object;
pub mod scene;

/// This is the trait that will build the vertex shader, which when executed will do all the rendering of the scene
pub trait FragmentBuilder {
    fn export(&self) -> String;

    /// The compute shader that finds the bounding box of the objects (see `precompute::bounds`), if there
    /// is something to find. Its result goes to [`set_object_bounds`](Self::set_object_bounds).
    fn bounds_shader(&self) -> Option<BoundsShader> {
        None
    }

    /// Gives the bounding box of each object found by the [`bounds_shader`](Self::bounds_shader), which
    /// the next [`export_all`](Self::export_all) uses to skip objects that are far from the ray.
    fn set_object_bounds(&mut self, _bounds: Vec<Option<Aabb>>) {}

    /// The compute shader that samples the distance of the whole scene on a grid (see `precompute::sdf_grid`),
    /// once the bounding boxes are known. Its result goes to [`set_sdf_grid`](Self::set_sdf_grid).
    fn sdf_grid_shader(&self) -> Option<SdfGridShader> {
        None
    }

    /// Tells where the grid made by the [`sdf_grid_shader`](Self::sdf_grid_shader) is (`None` when there is none),
    /// so that the next [`export_all`](Self::export_all) reads it. The shaders then need it as the `sdf_grid` uniform.
    fn set_sdf_grid(&mut self, _grid: Option<GridInfo>) {}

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

/// The compute shader that finds the bounding boxes, see [`FragmentBuilder::bounds_shader`]
pub struct BoundsShader {
    pub source: String,
    /// The number of objects it looks for, which is the number of boxes it gives
    pub object_count: usize,
}

/// The compute shader that samples the scene, see [`FragmentBuilder::sdf_grid_shader`]
pub struct SdfGridShader {
    pub source: String,
    pub info: GridInfo,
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

    /// The GLSL functions of the objects from [Scene::all_object]: the helpers they rely on, then
    /// one SDF per object
    fn object_functions_def(&self) -> String {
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
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Build the GLSL function sections with:
    /// - All the objects types from [Scene::all_object]s
    /// - All the objects
    /// - The ones that skip an object far from its bounding box, and all the grouped objects
    ///
    /// Everything the SDF of the scene needs: the functions of the objects, then the ones that skip them
    /// when they are far (which need the first ones, and are used by the groups)
    fn scene_objects_function_def(&self) -> String {
        [
            self.object_functions_def(),
            self.scene.bounded_functions(),
            self.scene.group_functions(),
        ]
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

impl TestFragmentBuilder {
    /// The raycasting every shader shares (scene, camera rays, ray marching), see `shaders/raymarch.glsl`.
    /// It goes where the shaders have `{raycast_definition}`.
    fn raycast_definition(&self) -> String {
        format!(
            include_str!("../shaders/raymarch.glsl"),
            scene_objects_function_definition = self.scene_objects_function_def(),
            scene_unified_sdf = self.scene.get_global_sdf(false),
            scene_bounded_sdf = self.scene.get_global_sdf(true),
            object_collision_id_definition = self.scene.define_collision_ids(&self.materials),
            collision_checks = self.scene.collision_checks(),
            normal_functions = self.scene.normal_functions(),
            object_distance_cases = self.scene.object_distance_cases(),
            sdf_grid_definition = self.scene.sdf_grid_definition()
        )
    }
}

macro_rules! fill {
    ($self:ident, $path:literal $(, $name:ident = $value:expr)*) => {
        format!(
            include_str!($path),
            material_list_definition = $self.material_list_def(),
            raycast_definition = $self.raycast_definition()
            $(, $name = $value)*
        )
    };
}

impl FragmentBuilder for TestFragmentBuilder {
    fn bounds_shader(&self) -> Option<BoundsShader> {
        let object_count = self.scene.all_object().len();
        (object_count > 0).then(|| BoundsShader {
            source: format!(
                include_str!("../shaders/bounds.glsl"),
                cells = CELLS,
                object_sdf_definitions = self.object_functions_def(),
                object_distance_cases = self.scene.object_distance_cases()
            ),
            object_count,
        })
    }

    fn set_object_bounds(&mut self, bounds: Vec<Option<Aabb>>) {
        self.scene.set_object_bounds(bounds);
    }

    fn sdf_grid_shader(&self) -> Option<SdfGridShader> {
        let info = self.scene.sdf_grid_domain()?;
        Some(SdfGridShader {
            source: format!(
                include_str!("../shaders/sdf_grid.glsl"),
                object_sdf_definitions = self.object_functions_def(),
                object_distance_cases = self.scene.object_distance_cases(),
                object_count = self.scene.all_object().len(),
                mask_components = info.mask_components
            ),
            info,
        })
    }

    fn set_sdf_grid(&mut self, grid: Option<GridInfo>) {
        self.scene.set_sdf_grid(grid);
    }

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
            (
                "path_tracing",
                fill!(
                    self,
                    "../shaders/path_tracing.glsl",
                    lights_definition = self.scene.lights_definition()
                ),
            ),
        ]
    }
}
