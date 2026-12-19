mod camera;
mod fps;
pub(crate) use camera::Camera;
mod settings;

use super::fragment_shader_builder::FragmentBuilder;
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

use glium::{
    Surface, VertexBuffer,
    glutin::surface::WindowSurface,
    winit::{
        application::ApplicationHandler,
        dpi::PhysicalPosition,
        event::{DeviceEvent, ElementState, KeyEvent, WindowEvent},
        event_loop::{ActiveEventLoop, EventLoop},
        keyboard::{KeyCode, PhysicalKey::Code},
        window::{self, Window},
    },
};

use crate::{
    graphical_types::Vertex,
    precompute::{bounds::compute_bounds, sdf_grid::{SdfGrid, compute_sdf_grid}},
    ui::{
        camera::MovementDirection,
        fps::{Benchmark, FpsCounter},
        settings::{
            Setting, WithSettings, accumulates, apply_overrides, float_setting, int_setting,
            settings_for,
        },
    },
};

use anyhow::{Context, Result};
use imgui_winit_support::{HiDpiMode, WinitPlatform};

/// How many sub-pixel positions of the camera rays have their first hit cached, see `primary_cache`
const PRIMARY_LAYERS: u32 = 8;
/// The view must be the same for that many frames before the first hits are cached, filling the cache costs
/// more than a frame
const FRAMES_BEFORE_CACHING: u32 = 2;
/// Above this many pixels the cache of the first hits comes out corrupted on some drivers (seen at 1920x800 and up
/// on an NVIDIA MX250), so the first hits are marched every frame instead
const MAX_CACHED_PIXELS: u32 = 1_500_000;

struct DenoiseTargets {
    guide: glium::Texture2d,
    ping: glium::Texture2d,
    pong: glium::Texture2d,
}

pub(crate) struct Application {
    window: Window,
    display: glium::backend::glutin::Display<WindowSurface>,

