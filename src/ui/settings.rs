use anyhow::{Context, Result, bail};
use glium::uniforms::{UniformValue, Uniforms};

/// A tweakable shader uniform, shown as a slider in the UI.
/// To expose a new one: declare the uniform in the glsl file, then add it in `settings_for`.
pub enum Setting {
    Int {
        name: &'static str,
        value: i32,
        range: (i32, i32),
    },
    Float {
        name: &'static str,
        value: f32,
        range: (f32, f32),
    },
    Vec3 {
        name: &'static str,
        value: [f32; 3],
        range: (f32, f32),
    },
    Color {
        name: &'static str,
        value: [f32; 3],
    },
}

impl Setting {
    pub fn name(&self) -> &'static str {
        match self {
            Setting::Int { name, .. }
            | Setting::Float { name, .. }
            | Setting::Vec3 { name, .. }
            | Setting::Color { name, .. } => name,
        }
    }

    /// Sets the value from text: a number, or three numbers separated by commas for vectors and colors.
    /// The value is clamped to the setting's range.
    pub fn set_from_str(&mut self, text: &str) -> Result<()> {
        fn vec3(text: &str) -> Result<[f32; 3]> {
            let parts: Vec<f32> = text
                .split(',')
                .map(|p| {
                    p.trim()
                        .parse::<f32>()
                        .with_context(|| format!("invalid number {p:?}"))
                })
                .collect::<Result<_>>()?;
            match parts[..] {
                [x, y, z] => Ok([x, y, z]),
                _ => bail!("expected 3 comma-separated numbers, got {text:?}"),
            }
        }
        match self {
            Setting::Int { value, range, .. } => {
                let v: i32 = text
                    .trim()
                    .parse()
                    .with_context(|| format!("invalid integer {text:?}"))?;
                *value = v.clamp(range.0, range.1);
            }
            Setting::Float { value, range, .. } => {
                let v: f32 = text
                    .trim()
                    .parse()
                    .with_context(|| format!("invalid number {text:?}"))?;
                *value = v.clamp(range.0, range.1);
            }
            Setting::Vec3 { value, range, .. } => {
                *value = vec3(text)?.map(|v| v.clamp(range.0, range.1));
            }
            Setting::Color { value, .. } => *value = vec3(text)?,
        }
        Ok(())
    }

    /// Draws the widget, and returns whether the value was changed
    pub fn draw(&mut self, ui: &imgui::Ui) -> bool {
        let name = self.name();
        match self {
            Setting::Int { value, range, .. } => ui.slider(name, range.0, range.1, value),
            Setting::Float { value, range, .. } => ui.slider(name, range.0, range.1, value),
            Setting::Vec3 { value, range, .. } => {
                ui.slider_config(name, range.0, range.1).build_array(value)
            }
            Setting::Color { value, .. } => ui.color_edit3(name, value),
        }
    }

    fn uniform(&self) -> UniformValue<'_> {
        match self {
            Setting::Int { value, .. } => UniformValue::SignedInt(*value),
            Setting::Float { value, .. } => UniformValue::Float(*value),
            Setting::Vec3 { value, .. } | Setting::Color { value, .. } => {
                UniformValue::Vec3(*value)
            }
        }
    }
}

/// The value of the integer setting with that name
pub fn int_setting(settings: &[Setting], name: &str) -> Option<i32> {
    settings.iter().find_map(|s| match s {
        Setting::Int { name: n, value, .. } if *n == name => Some(*value),
        _ => None,
    })
}

/// The value of the float setting with that name
pub fn float_setting(settings: &[Setting], name: &str) -> Option<f32> {
    settings.iter().find_map(|s| match s {
        Setting::Float { name: n, value, .. } if *n == name => Some(*value),
        _ => None,
    })
}

/// Whether the shader's output is random from frame to frame, so that frames can be averaged together
pub fn accumulates(shader: &str) -> bool {
    shader == "path_tracing"
}

