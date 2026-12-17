#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================


// Ray marching, scene and camera rays shared by all the shaders
{raycast_definition}
#define MAX_REFLECTION 10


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





//const Material MATERIAL_LIST[...] = ...
{material_list_definition};





// ----------------------------------------------------------------------------

vec3 raymarch(vec3 ro, vec3 rd) {{
    CollisionInfo col;
    bool hit = castRay(ro, rd, false, max_steps, col);
    float steps = float(col.steps) / float(max_steps);
    if (hit) {{
        return vec3(0.0, 1.0 - (col.travelled / float(max_dist)), steps);
    }}
    return vec3(0.0, 0.0, steps);
}}

void main() {{
    color = vec4(raymarch(camera_position, cameraRayDirection(gl_FragCoord.xy)), 1.0);
}}
