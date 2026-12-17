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
    if (castRay(ro, rd, false, max_steps, col)) {{
        return col.surfaceNormal;
    }}
    // White when the ray left the scene, black when it ran out of steps
    return col.travelled >= max_dist ? vec3(1.0) : vec3(0.0);
}}

void main() {{
    color = vec4(raymarch(camera_position, cameraRayDirection(gl_FragCoord.xy)) / 2 + vec3(0.5), 1.0);
}}
