//! Finds the bounding box of every object of the scene on the GPU, with a compute shader
//! (`shaders/bounds.glsl`). The boxes are used by the ray marching to skip the objects that are far away.

use anyhow::{Context, Result, bail};
use glium::{
    buffer::{Buffer, BufferMode, BufferType},
    glutin::surface::WindowSurface,
    program::ComputeShader,
};

/// Number of cells of the search grid along each axis, a multiple of 4 (the size of a work group)
pub const CELLS: u32 = 64;
/// Objects are searched in the cube from `-SEARCH_RADIUS` to `SEARCH_RADIUS` on every axis.
/// A side of the box that reaches the border is considered infinite (like the one of a floor).
const SEARCH_RADIUS: f32 = 100.0;
/// Each pass searches inside of the box found by the previous one, which makes the box tighter
const PASSES: usize = 4;
/// When one side of an axis is infinite, the next pass looks at this many cells (of the previous pass) near the other one
const OPEN_SIDE_CELLS: f32 = 8.0;

/// An axis aligned box. A side that is infinite (`f32::INFINITY`, or its opposite) is not bounded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    /// The glsl for the two corners, with a big value for the infinite sides
    pub fn glsl_corners(&self) -> (String, String) {
        let vec3 = |v: [f32; 3]| {
            let c = |x: f32| format!("{:?}", x.clamp(-1e30, 1e30));
            format!("vec3({}, {}, {})", c(v[0]), c(v[1]), c(v[2]))
        };
        (vec3(self.min), vec3(self.max))
    }

    /// Whether every side of the box is finite
    pub fn is_finite(&self) -> bool {
        (0..3).all(|i| self.min[i].is_finite() && self.max[i].is_finite())
    }

    /// Whether at least one side of the box is not infinite
    pub fn is_bounded(&self) -> bool {
        (0..3).any(|i| self.min[i].is_finite() || self.max[i].is_finite())
    }
}

/// What is known about the box of an object between two passes
struct Search {
    lo: [f32; 3],
    hi: [f32; 3],
    /// The sides that reached the border of the first search: they are infinite and don't move anymore
    open_lo: [bool; 3],
    open_hi: [bool; 3],
    /// No surface was found in the domain
    lost: bool,
}

/// The bounding box of each of the `count` objects that the compute shader `source` (see
/// `TestFragmentBuilder::bounds_shader`) knows, in order. `None` when an object has no known bound:
/// it is infinite, or not found in the search area.
pub fn compute_bounds(
    display: &glium::backend::glutin::Display<WindowSurface>,
    source: &str,
    count: usize,
) -> Result<Vec<Option<Aabb>>> {
    if count == 0 {
        return Ok(Vec::new());
    }
    if !ComputeShader::is_supported(display) {
        bail!("compute shaders are not supported");
    }
    let program = ComputeShader::from_source(display, source)
        .context("could not compile the bounds compute shader")?;

    let mut searches: Vec<Search> = (0..count)
        .map(|_| Search {
            lo: [-SEARCH_RADIUS; 3],
            hi: [SEARCH_RADIUS; 3],
            open_lo: [false; 3],
            open_hi: [false; 3],
            lost: false,
        })
        .collect();

    for pass in 0..PASSES {
        // The domains are what the shader reads, the results start empty
        let mut domains: Vec<[f32; 4]> = Vec::with_capacity(2 * count);
        for search in &searches {
            domains.push([search.lo[0], search.lo[1], search.lo[2], 0.0]);
            domains.push([search.hi[0], search.hi[1], search.hi[2], 0.0]);
        }
        let mut empty: Vec<[i32; 4]> = Vec::with_capacity(2 * count);
        for _ in 0..count {
            empty.push([CELLS as i32; 4]);
            empty.push([-1; 4]);
        }
        let domains = Buffer::new(
            display,
            &domains[..],
            BufferType::ShaderStorageBuffer,
            BufferMode::Default,
        )
        .context("could not create the domains buffer")?;
        let results = Buffer::new(
            display,
            &empty[..],
            BufferType::ShaderStorageBuffer,
            BufferMode::Default,
        )
        .context("could not create the results buffer")?;

        for object in 0..count {
            program.execute(
                uniform! { Domains: &domains, Results: &results, first_object: object as i32 },
                CELLS / 4,
                CELLS / 4,
                CELLS / 4,
            );
            // One at a time, so that no dispatch is long enough to be killed by the GPU watchdog
            display.finish();
        }

        let found = results.read().context("could not read the bounds")?;
        for (i, search) in searches.iter_mut().enumerate() {
            let (min, max) = (found[2 * i], found[2 * i + 1]);
            if search.lost || (0..3).any(|a| min[a] > max[a]) {
                search.lost = true;
                continue;
            }
            for a in 0..3 {
                let cell = (search.hi[a] - search.lo[a]) / CELLS as f32;
                if pass == 0 {
                    search.open_lo[a] = min[a] == 0;
                    search.open_hi[a] = max[a] == CELLS as i32 - 1;
                }
                // The surface can be a bit outside of the cells that were marked, so a margin is added.
                // The sides that are infinite keep the whole domain.
                let margin = cell * 1.75;
                let lo = search.lo[a] + min[a] as f32 * cell - margin;
                let hi = search.lo[a] + (max[a] + 1) as f32 * cell + margin;
                // Where there is an infinite side, the domain only covers the end of the finite one,
                // otherwise the cells would stay as big as the first ones
                match (search.open_lo[a], search.open_hi[a]) {
                    (false, false) => (search.lo[a], search.hi[a]) = (lo, hi),
                    (true, false) => (search.lo[a], search.hi[a]) = (hi - OPEN_SIDE_CELLS * cell, hi),
                    (false, true) => (search.lo[a], search.hi[a]) = (lo, lo + OPEN_SIDE_CELLS * cell),
                    (true, true) => {}
                }
            }
        }
    }

    Ok(searches
        .into_iter()
        .map(|search| {
            if search.lost {
                return None;
            }
            let side = |open: bool, value: f32, infinity: f32| if open { infinity } else { value };
            let aabb = Aabb {
                min: std::array::from_fn(|a| side(search.open_lo[a], search.lo[a], f32::NEG_INFINITY)),
                max: std::array::from_fn(|a| side(search.open_hi[a], search.hi[a], f32::INFINITY)),
            };
            aabb.is_bounded().then_some(aabb)
        })
        .collect())
}
