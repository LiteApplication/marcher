use crate::{
    fragment_shader_builder::{FragmentBuilder, materials::MaterialList, scene::Scene},
    language::resolve::import_file,
};
use anyhow::{Context, Result};
use clap::Parser;
use fragment_shader_builder::{PregeneratedFragmentBuilder, TestFragmentBuilder};
use std::path;

#[macro_use]
extern crate glium;

mod fragment_shader_builder;
mod graphical_types;
mod language;
mod precompute;
mod ui;

/// Raymarcher
#[derive(Parser)]
struct Args {
    /// Scene file to load
    #[arg(default_value = "examples/cube_and_sphere.mc")]
    file: path::PathBuf,
    /// Name of the scene to render
    #[arg(default_value = "World")]
    scene: String,
    /// Initial camera position
    #[arg(short = 'p', long, num_args = 3, value_names = ["X", "Y", "Z"],
          default_values_t = [0.0, 0.0, 0.0], allow_negative_numbers = true)]
    camera_position: Vec<f32>,
    /// Point the camera initially looks at
    #[arg(short = 't', long, num_args = 3, value_names = ["X", "Y", "Z"],
          allow_negative_numbers = true)]
    camera_target: Option<Vec<f32>>,
    /// Save the first rendered frame to this file, then exit
    #[arg(long, value_name = "FILE")]
    screenshot: Option<path::PathBuf>,
    /// Save the shader code to this file, then exit
    #[arg(long, value_name = "FS_OUPUT")]
    fragment_shader_output: Option<path::PathBuf>,
    /// Size of the window in pixels (and of the screenshot), e.g. `--size 1920 1080`
    #[arg(long, num_args = 2, value_names = ["WIDTH", "HEIGHT"])]
    size: Option<Vec<u32>>,
    /// Fragment shader to start with (depth, normal, pbr, pbr_lights, path_tracing). With
    /// `--shader-file` it is the shader whose settings (`max_steps`...) the loaded file uses.
    #[arg(long, default_value = "pbr_lights")]
    shader: String,
    /// Use this glsl fragment shader as it is (like the ones from `--fragment-shader-output`), instead of
    /// generating them from the scene file
    #[arg(long, value_name = "FILE")]
    shader_file: Option<path::PathBuf>,
    /// Measure the frame rate for this many seconds (after a 2 seconds warmup), print it and exit.
    /// Use `vblank_mode=0` to turn vsync off, or the frame rate will be capped by the screen
    #[arg(long, value_name = "SECONDS")]
    benchmark: Option<f32>,
    /// Shader setting to apply, as NAME=VALUE (repeatable). Vectors and colors take 3 comma-separated
    /// numbers, e.g. `--set max_steps=200 --set light_direction=0.5,0.75,-0.4`
    #[arg(short = 's', long = "set", value_name = "NAME=VALUE", value_parser = parse_setting,
          allow_negative_numbers = true)]
    settings: Vec<(String, String)>,
    /// Average the frames while the camera and the settings don't change, for the shaders with random
    /// output (path_tracing). With `--screenshot`, the screenshot is taken once FRAMES frames are
    /// averaged (1 if omitted)
    #[arg(long, value_name = "FRAMES", num_args = 0..=1, default_missing_value = "1")]
    average: Option<u32>,
}

fn parse_setting(s: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(name, value)| (name.trim().to_string(), value.to_string()))
        .ok_or_else(|| format!("expected NAME=VALUE, got {s:?}"))
}

/// Loads the scene called `scene_name` from a scene `file` (resolving its imports), and returns it
/// with the list of the materials its objects use.
fn load_scene(file: &path::Path, scene_name: &str) -> Result<(MaterialList, Scene)> {
    let scene = import_file(file)
        .with_context(|| format!("Unable to load {}", file.display()))?
        .scene(scene_name)
        .with_context(|| format!("Unable to build the scene {scene_name}"))?;
    Ok((scene.material_list(), scene))
}

/// Reads the arguments, loads the scene, optionally writes the generated shader to a file, then
/// opens the window and runs the app until it is closed.
fn main() -> Result<()> {
    let args = Args::parse();
    let position = [
        args.camera_position[0],
        args.camera_position[1],
        args.camera_position[2],
    ];
    let camera = match args.camera_target {
        Some(t) => ui::Camera::looking_at(position, [t[0], t[1], t[2]]),
        None => ui::Camera::looking_at(position, [position[0], position[1], position[2] + 1.0]),
    };

    let event_loop = glium::winit::event_loop::EventLoop::builder()
        .build()
        .expect("event loop building");

    // Either the shader is given and nothing is generated, or it comes from the scene
    let mut fragment_builder: Box<dyn FragmentBuilder> = match &args.shader_file {
        Some(file) => Box::new(
            PregeneratedFragmentBuilder::from_file(file, &args.shader)
                .with_context(|| format!("Unable to read {}", file.display()))?,
        ),
        None => {
            let (materials, scene) = load_scene(&args.file, &args.scene)?;
            Box::new(TestFragmentBuilder::new(materials, scene))
        }
    };

    let mut app = ui::Application::build(
        &event_loop,
        &mut *fragment_builder,
        args.fragment_shader_output,
        camera,
        args.screenshot,
        &args.shader,
        args.benchmark,
        &args.settings,
        args.average,
        args.size.as_deref().map(|s| (s[0], s[1])),
    )
    .expect("could not initialise app");
    event_loop
        .run_app(&mut app)
        .expect("Error while running the app");

    Ok(())
}
