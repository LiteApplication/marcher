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
    fn name(&self) -> &'static str {
        match self {
            Setting::Int { name, .. }
            | Setting::Float { name, .. }
            | Setting::Vec3 { name, .. }
            | Setting::Color { name, .. } => name,
        }
    }

    pub fn draw(&mut self, ui: &imgui::Ui) {
        let name = self.name();
        match self {
            Setting::Int { value, range, .. } => ui.slider(name, range.0, range.1, value),
            Setting::Float { value, range, .. } => ui.slider(name, range.0, range.1, value),
            Setting::Vec3 { value, range, .. } => {
                ui.slider_config(name, range.0, range.1).build_array(value)
            }
            Setting::Color { value, .. } => ui.color_edit3(name, value),
        };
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
            num_rays(2, 128),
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
}

impl<U: Uniforms> Uniforms for WithSettings<'_, U> {
    // this is for glium
    fn visit_values<'a, F: FnMut(&str, UniformValue<'a>)>(&'a self, mut f: F) {
        self.base.visit_values(&mut f);
        for setting in self.settings {
            f(setting.name(), setting.uniform());
        }
    }
}