    shaders: Vec<(&'static str, glium::Program, Vec<Setting>)>,
    /// The glsl of every shader, in the same order, to build the heatmap variants
    sources: Vec<String>,
    /// The precomputed distance of the scene, read by the shaders far from the objects
    sdf_grid: Option<SdfGrid>,
    /// For the shaders that can read the first hit of their camera rays from `primary_cache`, in the same order
    /// as `shaders`: the program that fills it
    primary_programs: Vec<Option<glium::Program>>,
    /// The first hit of the camera rays for PRIMARY_LAYERS sub-pixel positions, stacked vertically
    primary_cache: Option<glium::texture::UnsignedTexture2d>,
    /// What the cache was made for (shader, camera position, rotation and screen size); `None` when it is empty
    primary_view: Option<(usize, [f32; 3], [f32; 2], [f32; 2])>,
    /// The view of the previous frame, and for how many frames it hasn't changed
    last_view: Option<(usize, [f32; 3], [f32; 2], [f32; 2])>,
    still_frames: u32,
    /// Filters the noise of the path tracer, see `shaders/denoise.glsl`
    denoise_program: glium::Program,
    /// What the denoiser needs, made when it is used: the normals and distances of the first hits,
    /// and two textures to alternate between while filtering
    denoise_targets: Option<DenoiseTargets>,
    /// Set by the button of the menu, the heatmap is rendered after the next frame
    heatmap_requested: bool,
    current_shader: usize,
    imgui: imgui::Context,
    platform: WinitPlatform,
    renderer: imgui_glium_renderer::Renderer,
    show_ui: bool,
    /// Set by `--average`: while the view doesn't change, the frames of the shaders that allow it are
    /// averaged. The value is the number of frames to average before a screenshot is taken.
    average: Option<u32>,
    /// The running average of the frames, and how many frames it holds
    accum: Option<glium::Texture2d>,
    accum_count: u32,
    /// The view the average was made for; the average restarts when it changes
    accum_view: Option<(usize, [f32; 3], [f32; 2])>,
    /// A setting was moved in the UI since the last frame
    settings_changed: bool,
    vertex_buffer: VertexBuffer<Vertex>,
    pressed_keys: HashMap<KeyCode, bool>,
    camera: camera::Camera,

    last_cursor_position: PhysicalPosition<f32>,
    start_time: Instant,
    last_frame: Instant,
    /// Where to save the first frame, if requested; cleared once saved
    screenshot: Option<PathBuf>,
    fps: FpsCounter,
    /// Measures the frame times then exits, if requested
    benchmark: Option<Benchmark>,
    /// Name of the shader that is shown, for the benchmark report
    shader_label: String,
}

impl Application {
    /// Creates the window, compiles the shaders of the `fragment_builder` and sets up imgui.
    /// The app starts on the shader called `shader` (an error lists the available ones if it doesn't exist),
    /// with the given `camera`. If `screenshot` is set, the first frame is saved there and the app exits.
    /// If `benchmark` is set (in seconds), the frame rate is measured for that long, printed, and the app exits.
    pub fn build(
        event_loop: &EventLoop<()>,
        fragment_builder: &mut dyn FragmentBuilder,
        fragment_shader_output: Option<PathBuf>,
        camera: camera::Camera,
        screenshot: Option<PathBuf>,
        shader: &str,
        benchmark: Option<f32>,
        setting_overrides: &[(String, String)],
        average: Option<u32>,
        size: Option<(u32, u32)>,
    ) -> Result<Application> {
        //let (window, display) =
        //    glium::backend::glutin::SimpleWindowBuilder::new().build(event_loop);
        let mut window_builder = glium::backend::glutin::SimpleWindowBuilder::new();
        if let Some((width, height)) = size {
            window_builder = window_builder.with_inner_size(width, height);
        }
        let (window, display) = window_builder.build(event_loop);
        println!(
            "Using GPU: {} (OpenGL {})",
            display.get_opengl_renderer_string(),
            display.get_opengl_version_string()
        );
        // A screenshot must not depend on the mouse, so the cursor is left alone
        if screenshot.is_none() {
            window
                .set_cursor_grab(window::CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(window::CursorGrabMode::Confined))
                .expect("unable to lock cursor in place");
            window.set_cursor_visible(false);
        }

        let vertex_buffer = Self::create_fragment_display(&display)
            .context("could not create the fragment display")?;
        // Preprocessing: the bounding box of every object, which the shaders use to skip them
        if let Some(bounds_shader) = fragment_builder.bounds_shader() {
            let start = Instant::now();
            match compute_bounds(&display, &bounds_shader.source, bounds_shader.object_count) {
                Ok(bounds) => {
                    println!(
                        "Computed the bounding boxes of {} objects ({} bounded) in {:.1} ms",
                        bounds.len(),
                        bounds.iter().flatten().count(),
                        start.elapsed().as_secs_f32() * 1000.0
                    );
                    fragment_builder.set_object_bounds(bounds);
                }
                Err(error) => eprintln!(
                    "Unable to compute the bounding boxes, rendering without them: {error:#}"
                ),
            }
        }
        // Then the distance of the whole scene on a grid, which the shaders read far from the objects
        let mut sdf_grid = None;
        if let Some(grid_shader) = fragment_builder.sdf_grid_shader() {
            let start = Instant::now();
            match compute_sdf_grid(&display, &grid_shader.source, grid_shader.info) {
                Ok(grid) => {
                    println!(
                        "Computed the SDF grid ({}x{}x{} cells) in {:.1} ms",
                        grid.info.dims[0],
                        grid.info.dims[1],
                        grid.info.dims[2],
                        start.elapsed().as_secs_f32() * 1000.0
                    );
                    fragment_builder.set_sdf_grid(Some(grid.info));
                    sdf_grid = Some(grid);
                }
                Err(error) => {
                    eprintln!("Unable to compute the SDF grid, rendering without it: {error:#}")
                }
            }
        }
        // Written before the shaders are compiled, so that it is there when they don't compile
        if let Some(destination) = fragment_shader_output {
            fragment_builder.debug_print(destination, shader)?;
        }
        let exported = fragment_builder.export_all();
        let sources = exported.iter().map(|(_, src)| src.clone()).collect();
        let (exported, primary_programs) = Self::init_primary_passes(&display, exported)
            .context("could not compile the passes caching the first hits")?;
        let mut shaders =
            Self::init_shaders(&display, exported).context("could not initialize the shaders")?;
        apply_overrides(
            shaders.iter_mut().map(|(_, _, settings)| settings),
            setting_overrides,
        )?;

        let current_shader = shaders
            .iter()
            .position(|(name, ..)| *name == shader)
            .with_context(|| {
                let names: Vec<_> = shaders.iter().map(|(name, ..)| *name).collect();
                format!("unknown shader {shader:?}, available: {names:?}")
            })?;

        let mut imgui = imgui::Context::create();
        imgui.set_ini_filename(None);
        let mut platform = WinitPlatform::new(&mut imgui);
        platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);
        let renderer = imgui_glium_renderer::Renderer::new(&mut imgui, &display)
            .context("could not create the imgui renderer")?;

        let denoise_program = glium::Program::from_source(
            &display,
            include_str!("../shaders/vertex.glsl"),
            include_str!("../shaders/denoise.glsl"),
            None,
        )
        .context("could not compile the denoiser")?;

