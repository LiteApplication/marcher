// =========================================================================
// Raycasting shared by every fragment shader: the scene (objects, SDF, normals), the
// camera rays and the ray marching. The shaders only decide what to do with the hits,
// so improving the marching here improves all of them.
//
// This file is a template that will get filled in at runtime (by
// TestFragmentBuilder::raycast_definition) and then pasted in the shaders, where
// the raycast_definition placeholder is. It is included at compile time so do not forget to
// recompile if you modify it. It requires double curly brackets for templates reasons.
// =========================================================================

// The distance under which a ray is considered to have hit a surface
#define SURF_DIST (1.0/1024.0)
#define SURF_DIST_TOLERENCE ( 1.0 + (2.0 * SURF_DIST ))
// Over-relaxed sphere tracing: the rays step RELAXATION times the distance to the scene, which saves steps when
// the ray travels far from the surfaces. Where that stepped over a surface the ray goes back (see castRay).
// 1.0 is the classic sphere tracing.
#define RELAXATION 1.4
// How far a ray is moved out of the surface it just left, so it doesn't hit it again
#define NUDGE_AFTER_BOUNCE (SURF_DIST * 2)
// Same when the ray crosses the surface, it has to go further than a bounce would
#define NUDGE_AFTER_REFRACT (SURF_DIST * 4)

// The collisions that can happen
{object_collision_id_definition}

uniform int max_steps;
uniform float max_dist;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;

const float PI = 3.14159265359;

struct CollisionInfo {{
    // Index into the MATERIAL array
    uint materialId;
    // Vector perpendicular to the surface
    vec3 surfaceNormal;
    // Self explanatory
    vec3 hitPoint;
    // Vector pointing towards the camera / previous hit point
    vec3 viewDir;
    // Did this ray hit a target
    bool hit;
    // Set by castRay: how far the ray went from its origin, and how many steps it took
    float travelled;
    int steps;
}};

vec3 rotateVector(vec3 vec) {{
    return camera_rotation_mat * vec;
}}

// Direction of the camera ray going through a pixel, in the same coordinates as gl_FragCoord
// (which can be moved by less than a pixel to sample inside of it). Its origin is camera_position.
vec3 cameraRayDirection(vec2 pixel) {{
    vec2 uv = (pixel - 0.5 * screen_size) / screen_size.y;
    return rotateVector(normalize(vec3(uv.x, uv.y, -1.0)));
}}

// The distance from p to the box from lo to hi (0 inside). An infinite side is a very big value, which
// doesn't overflow here since only the positive parts are squared.
float boxDistance(vec3 p, vec3 lo, vec3 hi) {{
    return length(max(max(lo - p, p - hi), 0.0));
}}

// A distance function per object, then the ones that skip it when it is far from its bounding box (see
// Scene::bounded_functions) and the ones that skip a group of objects
{scene_objects_function_definition}

// The distance to the object with that index
float objectDistance(int object, vec3 ray) {{
    switch (object) {{
{object_distance_cases}
    }}
    return 1.0e30;
}}

// The scene sampled on a grid before the first frame (see precompute/sdf_grid.rs), when there is one
{sdf_grid_definition}

// A normal function per object
{normal_functions}

// The material and the normal of the closest object (the normal only when withNormal is set, it is not
// needed to know what a ray went through)
CollisionInfo getCollision(vec3 ray, vec3 rd, bool withNormal) {{
    CollisionInfo collisionInfo;

    // Default values if we miss everything
    collisionInfo.hit = false;
    collisionInfo.materialId = 0u;
    collisionInfo.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collisionInfo.hitPoint = ray;
    collisionInfo.viewDir = -rd;
    collisionInfo.travelled = 0.0;
    collisionInfo.steps = 0;

    {collision_checks}

    return collisionInfo;
}}

// SDF
float sdf_scene(vec3 ray) {{
    // Inside of the precomputed grid, the objects that cannot be the closest are skipped: the result is the same
    uvec4 candidates;
    if (sdfGridCandidates(ray, candidates)) {{
        return sdfEvalCandidates(ray, candidates);
    }}
    return {scene_unified_sdf};
}}

