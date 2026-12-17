//! Samples the distance function of the whole scene on a grid, on the GPU, with a compute shader
//! (`shaders/sdf_grid.glsl`), and keeps it in a 3D texture. Far from the objects the ray marching reads the
//! texture instead of evaluating every object, see `GridInfo::glsl`.

use anyhow::{Context, Result, bail};
use glium::{
    glutin::surface::WindowSurface,
    program::ComputeShader,
    texture::{MipmapsOption, Texture3d, UncompressedFloatFormat},
    uniforms::{ImageUnitAccess, ImageUnitFormat},
};

use crate::precompute::bounds::Aabb;

/// Number of cells along the longest axis of the grid
const LONG_AXIS_CELLS: u32 = 128;
/// The grid is a bit bigger than the objects, as a fraction of its longest side, on every side
const PADDING: f32 = 0.05;
/// Size of a work group along each axis
const GROUP: u32 = 4;
/// Layers of the grid computed by each dispatch, so that none is long enough to be killed by the GPU watchdog
const SLAB: u32 = 16;

/// Where the grid is, and what is known around it
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridInfo {
    /// The corner with the lowest coordinates
    pub lo: [f32; 3],
    /// Size of the (cubic) cells
    pub cell: f32,
    /// Number of cells along each axis
    pub dims: [u32; 3],
    /// Every object is inside of the grid, so the distance outside of it is at least the one to the grid
    pub outside_is_empty: bool,
}

impl GridInfo {
    /// The grid around the objects whose box is known and finite, `None` when there is none.
    /// `boxes` has the box of every object of the scene (`None` when it is unknown).
    pub fn around(boxes: &[Option<Aabb>]) -> Option<Self> {
        let finite: Vec<&Aabb> = boxes.iter().flatten().filter(|b| b.is_finite()).collect();
        let first = finite.first()?;
        let (mut lo, mut hi) = (first.min, first.max);
        for b in &finite {
            for a in 0..3 {
                lo[a] = lo[a].min(b.min[a]);
                hi[a] = hi[a].max(b.max[a]);
            }
        }
        let longest = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f32::max);
        if !(longest > 0.0) {
            return None;
        }
        let padding = longest * PADDING;
        let lo = lo.map(|x| x - padding);
        let hi = hi.map(|x| x + padding);
        let cell = (longest + 2.0 * padding) / LONG_AXIS_CELLS as f32;
        let dims = std::array::from_fn(|a| (((hi[a] - lo[a]) / cell).ceil() as u32).max(1));
        Some(Self {
            lo,
            cell,
            dims,
            outside_is_empty: finite.len() == boxes.len(),
        })
    }

    /// The corner with the highest coordinates
    pub fn hi(&self) -> [f32; 3] {
        std::array::from_fn(|a| self.lo[a] + self.dims[a] as f32 * self.cell)
    }

    /// The glsl that gives `sdfGridBound(p)`, a lower bound of the distance to the scene (that can be
    /// negative or zero when the grid does not tell more than that), to go where `sdf_grid_definition` is
    /// in `shaders/raymarch.glsl`. Without a grid it is always 0 and the compiler removes it.
    pub fn glsl(grid: Option<&Self>) -> String {
        let Some(grid) = grid else {
            return "const float SDF_GRID_USE_ABOVE = 0.0;\nfloat sdfGridBound(vec3 p) { return 0.0; }".to_string();
        };
        let vec3 = |v: [f32; 3]| format!("vec3({:?}, {:?}, {:?})", v[0], v[1], v[2]);
        // The texture is interpolated linearly between the centers of its texels. The distance is 1-Lipschitz, so
        // the interpolation is at most 0.87 cells away from it: a full cell is removed to stay under the real
        // distance (also with the imprecise weights of the hardware).
        // Under SDF_GRID_USE_ABOVE the objects are evaluated, so that the ray gets to the surface at its pace.
        format!(
            "uniform sampler3D sdf_grid;
const vec3 SDF_GRID_LO = {lo};
const vec3 SDF_GRID_HI = {hi};
const float SDF_GRID_CELL = {cell:?};
const float SDF_GRID_USE_ABOVE = {use_above:?};

float sdfGridBound(vec3 p) {{
    vec3 q = (p - SDF_GRID_LO) / (SDF_GRID_HI - SDF_GRID_LO);
    if (any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) {{
        return {outside};
    }}
    return textureLod(sdf_grid, q, 0.0).r - SDF_GRID_CELL;
}}",
            lo = vec3(grid.lo),
            hi = vec3(grid.hi()),
            cell = grid.cell,
            use_above = 0.5 * grid.cell,
            outside = if grid.outside_is_empty {
                "boxDistance(p, SDF_GRID_LO, SDF_GRID_HI)"
            } else {
                "0.0"
            },
        )
    }
}

/// The distance of the scene on the grid, on the GPU
pub struct SdfGrid {
    pub texture: Texture3d,
    pub info: GridInfo,
}

/// Samples the scene on the grid `info` with the compute shader `source`
/// (see `TestFragmentBuilder::sdf_grid_shader`)
pub fn compute_sdf_grid(
    display: &glium::backend::glutin::Display<WindowSurface>,
    source: &str,
    info: GridInfo,
) -> Result<SdfGrid> {
    if !ComputeShader::is_supported(display) {
        bail!("compute shaders are not supported");
    }
    let program = ComputeShader::from_source(display, source)
        .context("could not compile the SDF grid compute shader")?;
    let [width, height, depth] = info.dims;
    let texture = Texture3d::empty_with_format(
        display,
        UncompressedFloatFormat::F32,
        MipmapsOption::NoMipmap,
        width,
        height,
        depth,
    )
    .context("could not create the SDF grid texture")?;

    for z_offset in (0..depth).step_by(SLAB as usize) {
        let image = texture
            .image_unit(ImageUnitFormat::R32F)
            .context("the SDF grid texture cannot be written by a shader")?
            .set_access(ImageUnitAccess::Write);
        program.execute(
            uniform! {
                sdf_out: image,
                grid_lo: info.lo,
                grid_cell: info.cell,
                z_offset: z_offset as i32,
            },
            width.div_ceil(GROUP),
            height.div_ceil(GROUP),
            SLAB / GROUP,
        );
        display.finish();
    }
    Ok(SdfGrid { texture, info })
}
