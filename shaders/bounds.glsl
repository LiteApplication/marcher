#version 460

// =========================================================================
// Compute shader that finds the bounding box of every object of the scene, before the first frame.
// Each invocation looks at one cell of a grid that covers the area where the object is searched
// (the "domain"), and records the cells that the surface can go through.
// Run several times: each pass searches in the box found by the previous one, so the boxes get tighter.
//
// This file is a template that will get filled in at runtime (by TestFragmentBuilder::bounds_shader)
// It is included at compile time so do not forget to recompile if you modify it.
// It requires double curly brackets for templates reasons.
//
// Dispatch: (CELLS / 4, CELLS / 4, CELLS / 4), once per object (one big dispatch for all of them can be
// killed by the GPU watchdog), with first_object set to the index of the object
// =========================================================================

layout(local_size_x = 4, local_size_y = 4, local_size_z = 4) in;

// The number of cells of the grid along each axis
const int CELLS = {cells};

uniform int first_object;

// Per object, two entries: the lower corner and the upper corner of its domain (xyz)
layout(std430) readonly buffer Domains {{
    vec4 domains[];
}};

// Per object, two entries: the smallest and the biggest cell (xyz) that the surface goes through.
// Initialized by the CPU to CELLS and -1, so an object that was not found is left with min > max
layout(std430) buffer Results {{
    ivec4 results[];
}};

const float PI = 3.14159265359;


// The distance function of every object
{object_sdf_definitions}

float objectDistance(int object, vec3 p) {{
    vec3 ray = p;
    switch (object) {{
{object_distance_cases}
    }}
    return 1.0e30;
}}

void main() {{
    int object = first_object + int(gl_GlobalInvocationID.z) / CELLS;
    ivec3 cell = ivec3(gl_GlobalInvocationID.xy, int(gl_GlobalInvocationID.z) % CELLS);

    vec3 lo = domains[2 * object].xyz;
    vec3 hi = domains[2 * object + 1].xyz;
    vec3 size = (hi - lo) / float(CELLS);
    vec3 center = lo + (vec3(cell) + 0.5) * size;

    // The surface goes through the cell if the center is closer to it than the corner of the cell is
    // from the center (the SDF never overestimates). Inside of the object counts too.
    if (objectDistance(object, center) <= 0.5 * length(size)) {{
        atomicMin(results[2 * object].x, cell.x);
        atomicMin(results[2 * object].y, cell.y);
        atomicMin(results[2 * object].z, cell.z);
        atomicMax(results[2 * object + 1].x, cell.x);
        atomicMax(results[2 * object + 1].y, cell.y);
        atomicMax(results[2 * object + 1].z, cell.z);
    }}
}}
