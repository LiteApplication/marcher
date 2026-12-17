// =========================================================================
// What the shaders read of the precomputed SDF grid (see precompute/sdf_grid.rs and shaders/sdf_grid.glsl):
//  - sdfGridBound: a lower bound of the distance to the scene, which is cheap to get far from the objects
//  - sdfGridCandidates, closestCandidate, sdfEvalCandidates: the objects that can be the closest to a point
//    (stored per cell), which are the only ones that are evaluated when close to the objects
//
// This file is a template that will get filled in at runtime (by GridInfo::glsl, which goes where
// sdf_grid_definition is in shaders/raymarch.glsl). It is included at compile time so do not forget to
// recompile if you modify it. It requires double curly brackets for templates reasons.
// It needs boxDistance and objectDistance (shaders/raymarch.glsl).
// =========================================================================

// Is there a grid, and how many 32 bit words the mask of the candidates takes
#define SDF_GRID {grid_present}
#define SDF_MASK_WORDS {mask_words}

#if SDF_GRID

uniform sampler3D sdf_grid;
uniform usampler3D sdf_cells;
const vec3 SDF_GRID_LO = {lo};
const vec3 SDF_GRID_HI = {hi};
const float SDF_GRID_CELL = {cell};
const ivec3 SDF_GRID_DIMS = {dims};
// Under this lower bound the objects are evaluated, so that the ray gets to the surface at its pace
const float SDF_GRID_USE_ABOVE = {use_above};
// Whether every object is inside of the grid, so the distance outside is at least the one to the grid
#define SDF_GRID_OUTSIDE_EMPTY {outside_is_empty}

// A lower bound of the distance to the scene (negative or 0 when the grid does not tell more than that).
// The texture is interpolated linearly between the centers of its texels. The distance is 1-Lipschitz, so the
// interpolation is at most 0.87 cells away from it: a full cell is removed to stay under the real distance
// (also with the imprecise weights of the hardware).
float sdfGridBound(vec3 p) {{
    vec3 q = (p - SDF_GRID_LO) / (SDF_GRID_HI - SDF_GRID_LO);
    if (any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) {{
#if SDF_GRID_OUTSIDE_EMPTY
        return boxDistance(p, SDF_GRID_LO, SDF_GRID_HI);
#else
        return 0.0;
#endif
    }}
    return textureLod(sdf_grid, q, 0.0).r - SDF_GRID_CELL;
}}

// The objects that can be the closest to p (one bit each, the object i is the bit i % 32 of the word i / 32),
// false outside of the grid
bool sdfGridCandidates(vec3 p, out uvec4 mask) {{
    vec3 q = (p - SDF_GRID_LO) / (SDF_GRID_HI - SDF_GRID_LO);
    if (any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) {{
        mask = uvec4(0u);
        return false;
    }}
    mask = texelFetch(sdf_cells, min(ivec3(q * vec3(SDF_GRID_DIMS)), SDF_GRID_DIMS - 1), 0);
    return true;
}}

#else

// Without the grid nothing is known, so the objects are all evaluated
const float SDF_GRID_USE_ABOVE = 0.0;

float sdfGridBound(vec3 p) {{
    return 0.0;
}}

bool sdfGridCandidates(vec3 p, out uvec4 mask) {{
    mask = uvec4(0u);
    return false;
}}

#endif

#if SDF_GRID && SDF_MASK_WORDS > 0

// The exact distance to the closest of the candidates, which is the one of the scene
float sdfEvalCandidates(vec3 ray, uvec4 mask) {{
    float d = 1.0e30;
    for (int word = 0; word < SDF_MASK_WORDS; word++) {{
        uint bits = mask[word];
        while (bits != 0u) {{
            int object = 32 * word + findLSB(bits);
            bits &= bits - 1u;
            d = min(d, objectDistance(object, ray));
        }}
    }}
    return d;
}}

// Same, and also gives the closest object. Ties go to the first object.
void closestCandidate(vec3 ray, uvec4 mask, out float bestDist, out int bestIndex) {{
    bestDist = 1.0e30;
    bestIndex = 0;
    for (int word = 0; word < SDF_MASK_WORDS; word++) {{
        uint bits = mask[word];
        while (bits != 0u) {{
            int object = 32 * word + findLSB(bits);
            bits &= bits - 1u;
            float d = objectDistance(object, ray);
            if (d < bestDist) {{
                bestDist = d;
                bestIndex = object;
            }}
        }}
    }}
}}

#else

float sdfEvalCandidates(vec3 ray, uvec4 mask) {{
    return 0.0;
}}

void closestCandidate(vec3 ray, uvec4 mask, out float bestDist, out int bestIndex) {{
    bestDist = 1.0e30;
    bestIndex = 0;
}}

#endif
