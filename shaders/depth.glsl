#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================

#define SURF_DIST (1.0/256.0)
#define SURF_DIST_TOLERENCE 1.01
#define MAX_REFLECTION 10
#define NORMAL_CALCULATION_VECTOR vec2(0.001, 0.0)

// The collisions that can happen
{object_collision_id_definition}

uniform int max_steps;
uniform float max_dist;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;
uniform uint seed_time;

out vec4 color;

struct Material {{
    vec3  albedo;
    float metallic;
    float roughness;
    float ior;
    vec3  emission;
    // 0.0 is opaque, 1.0 lets the light through (refracted according to ior)
    float transmission;
}};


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
}};

const float PI = 3.14159265359;



//const Material MATERIAL_LIST[...] = ...
{material_list_definition};


vec3 rotateVector(vec3 vec) {{
    return camera_rotation_mat * vec;
}}

float smoothMerge(float shapeA, float shapeB, float k) {{
    float h = clamp(0.5 + 0.5 * (shapeB - shapeA) / k, 0.0, 1.0);
    return mix(shapeB, shapeA, h) - k * h * (1.0 - h);
}}

vec3 reflectVector(vec3 Ri, vec3 Normal) {{
    return Ri - 2.0 * dot(Ri, Normal) * Normal;
}}

uint rngState = 0;
uint pcgHash(uint inputVal) {{
    uint state = inputVal * 747796405u + 2891336453u;
    uint word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}}

float randomFloat() {{
    rngState = pcgHash(rngState);
    return float(rngState) / 4294967295.0;
}}

vec3 cosineWeightedSample(vec3 N) {{
    float u1 = randomFloat();
    float u2 = randomFloat();

    float r = sqrt(u1);
    float theta = 2.0 * PI * u2;

    float x = r * cos(theta);
    float y = r * sin(theta);
    float z = sqrt(max(0.0, 1.0 - u1));

    vec3 up = abs(N.z) < 0.999 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up, N));
    vec3 bitangent = cross(N, tangent);

    return normalize(tangent * x + bitangent * y + N * z);
}}

// A distance function per object
{scene_objects_function_definition}

CollisionInfo getCollision(vec3 ray, vec3 rd) {{
    CollisionInfo collisionInfo;

    // Default values if we miss everything
    collisionInfo.hit = false;
    collisionInfo.materialId = 0u;
    collisionInfo.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collisionInfo.hitPoint = ray;
    collisionInfo.viewDir = -rd;

    {collision_checks}

    return collisionInfo;
}}

// SDF
float sdf_scene(vec3 ray) {{
    return {scene_unified_sdf};
}}

// ----------------------------------------------------------------------------

vec3 raymarch(vec3 ro, vec3 rd) {{
    float total_dist = 0.0;
int step = 0;
    for (; step < max_steps; step++) {{
        vec3 p = ro + rd * total_dist;
        float dist = sdf_scene(p);

        if (dist <= SURF_DIST) {{
            return vec3(0.0, 1.0 - (total_dist / float(max_dist)), float(step) / float(max_steps));
        }}

        total_dist += dist;

        if (total_dist >= max_dist) {{
            break;
        }}
    }}

    return vec3(0.0, 0.0,  float(step) / float(max_steps));
}}

void main() {{
    uvec2 pixelCoord = uvec2(gl_FragCoord.xy);
    vec2 uv = ((gl_FragCoord.xy) - 0.5 * screen_size) / screen_size.y;
    vec3 ray_origin = camera_position;
    vec3 fragment_direction = normalize(vec3(uv.x, uv.y, -1.0));
    vec3 ray_direction = rotateVector(fragment_direction);
    color =  vec4(raymarch(ray_origin, ray_direction), 1.0);
}}