// Same as sdf_scene, but far from the bounding box of an object (see Scene::bounded_functions) the distance
// to the box is given instead of the one of the object. It is only a lower bound, so it is good to march
// with but not to measure how close a ray passes to something, like the soft shadows do.
float sdf_scene_bounded(vec3 ray) {{
    // Far from everything the precomputed grid gives a lower bound without evaluating any object
    float grid = sdfGridBound(ray);
    if (grid > SDF_GRID_USE_ABOVE) {{
        return grid;
    }}
    // Close to something, only the objects that can be the closest from here (precomputed per cell)
    uvec4 candidates;
    if (sdfGridCandidates(ray, candidates)) {{
        return sdfEvalCandidates(ray, candidates);
    }}
#if SDF_GRID && SDF_GRID_OUTSIDE_EMPTY
    // Outside of the grid, which is padded around the objects: nothing is closer than the grid (and a little more)
    return max(grid, SDF_GRID_CELL);
#else
    return {scene_bounded_sdf};
#endif
}}

// Marches from ro along rd (normalized) until a surface is hit, giving up after maxSteps steps or maxDistance.
// Inside of a transparent material the SDF is negative, so we march on its opposite. The normal of the
// collision always faces the ray, whichever side of the surface it comes from.
// On a miss, only collision.travelled and collision.steps are meaningful (travelled >= max_dist when the ray
// left the scene, otherwise it ran out of steps).
bool castRayLimited(vec3 ro, vec3 rd, bool inside, int maxSteps, float maxDistance, bool withNormal, out CollisionInfo collision) {{
    float total_dist = 0.0;
    // The distance of the previous step, and how far it went (more than that distance while relaxed)
    float prevDist = 0.0;
    float stepLength = 0.0;
    float omega = RELAXATION;
    int i = 0;
    for (; i < maxSteps; i++) {{
        vec3 p = ro + rd * total_dist;
        float dist = inside ? -sdf_scene_bounded(p) : sdf_scene_bounded(p);

        // The spheres of the two last points must overlap, or a surface could have been stepped over:
        // then go back and continue from the previous point, without relaxation from now on
        if (omega > 1.0 && dist + prevDist < stepLength) {{
            total_dist += prevDist - stepLength;
            omega = 1.0;
            prevDist = 0.0;
            stepLength = 0.0;
            continue;
        }}

        if (dist <= SURF_DIST) {{
            collision = getCollision(p, rd, withNormal);
            collision.hit = true;
            // Facing the ray: from inside of a transparent material its own surface is seen from the back, but
            // an opaque object it contains is seen from the front
            if (dot(collision.surfaceNormal, rd) > 0.0) {{
                collision.surfaceNormal = -collision.surfaceNormal;
            }}
            collision.travelled = total_dist;
            collision.steps = i;
            return true;
        }}

        prevDist = dist;
        stepLength = dist * omega;
        total_dist += stepLength;

        if (total_dist >= maxDistance) {{
            break;
        }}
    }}
    collision.hit = false;
    collision.materialId = 0u;
    collision.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collision.hitPoint = ro + rd * total_dist;
    collision.viewDir = -rd;
    collision.travelled = total_dist;
    collision.steps = i;
    return false;
}}

bool castRay(vec3 ro, vec3 rd, bool inside, int maxSteps, out CollisionInfo collision) {{
    return castRayLimited(ro, rd, inside, maxSteps, max_dist, true, collision);
}}

// Is there nothing between ro and the point at distance maxDist along rd (normalized)
bool unoccluded(vec3 ro, vec3 rd, float maxDist) {{
    float t = 0.0;
    float prevDist = 0.0;
    float stepLength = 0.0;
    float omega = RELAXATION;
    for (int i = 0; i < max_steps; i++) {{
        float dist = sdf_scene_bounded(ro + rd * t);
        // Went through something: go back and continue without relaxation (see castRay)
        if (omega > 1.0 && dist + prevDist < stepLength) {{
            t += prevDist - stepLength;
            omega = 1.0;
            prevDist = 0.0;
            stepLength = 0.0;
            continue;
        }}
        if (dist <= SURF_DIST) {{
            return false;
        }}
        prevDist = dist;
        stepLength = dist * omega;
        t += stepLength;
        if (t >= maxDist) {{
            return true;
        }}
    }}
    return false;
}}