/// The settings available for the fragment shader with that name (see `export_all`)
pub fn settings_for(shader: &str) -> Vec<Setting> {
    let max_steps = |value| Setting::Int {
        name: "max_steps",
        value,
        range: (1, 2000),
    };
    let max_dist = Setting::Float {
        name: "max_dist",
        value: 30.0,
        range: (1.0, 200.0),
    };
    let max_reflection = |range_end| Setting::Int {
        name: "max_reflection",
        value: 10.min(range_end),
        range: (1, range_end),
    };
    let num_rays = |value, range_end| Setting::Int {
        name: "num_rays",
        value,
        range: (1, range_end),
    };

    // The ranges' ends match the *_CAP defines in pbr.glsl and pbr_lights.glsl
    let max_rays = Setting::Int {
        name: "max_rays",
        value: 16,
        range: (1, 40),
    };
    let ray_stack_size = Setting::Int {
        name: "ray_stack_size",
        value: 8,
        range: (1, 8),
    };

    match shader {
        "depth" => vec![max_steps(256), max_dist],
        "normal" => vec![max_steps(30), max_dist],
        // The ranges' ends match the *_CAP defines in pbr.glsl
        "pbr" => vec![
            max_steps(1000),
            max_dist,
            max_reflection(20),
            max_rays,
            ray_stack_size,
            Setting::Vec3 {
                name: "light_direction",
                value: [0.5, 0.75, -0.4],
                range: (-1.0, 1.0),
            },
            Setting::Color {
                name: "light_color",
                value: [1.0, 0.93, 0.83],
            },
            Setting::Float {
                name: "light_intensity",
                value: 3.0,
                range: (0.0, 20.0),
            },
        ],
        "pbr_lights" => vec![
            max_steps(1000),
            max_dist,
            max_reflection(20), // the max is also set in the shader as a constant
            max_rays,
            ray_stack_size,
            Setting::Float {
                name: "light_power",
                value: 25.0,
                range: (0.0, 200.0),
            },
            Setting::Float {
                name: "shadow_softness",
                value: 8.0,
                range: (1.0, 64.0),
            },
            // Hours: the sun rises at 6, peaks at 12 and sets at 18
            Setting::Float {
                name: "time_of_day",
                value: 10.0,
                range: (0.0, 24.0),
            },
            Setting::Float {
                name: "sun_intensity",
                value: 3.0,
                range: (0.0, 20.0),
            },
        ],
        "path_tracing" => vec![
            max_steps(100),
            max_dist,
            max_reflection(50),
            num_rays(1, 128),
            // The number of passes of the denoiser (0 turns it off), each one reaching twice as far as the previous
            Setting::Int {
                name: "denoise_passes",
                value: 5,
                range: (0, 8),
            },
            // Scales how different the colors can be and still be blurred together
            Setting::Float {
                name: "denoise_strength",
                value: 4.0,
                range: (0.0, 10.0),
            },
            Setting::Float {
                name: "light_power",
                value: 1.0,
                range: (0.0, 200.0),
            },
            // Hours: the sun rises at 6, peaks at 12 and sets at 18
            Setting::Float {
                name: "time_of_day",
                value: 10.0,
                range: (0.0, 24.0),
            },
            Setting::Float {
                name: "sun_intensity",
                value: 3.0,
                range: (0.0, 20.0),
            },
        ],
        _ => vec![],
    }
}

/// Chains the settings' uniforms after another set of uniforms
pub struct WithSettings<'s, U> {
    pub base: U,
    pub settings: &'s [Setting],
    /// The precomputed SDF of the scene (the `sdf_grid` uniform), when there is one
    pub grid: Option<&'s crate::precompute::sdf_grid::SdfGrid>,
    /// The first hit of the camera rays (the `primary_cache` uniform), when the shader can read it
    pub primary: Option<&'s glium::texture::UnsignedTexture2d>,
}

impl<U: Uniforms> Uniforms for WithSettings<'_, U> {
    // this is for glium
    fn visit_values<'a, F: FnMut(&str, UniformValue<'a>)>(&'a self, mut f: F) {
        self.base.visit_values(&mut f);
        f("use_primary_cache", UniformValue::SignedInt(self.primary.is_some() as i32));
        if let Some(primary) = self.primary {
            let sampler = glium::uniforms::SamplerBehavior {
                minify_filter: glium::uniforms::MinifySamplerFilter::Nearest,
                magnify_filter: glium::uniforms::MagnifySamplerFilter::Nearest,
                ..Default::default()
            };
            f("primary_cache", UniformValue::UnsignedTexture2d(primary, Some(sampler)));
        }
        for setting in self.settings {
            f(setting.name(), setting.uniform());
        }
        if let Some(grid) = self.grid {
            // Linear, so that the values between the texels are interpolated
            let sampler = glium::uniforms::SamplerBehavior {
                minify_filter: glium::uniforms::MinifySamplerFilter::Linear,
                magnify_filter: glium::uniforms::MagnifySamplerFilter::Linear,
                wrap_function: (
                    glium::uniforms::SamplerWrapFunction::Clamp,
                    glium::uniforms::SamplerWrapFunction::Clamp,
                    glium::uniforms::SamplerWrapFunction::Clamp,
                ),
                ..Default::default()
            };
            f("sdf_grid", UniformValue::Texture3d(&grid.texture, Some(sampler)));
            if let Some(cells) = &grid.cells {
                // Integers cannot be interpolated
                let sampler = glium::uniforms::SamplerBehavior {
                    minify_filter: glium::uniforms::MinifySamplerFilter::Nearest,
                    magnify_filter: glium::uniforms::MagnifySamplerFilter::Nearest,
                    ..sampler
                };
                f("sdf_cells", UniformValue::UnsignedTexture3d(cells, Some(sampler)));
            }
        }
    }
}

/// Applies `NAME=VALUE` overrides to every shader that has a setting with that name.
/// Fails if a name matches no setting of any shader, or a value is invalid.
pub fn apply_overrides<'a>(
    all_settings: impl Iterator<Item = &'a mut Vec<Setting>>,
    overrides: &[(String, String)],
) -> Result<()> {
    let mut all: Vec<_> = all_settings.collect();
    for (name, text) in overrides {
        let mut found = false;
        for setting in all
            .iter_mut()
            .flat_map(|s| s.iter_mut())
            .filter(|s| s.name() == name)
        {
            setting
                .set_from_str(text)
                .with_context(|| format!("invalid value for setting {name}"))?;
            found = true;
        }
        if !found {
            let mut names: Vec<_> = all
                .iter()
                .flat_map(|s| s.iter().map(Setting::name))
                .collect();
            names.sort();
            names.dedup();
            bail!("unknown setting {name:?}, available: {names:?}");
        }
    }
    Ok(())
}