        Ok(Application {
            window,
            display,
            vertex_buffer,
            shaders,
            sources,
            sdf_grid,
            primary_programs,
            denoise_program,
            denoise_targets: None,
            primary_cache: None,
            primary_view: None,
            last_view: None,
            still_frames: 0,
            heatmap_requested: false,
            current_shader,
            imgui,
            platform,
            renderer,
            show_ui: false,
            average,
            accum: None,
            accum_count: 0,
            accum_view: None,
            settings_changed: false,
            pressed_keys: HashMap::new(),
            camera,
            last_cursor_position: PhysicalPosition { x: 0.0, y: 0.0 },
            start_time: Instant::now(),
            last_frame: Instant::now(),
            screenshot,
            fps: FpsCounter::new(),
            benchmark: benchmark.map(|seconds| {
                Benchmark::new(Duration::from_secs(2), Duration::from_secs_f32(seconds))
            }),
            shader_label: shader.to_string(),
        })
    }

    /// Whether the camera follows the mouse and the keys. Not during a benchmark or while waiting to
    /// take a screenshot, which need the same view all along.
    fn camera_is_controlled(&self) -> bool {
        self.benchmark.is_none() && self.screenshot.is_none()
    }

    fn handle_input(&mut self, key_event: KeyEvent) {
        if !self.camera_is_controlled() {
            return;
        }
        let code = match key_event.physical_key {
            Code(code) => code,
            _ => return,
        };
        self.pressed_keys
            .insert(code, key_event.state == ElementState::Pressed);
    }

    fn is_pressed(&self, key: KeyCode) -> bool {
        self.pressed_keys.get(&key).unwrap_or(&false).clone()
    }

    fn create_fragment_display(
        display: &glium::backend::glutin::Display<WindowSurface>,
    ) -> Result<VertexBuffer<Vertex>> {
        let vertex1 = Vertex {
            position: [-1.0, -3.0],
            //color: [3.0, 0.0, 0.0],
        };
        let vertex2 = Vertex {
            position: [-1.0, 1.0],
            //color: [0.0, 1.0, 0.0],
        };
        let vertex3 = Vertex {
            position: [3.0, 1.0],
            //color: [0.0, 0.0, 3.0],
        };
        let shape = vec![vertex1, vertex2, vertex3];
        let vertex_buffer = glium::VertexBuffer::new(display, &shape)
            .context("could not create the vertex buffer")?;
        Ok(vertex_buffer)
    }

