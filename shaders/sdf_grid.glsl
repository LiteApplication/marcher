#version 460

// =========================================================================
// Compute shader that samples the distance function of the whole scene on a regular grid, before the first
// frame. The values go to a 3D texture that the ray marching reads (see sdf_grid_definition in
// shaders/raymarch.glsl) to take big steps far from the objects without evaluating any of them.
//
// This file is a template that will get filled in at runtime (by TestFragmentBuilder::sdf_grid_shader)
// It is included at compile time so do not forget to recompile if you modify it.
// It requires double curly brackets for templates reasons.
//
// Dispatch: (ceil(width / 4), ceil(height / 4), slab / 4) several times, with z_offset going through the
// depth by steps of slab (one big dispatch can be killed by the GPU watchdog)
// =========================================================================

layout(local_size_x = 4, local_size_y = 4, local_size_z = 4) in;

layout(r32f, binding = 0) uniform writeonly image3D sdf_out;

// The corner of the grid with the lowest coordinates, and the size of its (cubic) cells
uniform vec3 grid_lo;
uniform float grid_cell;
uniform int z_offset;

const float PI = 3.14159265359;

// The distance function of every object
{object_sdf_definitions}

float sceneDistance(vec3 ray) {{
    return {scene_exact_sdf};
}}

void main() {{
    ivec3 cell = ivec3(gl_GlobalInvocationID) + ivec3(0, 0, z_offset);
    if (any(greaterThanEqual(cell, imageSize(sdf_out)))) {{
        return;
    }}
    // The texel centers are at the middle of the cells, which is where the texture is sampled
    vec3 p = grid_lo + (vec3(cell) + 0.5) * grid_cell;
    imageStore(sdf_out, cell, vec4(sceneDistance(p)));
}}
