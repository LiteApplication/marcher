//! Samples the distance function of the scene on a grid, on the GPU, with a compute shader
//! (`shaders/sdf_grid.glsl`). For each cell it keeps the distance to the closest object, and the objects that
//! can be the closest inside of the cell, so the ray marching only evaluates those, see
//! `shaders/sdf_grid_lookup.glsl`.

use anyhow::{Context, Result, bail};
use glium::{
    glutin::surface::WindowSurface,
    program::ComputeShader,
    texture::{
        MipmapsOption, Texture3d, UncompressedFloatFormat, UncompressedUintFormat,
        UnsignedTexture3d,
    },
    uniforms::{ImageUnitAccess, ImageUnitFormat},
};

use crate::precompute::bounds::Aabb;

/// Number of cells along the longest axis of the grid
const LONG_AXIS_CELLS: u32 = 384;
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
    /// Size in 32 bit words of the mask of the objects that can be the closest in each cell, one bit per
    /// object: 1 or 4, or 0 when there are too many objects (more than 128) for it
    pub mask_components: u32,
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
            mask_components: match boxes.len() {
                0 => 0,
                1..=32 => 1,
                33..=128 => 4,
                _ => 0,
            },
        })
    }

    /// The corner with the highest coordinates
    pub fn hi(&self) -> [f32; 3] {
        std::array::from_fn(|a| self.lo[a] + self.dims[a] as f32 * self.cell)
    }

    /// The glsl that reads the grid (`shaders/sdf_grid_lookup.glsl`), to go where `sdf_grid_definition` is in
    /// `shaders/raymarch.glsl`. Without a grid it is a version that evaluates everything.
    pub fn glsl(grid: Option<&Self>) -> String {
        let vec3 = |v: [f32; 3]| format!("vec3({:?}, {:?}, {:?})", v[0], v[1], v[2]);
        let default = Self {
            lo: [0.0; 3],
            cell: 1.0,
            dims: [1; 3],
            outside_is_empty: false,
            mask_components: 0,
        };
        let present = grid.is_some();
        let grid = grid.unwrap_or(&default);
        format!(
            include_str!("../../shaders/sdf_grid_lookup.glsl"),
            grid_present = present as u32,
            mask_words = grid.mask_components,
            lo = vec3(grid.lo),
            hi = vec3(grid.hi()),
            cell = format!("{:?}", grid.cell),
            dims = format!(
                "ivec3({}, {}, {})",
                grid.dims[0], grid.dims[1], grid.dims[2]
            ),
            // Within this distance of the surfaces the grid is not used
            use_above = format!("{:?}", 0.5 * grid.cell),
            outside_is_empty = grid.outside_is_empty as u32,
        )
    }
}

/// The distance of the scene on the grid, on the GPU
pub struct SdfGrid {
    /// The distance from the center of each cell to the closest object
    pub texture: Texture3d,
    /// The mask of the objects that can be the closest in every cell, when `info.mask_components` is not 0
    pub cells: Option<UnsignedTexture3d>,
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
    let cells = match info.mask_components {
        0 => None,
        n => Some(
            UnsignedTexture3d::empty_with_format(
                display,
                if n == 1 {
                    UncompressedUintFormat::U32
                } else {
                    UncompressedUintFormat::U32U32U32U32
                },
                MipmapsOption::NoMipmap,
                width,
                height,
                depth,
            )
            .context("could not create the candidates texture")?,
        ),
    };
    let Some(cells_texture) = &cells else {
        bail!("too many objects for the SDF grid");
    };
    let mask_format = if info.mask_components == 1 {
        ImageUnitFormat::R32UI
    } else {
        ImageUnitFormat::RGBA32UI
    };

    for z_offset in (0..depth).step_by(SLAB as usize) {
        program.execute(
            uniform! {
                sdf_out: texture
                    .image_unit(ImageUnitFormat::R32F)
                    .context("the SDF grid texture cannot be written by a shader")?
                    .set_access(ImageUnitAccess::Write),
                cells_out: cells_texture
                    .image_unit(mask_format)
                    .context("the candidates texture cannot be written by a shader")?
                    .set_access(ImageUnitAccess::Write),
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
    Ok(SdfGrid {
        texture,
        cells,
        info,
    })
}