    /// For the shaders that can cache the first hit of their camera rays (the ones that use PRIMARY_LAYERS),
    /// defines it in their source and compiles the program that fills the cache (with PRIMARY_PASS).
    fn init_primary_passes(
        display: &glium::backend::glutin::Display<WindowSurface>,
        exported: Vec<(&'static str, String)>,
    ) -> anyhow::Result<(Vec<(&'static str, String)>, Vec<Option<glium::Program>>)> {
        let vertex_shader_src = include_str!("../shaders/vertex.glsl");
        let define = |source: &str, defines: &str| source.replacen("#version 460", &format!("#version 460\n{defines}"), 1);
        let mut programs = Vec::new();
        let mut sources = Vec::new();
        for (name, source) in exported {
            if source.contains("PRIMARY_PASS") {
                let layers = format!("#define PRIMARY_LAYERS {PRIMARY_LAYERS}\n");
                let pass = define(&source, &format!("{layers}#define PRIMARY_PASS\n"));
                programs.push(Some(
                    glium::Program::from_source(display, vertex_shader_src, &pass, None)
                        .with_context(|| format!("could not compile the {name} primary pass"))?,
                ));
                sources.push((name, define(&source, &layers)));
            } else {
                programs.push(None);
                sources.push((name, source));
            }
        }
        Ok((sources, programs))
    }

    fn init_shaders(
        display: &glium::backend::glutin::Display<WindowSurface>,
        exported: Vec<(&'static str, String)>,
    ) -> anyhow::Result<Vec<(&'static str, glium::Program, Vec<Setting>)>> {
        // Start by loading the shaders' code
        let vertex_shader_src = include_str!("../shaders/vertex.glsl");

        exported
            .into_iter()
            .map(|(name, fragment_src)| {
                let program =
                    glium::Program::from_source(display, vertex_shader_src, &fragment_src, None)
                        .with_context(|| format!("could not compile the {name} shader"))?;
                Ok((name, program, settings_for(name)))
            })
            .collect()
    }

    /// Releases the cursor and shows the menu, or goes back to camera control
    fn toggle_ui(&mut self) {
        self.show_ui = !self.show_ui;
        if self.show_ui {
            let _ = self.window.set_cursor_grab(window::CursorGrabMode::None);
        } else {
            let _ = self
                .window
                .set_cursor_grab(window::CursorGrabMode::Locked)
                .or_else(|_| {
                    self.window
                        .set_cursor_grab(window::CursorGrabMode::Confined)
                });
        }
        self.window.set_cursor_visible(self.show_ui);
    }

    /// Moves the camera from the pressed keys, then draws one frame (the shader and the imgui settings).
    /// If a screenshot was requested, it is taken before presenting the frame, saved, and the event loop exits.
    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        // Time since the previous frame, so movement speed doesn't depend on the frame rate
        let now = Instant::now();
        // Clamped so a long stall (e.g. a shader recompile) doesn't teleport the camera
        let frame_time = now.duration_since(self.last_frame);
        let dt = frame_time.as_secs_f32().min(0.1);
        self.last_frame = now;

        // While a screenshot waits for its frames, the title shows the progress instead
        let waiting_for_screenshot = self.screenshot.is_some() && self.average.is_some();
        if let Some(fps) = self.fps.tick()
            && !waiting_for_screenshot
        {
            self.window
                .set_title(&format!("marcher - {fps:.0} fps ({:.2} ms)", 1000.0 / fps));
        }
        if let Some(result) = self
            .benchmark
            .as_mut()
            .and_then(|benchmark| benchmark.frame(frame_time))
        {
            println!(
                "{}: {:.1} fps on average ({:.3} ms/frame, 99% of the frames under {:.3} ms, worst {:.3} ms, {} frames)",
                self.shader_label,
                result.average_fps,
                result.average_ms,
                result.p99_ms,
                result.worst_ms,
                result.frames
            );
            event_loop.exit();
        }

        // Let's start with input handling

        if self.is_pressed(glium::winit::keyboard::KeyCode::KeyW) {
            self.camera.move_in_direction(MovementDirection::Front, dt);
        } else if self.is_pressed(glium::winit::keyboard::KeyCode::KeyS) {
            self.camera.move_in_direction(MovementDirection::Back, dt);
        }
        if self.is_pressed(glium::winit::keyboard::KeyCode::KeyA) {
            self.camera.move_in_direction(MovementDirection::Left, dt);
        } else if self.is_pressed(glium::winit::keyboard::KeyCode::KeyD) {
            self.camera.move_in_direction(MovementDirection::Right, dt);
        }
        if self.is_pressed(glium::winit::keyboard::KeyCode::Space) {
            self.camera.move_in_direction(MovementDirection::Up, dt);
        } else if self.is_pressed(glium::winit::keyboard::KeyCode::ShiftLeft) {
            self.camera.move_in_direction(MovementDirection::Down, dt);
        }

        // Then we draw the frame

        let mut frame = self.display.draw();
        let (width, height) = frame.get_dimensions();
        let screen_size: [f32; 2] = [width as f32, height as f32]; // This will be sent over to the GPU

        let accumulating =
            self.average.is_some() && accumulates(self.shaders[self.current_shader].0);
        // The denoiser filters the output of the path tracer, which then goes to textures instead of the screen
        let denoise_passes = if self.shaders[self.current_shader].0 == "path_tracing" {
            int_setting(&self.shaders[self.current_shader].2, "denoise_passes").unwrap_or(0)
        } else {
            0
        };
        let denoising = denoise_passes > 0;
        let resized = self
            .accum
            .as_ref()
            .is_none_or(|t| t.dimensions() != (width, height));
        if (accumulating || denoising) && resized {
            let display = &self.display;
            let texture = || {
                glium::Texture2d::empty_with_format(
                    display,
                    glium::texture::UncompressedFloatFormat::F32F32F32F32,
                    glium::texture::MipmapsOption::NoMipmap,
                    width,
                    height,
                )
                .context("unable to create a texture of the denoiser")
            };
            self.accum = Some(texture()?);
            self.denoise_targets = Some(DenoiseTargets {
                guide: texture()?,
                ping: texture()?,
                pong: texture()?,
            });
        }
        if accumulating {
            // Start a new average when what is seen changes
            let view = (
                self.current_shader,
                self.camera.get_position(),
                self.camera.get_rotation(),
            );
            let settings_changed = std::mem::take(&mut self.settings_changed);
            if resized || settings_changed || self.accum_view != Some(view) {
                self.accum_count = 0;
                self.accum_view = Some(view);
                // Cleared, as the first frame is blended with what is there
                if let Some(accum) = &self.accum {
                    accum.as_surface().clear_color(0.0, 0.0, 0.0, 1.0);
                }
                if let Some(targets) = &self.denoise_targets {
                    targets.guide.as_surface().clear_color(0.0, 0.0, 0.0, 1.0);
                }
            }
            self.accum_count = self.accum_count.saturating_add(1);
            if let (Some(frames), true) = (self.average, self.screenshot.is_some()) {
                let percent = (self.accum_count * 100 / frames.max(1)).min(100);
                self.window
                    .set_title(&format!("marcher - rendering {percent}%"));
            }
        }

        // The first hits of the camera rays only change with the view, so they are kept while it doesn't
        let view = (
            self.current_shader,
            self.camera.get_position(),
            self.camera.get_rotation(),
            screen_size,
        );
        if self.last_view == Some(view) {
            self.still_frames = self.still_frames.saturating_add(1);
        } else {
            self.last_view = Some(view);
            self.still_frames = 0;
        }
        if let Some(pass) = &self.primary_programs[self.current_shader]
            && self.primary_view != Some(view)
            && self.still_frames >= FRAMES_BEFORE_CACHING
            && width * height <= MAX_CACHED_PIXELS
        {
            let settings = &self.shaders[self.current_shader].2;
            let size = (width, height * PRIMARY_LAYERS);
            if self.primary_cache.as_ref().is_none_or(|t| t.dimensions() != size) {
                self.primary_cache = glium::texture::UnsignedTexture2d::empty_with_format(
                    &self.display,
                    glium::texture::UncompressedUintFormat::U32U32U32U32,
                    glium::texture::MipmapsOption::NoMipmap,
                    size.0,
                    size.1,
                )
                .inspect_err(|error| eprintln!("Unable to create the cache of the first hits: {error}"))
                .ok();
            }
            if let Some(cache) = &self.primary_cache {
                let result = cache.as_surface().draw(
                    &self.vertex_buffer,
                    glium::index::NoIndices(glium::index::PrimitiveType::TrianglesList),
                    pass,
                    &WithSettings {
                        base: uniform! {
                            screen_size: screen_size,
                            camera_position: self.camera.get_position(),
                            camera_rotation_mat: self.camera.get_rotation_matrix(),
                            seed_time: 0u32
                        },
                        settings,
                        grid: self.sdf_grid.as_ref(),
                        primary: None,
                    },
                    &Default::default(),
                );
                match result {
                    Ok(()) => self.primary_view = Some(view),
                    Err(error) => {
                        eprintln!("Unable to cache the first hits: {error}");
                        self.primary_cache = None;
                    }
                }
            }
        }
        let cache = if self.primary_view == Some(view) {
            self.primary_cache.as_ref()
        } else {
            None
        };

        let (_, program, settings) = &self.shaders[self.current_shader];
        // SAFETY : i don't care if it wraps around.
        // Frames drawn within the same millisecond must not get the same noise, so the frame count is mixed in
        let seed_time = (self.start_time.elapsed().as_millis() as u32)
            ^ if accumulating {
                self.accum_count.wrapping_mul(0x9E37_79B9)
            } else {
                0
            };
        let uniforms = WithSettings {
            base: uniform! {
            screen_size: screen_size,
            camera_position: self.camera.get_position(),
            camera_rotation_mat: self.camera.get_rotation_matrix(),
            seed_time: seed_time
            },
            settings,
            grid: self.sdf_grid.as_ref(),
            primary: cache,
        };
        let primitives = glium::index::NoIndices(glium::index::PrimitiveType::TrianglesList);
        let mut shot_texture: Option<glium::Texture2d> = None;
        if let (true, Some(accum), Some(targets)) = (denoising, &self.accum, &self.denoise_targets) {
            // The path tracer gives its color and what the first hits look like
            let mut params = glium::DrawParameters::default();
            if accumulating {
                let blending = glium::BlendingFunction::Addition {
                    source: glium::LinearBlendingFactor::ConstantAlpha,
                    destination: glium::LinearBlendingFactor::OneMinusConstantAlpha,
                };
                params.blend = glium::Blend {
                    color: blending,
                    alpha: blending,
                    constant_value: (0.0, 0.0, 0.0, 1.0 / self.accum_count as f32),
                };
            }
            // The two textures are drawn one after the other, in bands that are waited for: at high resolutions the driver kills
            // a draw that takes too long (the image then stays black), and drawing to both at once makes it longer
            let mut color_target = glium::framebuffer::MultiOutputFrameBuffer::new(&self.display, [("color", accum)])
                .context("unable to draw to the textures of the denoiser")?;
            const BANDS: u32 = 16;
            for band in 0..BANDS {
                let bottom = height * band / BANDS;
                let top = height * (band + 1) / BANDS;
                params.scissor = Some(glium::Rect { left: 0, bottom, width, height: top - bottom });
                color_target
                    .draw(&self.vertex_buffer, primitives, program, &uniforms, &params)
                    .context("unable to draw the frame")
                    .unwrap();
                self.display.finish();
            }
            if !accumulating || self.accum_count <= 1 {
                let mut guide_target =
                    glium::framebuffer::MultiOutputFrameBuffer::new(&self.display, [("guide_out", &targets.guide)])
                        .context("unable to draw to the textures of the denoiser")?;
                for band in 0..BANDS {
                    let bottom = height * band / BANDS;
                    let top = height * (band + 1) / BANDS;
                    let band_params = glium::DrawParameters {
                        scissor: Some(glium::Rect { left: 0, bottom, width, height: top - bottom }),
                        ..Default::default()
                    };
                    guide_target
                        .draw(&self.vertex_buffer, primitives, program, &uniforms, &band_params)
                        .context("unable to draw the guide")
                        .unwrap();
                    self.display.finish();
                }
            }
            // Then each pass reads the previous one, and the last one draws on the screen
            let frames = if accumulating { self.accum_count as f32 } else { 1.0 };
            let strength = float_setting(settings, "denoise_strength").unwrap_or(1.0);
            let mut source = accum;
            for pass in 0..denoise_passes {
                fn sampler(texture: &glium::Texture2d) -> glium::uniforms::Sampler<'_, glium::Texture2d> {
                    texture
                        .sampled()
                        .magnify_filter(glium::uniforms::MagnifySamplerFilter::Nearest)
                        .minify_filter(glium::uniforms::MinifySamplerFilter::Nearest)
                }
                let pass_uniforms = uniform! {
                    noisy: sampler(source),
                    guide: sampler(&targets.guide),
                    step_size: 1i32 << pass,
                    iteration: pass,
                    frames: frames,
                    denoise_strength: strength,
                    screen_size: screen_size,
                    camera_position: self.camera.get_position(),
                    camera_rotation_mat: self.camera.get_rotation_matrix()
                };
                if pass == denoise_passes - 1 {
                    // A screenshot is read from a texture: the window can't be relied on for it (hidden or covered, it may hold garbage)
                    if self.screenshot.is_some() && !(accumulating && self.accum_count < self.average.unwrap_or(1)) {
                        let texture = glium::Texture2d::empty(&self.display, width, height)
                            .context("unable to create the screenshot texture")?;
                        texture
                            .as_surface()
                            .draw(&self.vertex_buffer, primitives, &self.denoise_program, &pass_uniforms, &Default::default())
                            .context("unable to denoise the frame")
                            .unwrap();
                        texture.as_surface().fill(&frame, glium::uniforms::MagnifySamplerFilter::Nearest);
                        shot_texture = Some(texture);
                    } else {
                        frame
                            .draw(&self.vertex_buffer, primitives, &self.denoise_program, &pass_uniforms, &Default::default())
                            .context("unable to denoise the frame")
                            .unwrap();
                    }
                } else {
                    let destination = if pass % 2 == 0 { &targets.ping } else { &targets.pong };
                    destination
                        .as_surface()
                        .draw(&self.vertex_buffer, primitives, &self.denoise_program, &pass_uniforms, &Default::default())
                        .context("unable to denoise the frame")
                        .unwrap();
                    source = destination;
                }
            }
        } else if let (true, Some(accum)) = (accumulating, &self.accum) {
            // Blending with a weight of 1/n makes the texture the average of the n frames drawn so far
            let blending = glium::BlendingFunction::Addition {
                source: glium::LinearBlendingFactor::ConstantAlpha,
                destination: glium::LinearBlendingFactor::OneMinusConstantAlpha,
            };
            let params = glium::DrawParameters {
                blend: glium::Blend {
                    color: blending,
                    alpha: blending,
                    constant_value: (0.0, 0.0, 0.0, 1.0 / self.accum_count as f32),
                },
                ..Default::default()
            };
            let mut target = accum.as_surface();
            target
                .draw(&self.vertex_buffer, primitives, program, &uniforms, &params)
                .context("unable to draw the frame")
                .unwrap();
            target.fill(&frame, glium::uniforms::MagnifySamplerFilter::Nearest);
        } else {
            frame.clear_color(0.0, 0.0, 0.0, 1.0);
            frame
                .draw(
                    &self.vertex_buffer,
                    primitives,
                    program,
                    &uniforms,
                    &Default::default(),
                )
                .context("unable to draw the frame")
                .unwrap();
        }

        let mut settings_changed = false;
        if self.show_ui {
            self.platform
                .prepare_frame(self.imgui.io_mut(), &self.window)
                .expect("imgui frame preparation");
            let ui = self.imgui.frame();
            ui.window("Renderer").always_auto_resize(true).build(|| {
                ui.text(format!("{:.0} fps", self.fps.fps()));
                let names: Vec<_> = self.shaders.iter().map(|(name, ..)| *name).collect();
                ui.combo_simple_string("Fragment shader", &mut self.current_shader, &names);
                if ui.button("Save heatmap of the render time") {
                    self.heatmap_requested = true;
                }
                ui.separator();
                if accumulating {
                    ui.text(format!("{} frames averaged", self.accum_count));
                }
                for setting in &mut self.shaders[self.current_shader].2 {
                    settings_changed |= setting.draw(ui);
                }
            });
            self.platform.prepare_render(ui, &self.window);
            let draw_data = self.imgui.render();
            // imgui 0.12 builds a slice from a null pointer when there is nothing to draw
            if draw_data.draw_lists_count() > 0 {
                self.renderer
                    .render(&mut frame, draw_data)
                    .expect("imgui rendering");
            }
        }

        // The front buffer is not reliable right after the first swap, so copy the back buffer before presenting it
        if std::mem::take(&mut self.heatmap_requested) {
            match self.save_heatmap(screen_size) {
                Ok(path) => println!("Heatmap saved to {}", path.display()),
                Err(error) => eprintln!("Unable to save the heatmap: {error:#}"),
            }
        }

        self.settings_changed |= settings_changed;
        if settings_changed {
            // The first hits depend on the settings (max_steps...)
            self.primary_view = None;
        }

        // With `--average`, the screenshot waits for the requested number of frames
        let averaging = accumulating && self.accum_count < self.average.unwrap_or(1);
        let screenshot = match self.screenshot.take_if(|_| !averaging) {
            Some(path) => Some((path, match &shot_texture {
                Some(texture) => {
                    let raw: glium::texture::RawImage2d<'_, u8> = texture.read();
                    image::ImageBuffer::from_raw(raw.width, raw.height, raw.data.into_owned())
                        .context("screenshot size does not match its dimensions")?
                }
                None => self.capture(&frame, width, height)?,
            })),
            None => None,
        };

        frame.finish().unwrap();

        if let Some((path, image)) = screenshot {
            // OpenGL's origin is the bottom-left corner
            image::DynamicImage::ImageRgba8(image)
                .flipv()
                .save(&path)
                .with_context(|| format!("unable to save the screenshot to {}", path.display()))?;
            event_loop.exit();
        }
        Ok(())
    }

    /// Renders the current shader again, with the time (in GPU clock cycles) that every pixel took
    /// instead of its color, and saves it as `heatmap_<shader>.png`: black for the fastest pixels, then
    /// blue, red, yellow and white for the slowest. Needs `GL_ARB_shader_clock`.
    /// The scale stops at the 99.5th percentile, so that a few very slow pixels don't hide the rest.
    fn save_heatmap(&self, screen_size: [f32; 2]) -> Result<PathBuf> {
        let (name, _, settings) = &self.shaders[self.current_shader];
        let source = timed_source(&self.sources[self.current_shader])?;
        let program = glium::Program::from_source(
            &self.display,
            include_str!("../shaders/vertex.glsl"),
            &source,
            None,
        )
        .context("could not compile the timed shader (is GL_ARB_shader_clock supported?)")?;
        let (width, height) = (screen_size[0] as u32, screen_size[1] as u32);
        let texture = glium::Texture2d::empty_with_format(
            &self.display,
            glium::texture::UncompressedFloatFormat::F32F32F32F32,
            glium::texture::MipmapsOption::NoMipmap,
            width,
            height,
        )
        .context("unable to create the heatmap texture")?;
        let mut target = texture.as_surface();
        target.clear_color(0.0, 0.0, 0.0, 1.0);
        target
            .draw(
                &self.vertex_buffer,
                glium::index::NoIndices(glium::index::PrimitiveType::TrianglesList),
                &program,
                &WithSettings {
                    base: uniform! {
                        screen_size: screen_size,
                        camera_position: self.camera.get_position(),
                        camera_rotation_mat: self.camera.get_rotation_matrix(),
                        seed_time: self.start_time.elapsed().as_millis() as u32
                    },
                    settings,
                    grid: self.sdf_grid.as_ref(),
                    primary: None,
                },
                &Default::default(),
            )
            .context("unable to draw the timed frame")?;
        let rows: Vec<Vec<(f32, f32, f32, f32)>> = texture
            .main_level()
            .first_layer()
            .into_image(None)
            .context("the heatmap texture has no image")?
            .raw_read(&glium::Rect {
                left: 0,
                bottom: 0,
                width,
                height,
            });
        let mut times: Vec<f32> = rows.iter().flatten().map(|p| p.0.max(0.0)).collect();
        times.sort_by(f32::total_cmp);
        let min = times.first().copied().unwrap_or(0.0);
        let max = times[(times.len() as f32 * 0.995) as usize].max(min + 1.0);
        let mut image = image::RgbImage::new(width, height);
        for (y, row) in rows.iter().enumerate() {
            for (x, pixel) in row.iter().enumerate() {
                let heat = ((pixel.0.max(0.0) - min) / (max - min)).clamp(0.0, 1.0);
                // OpenGL's origin is the bottom-left corner
                image.put_pixel(
                    x as u32,
                    height - 1 - y as u32,
                    image::Rgb(heat_color(heat)),
                );
            }
        }
        let path = PathBuf::from(format!("heatmap_{name}.png"));
        image
            .save(&path)
            .with_context(|| format!("unable to save the heatmap to {}", path.display()))?;
        println!("Pixel times: fastest {min:.0}, slowest shown {max:.0} cycles");
        Ok(path)
    }

    /// Copies what has been drawn on the frame so far
    fn capture(&self, frame: &glium::Frame, width: u32, height: u32) -> Result<image::RgbaImage> {
        let texture = glium::Texture2d::empty(&self.display, width, height)
            .context("unable to create the screenshot texture")?;
        frame.blit_color(
            &glium::Rect {
                left: 0,
                bottom: 0,
                width,
                height,
            },
            &texture.as_surface(),
            &glium::BlitTarget {
                left: 0,
                bottom: 0,
                width: width as i32,
                height: height as i32,
            },
            glium::uniforms::MagnifySamplerFilter::Nearest,
        );
        let raw: glium::texture::RawImage2d<'_, u8> = texture.read();
        image::ImageBuffer::from_raw(raw.width, raw.height, raw.data.into_owned())
            .context("screenshot size does not match its dimensions")
    }
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, _event_loop: &glium::winit::event_loop::ActiveEventLoop) {
        ()
    }

