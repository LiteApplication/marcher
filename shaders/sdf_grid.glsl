#version 460

// =========================================================================
// Compute shader that samples the distance function of the scene on a regular grid, before the first frame.
// For each cell it stores the distance from the center to the closest object (in a 3D texture that the ray
// marching reads, see shaders/sdf_grid_lookup.glsl) and the mask of the objects that can be the closest
// somewhere in the cell, so that only those are evaluated when close to the objects.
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

// How many 32 bit words the mask of the candidate objects of a cell takes (1 or 4)
#define MASK_COMPONENTS {mask_components}
#if MASK_COMPONENTS == 1
layout(r32ui, binding = 1) uniform writeonly uimage3D cells_out;
#else
layout(rgba32ui, binding = 1) uniform writeonly uimage3D cells_out;
#endif

const int OBJECT_COUNT = {object_count};

// The corner of the grid with the lowest coordinates, and the size of its (cubic) cells
uniform vec3 grid_lo;
uniform float grid_cell;
uniform int z_offset;

const float PI = 3.14159265359;

// The distance function of every object
{object_sdf_definitions}

// The distance to the object with that index
float objectDistance(int object, vec3 ray) {{
    switch (object) {{
{object_distance_cases}
    }}
    return 1.0e30;
}}

void main() {{
    ivec3 cell = ivec3(gl_GlobalInvocationID) + ivec3(0, 0, z_offset);
    if (any(greaterThanEqual(cell, imageSize(sdf_out)))) {{
        return;
    }}
    // The texel centers are at the middle of the cells, which is where the texture is sampled
    vec3 p = grid_lo + (vec3(cell) + 0.5) * grid_cell;

    float d[OBJECT_COUNT];
    float closest = 1.0e30;
    for (int i = 0; i < OBJECT_COUNT; i++) {{
        d[i] = objectDistance(i, p);
        closest = min(closest, d[i]);
    }}
    imageStore(sdf_out, cell, vec4(closest));

    // An object can only be the closest one somewhere in this cell if it is not further than the closest one
    // plus twice the distance from the center to the corner (both distances change by at most that much
    // inside of the cell, the SDFs never changing faster than the distance they move).
    float limit = closest + 2.0 * 0.8660254 * grid_cell + 1.0e-3 * grid_cell;
    uvec4 mask = uvec4(0u);
    for (int i = 0; i < OBJECT_COUNT; i++) {{
        if (d[i] <= limit) {{
            mask[i >> 5] |= 1u << uint(i & 31);
        }}
    }}
    imageStore(cells_out, cell, mask);
}}