    fn about_to_wait(&mut self, _event_loop: &glium::winit::event_loop::ActiveEventLoop) {
        self.window.request_redraw(); // This is needed to have frames continuously
    }

    fn device_event(
        &mut self,
        _event_loop: &glium::winit::event_loop::ActiveEventLoop,
        _device_id: glium::winit::event::DeviceId,
        event: glium::winit::event::DeviceEvent,
    ) {
        match event {
            DeviceEvent::MouseMotion { delta } if !self.show_ui && self.camera_is_controlled() => {
                let (d_x, d_y) = delta;
                self.camera.mouse_moved(d_x as f32, d_y as f32);
            }
            _ => (),
        }
    }

    fn window_event(
        &mut self,
        event_loop: &glium::winit::event_loop::ActiveEventLoop,
        window_id: glium::winit::window::WindowId,
        event: WindowEvent,
    ) {
        self.platform.handle_event::<()>(
            self.imgui.io_mut(),
            &self.window,
            &glium::winit::event::Event::WindowEvent {
                window_id,
                event: event.clone(),
            },
        );
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(window_size) => {
                self.display.resize(window_size.into());
            }
            WindowEvent::RedrawRequested => {
                self.redraw(event_loop).expect("unable to render the frame");
            }
            WindowEvent::KeyboardInput { event, .. } => match event {
                KeyEvent {
                    repeat: false,
                    state: ElementState::Pressed,
                    physical_key: Code(KeyCode::Tab),
                    ..
                } => self.toggle_ui(),
                KeyEvent { repeat: false, .. } => self.handle_input(event),
                _ => (), // Ignore OS-level repetition for held keys
            },
            WindowEvent::CursorMoved { position, .. }
                if !self.show_ui && self.camera_is_controlled() =>
            {
                let new_position: PhysicalPosition<f32> = PhysicalPosition {
                    x: position.x as f32,
                    y: position.y as f32,
                };
                self.camera.mouse_moved(
                    new_position.x - self.last_cursor_position.x,
                    new_position.y - self.last_cursor_position.y,
                );
                self.last_cursor_position = new_position;
            }

            _ => (),
        }
    }
}

/// The shader with its `main` timed: the color becomes the number of GPU clock cycles `main` took,
/// to be read back as a float
fn timed_source(source: &str) -> Result<String> {
    let version_end = source
        .find('\n')
        .filter(|_| source.starts_with("#version"))
        .context("the shader has no #version line")?;
    let (version, rest) = source.split_at(version_end);
    anyhow::ensure!(rest.contains("void main()"), "the shader has no main");
    Ok(format!(
        "{version}\n#extension GL_ARB_shader_clock : require{}\n{TIMED_MAIN}",
        rest.replace("void main()", "void timed_main()")
    ))
}

/// The `main` of a timed shader, which runs the real one (renamed `timed_main`) between two clock reads
const TIMED_MAIN: &str = "
void main() {
    uvec2 start = clock2x32ARB();
    timed_main();

    // The second read is in a branch that depends on the color, so that the compiler can't move it
    // before the work. The condition is always true.
    float work = color.r + color.g + color.b + color.a;
    uvec2 end = start;
    if (work > -1.0e30 || isnan(work)) {
        end = clock2x32ARB();
    }

    // The counter wraps around, so the difference has to be read as signed
    color = vec4(float(int(end.x - start.x)), 0.0, 0.0, 1.0);
}
";

/// black, blue, red, yellow, white for 0 to 1
fn heat_color(heat: f32) -> [u8; 3] {
    const STOPS: [[f32; 3]; 5] = [
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, 1.0, 1.0],
    ];
    let scaled = heat * (STOPS.len() - 1) as f32;
    let i = (scaled as usize).min(STOPS.len() - 2);
    let t = scaled - i as f32;
    std::array::from_fn(|c| ((STOPS[i][c] * (1.0 - t) + STOPS[i + 1][c] * t) * 255.0) as u8)
}
