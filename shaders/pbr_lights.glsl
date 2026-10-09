#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================

#define SURF_DIST (1.0/1024.0)
#define SURF_DIST_TOLERENCE ( 1.0 + (2.0 * SURF_DIST ))
#define NUDGE_AFTER_BOUNCE (SURF_DIST * 2)
#define NORMAL_CALCULATION_VECTOR vec2(0.001, 0.0)

// The collisions that can happen
{object_collision_id_definition}

#define MAX_REFLECTION_CAP 20
// The array sizes must be known at compile time, so the matching uniforms are clamped to these
uniform int max_steps;
uniform float max_dist;
uniform int max_reflection;
// The emissive spheres of the scene, used as lights (NUM_LIGHTS and the LIGHT_* arrays)
{lights_definition}
uniform float shadow_softness;
// Scales the power of all the lights
uniform float light_power;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;

out vec4 color;

struct Material {{
    vec3  albedo;
    float metallic;
    float roughness;
    float ior;
    vec3  emission;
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

// Shamelessly yoinked from https://learnopengl.com/PBR/Lighting
// ----------------------------------------------------------------------------
float DistributionGGX(vec3 N, vec3 H, float roughness)
{{
    float a = roughness*roughness;
    float a2 = a*a;
    float NdotH = max(dot(N, H), 0.0);
    float NdotH2 = NdotH*NdotH;

    float nom   = a2;
    float denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;

    return nom / denom;
}}

float GeometrySchlickGGX(float NdotV, float roughness)
{{
    float r = (roughness + 1.0);
    float k = (r*r) / 8.0;

    float nom   = NdotV;
    float denom = NdotV * (1.0 - k) + k;

    return nom / denom;
}}

float GeometrySmith(vec3 N, vec3 V, vec3 L, float roughness)
{{
    float NdotV = max(dot(N, V), 0.0);
    float NdotL = max(dot(N, L), 0.0);
    float ggx2 = GeometrySchlickGGX(NdotV, roughness);
    float ggx1 = GeometrySchlickGGX(NdotL, roughness);

    return ggx1 * ggx2;
}}

vec3 fresnelSchlick(float cosTheta, vec3 F0)
{{
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}}

// Frankensteining pieces of the learnopengl code for my purposes
vec3 evaluateBRDF(Material mat,vec3 N,vec3 V, vec3 lightDir,vec3 lightRadiance, vec3 F0){{
    vec3 H = normalize(V + lightDir);
    float NdotL = dot(N, lightDir);

    if (NdotL <= 0.0) {{ // let's not calculate anything if the surface faces away from the light
        return vec3(0.0);
    }}


    float NDF = DistributionGGX(N, H, mat.roughness);
    float G   = GeometrySmith(N, V, lightDir, mat.roughness);
    vec3 F    = fresnelSchlick(clamp(dot(H, V), 0.0, 1.0), F0);

    vec3 numerator    = NDF * G * F;
    // TODO: try with min(0.0001)
    float denominator = 4.0 * max(dot(N, V), 0.0) * max(dot(N, lightDir), 0.0) + 0.0001; // + 0.0001 to prevent divide by zero
    vec3 specular = numerator / denominator;

    // kS is equal to Fresnel
    vec3 kS = F;
    // for energy conservation, the diffuse and specular light can't
    // be above 1.0 (unless the surface emits light); to preserve this
    // relationship the diffuse component (kD) should equal 1.0 - kS.
    // multiply kD by the inverse metalness such that only non-metals
    // have diffuse lighting, or a linear blend if partly metal (pure metals
    // have no diffuse light).
    vec3 kD = (vec3(1.0) - kS) * (1.0 - mat.metallic);

    vec3 diffuse = kD * mat.albedo / PI;

    return (diffuse + specular) * lightRadiance * NdotL;

}}
// ----------------------------------------------------------------------------




// Soft shadow from the SDF, returns 0 when fully shadowed and 1 when fully lit.
// The smaller the SDF gets relative to the distance travelled, the closer we are to an edge.
float softShadow(vec3 ro, vec3 rd, float maxT) {{
    float lit = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    for (int i = 0; i < 128 && t < maxT; i++) {{
        float h = sdf_scene(ro + rd * t);
        if (h <= SURF_DIST) {{
            return 0.0;
        }}
        lit = min(lit, shadow_softness * h / t);
        t += h;
    }}
    return clamp(lit, 0.0, 1.0);
}}

// Soft shadow for a light with a size, from https://iquilezles.org/articles/rmshadows/ ("inner penumbra" version).
// w is the size of the light as seen from the surface (radius / distance). The march also goes through occluders,
// which gives the inner part of the penumbra, and the result is remapped with a smoothstep from [-1, 1] to [0, 1].
float softShadowLarge(vec3 ro, vec3 rd, float maxT, float w) {{
    float res = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    for (int i = 0; i < 256 && t < maxT; i++) {{
        float h = sdf_scene(ro + rd * t);
        res = min(res, h / (w * t));
        t += clamp(h, 0.005, 0.5);
        if (res < -1.0) {{
            break;
        }}
    }}
    res = clamp(res, -1.0, 1.0);
    return 0.25 * (1.0 + res) * (1.0 + res) * (2.0 - res);
}}

// How far a shadow ray should go. The light is part of the SDF, so near its surface h/t gets tiny
// and would darken the penumbra with banding. Stopping when h/t is still >= 1/shadow_softness avoids that,
// at the cost of ignoring occluders in the last 1/shadow_softness of the way to the light.
float shadowMaxDist(float distToLight, float lightRadius) {{
    return distToLight - lightRadius - distToLight / shadow_softness;
}}

// Same as above for softShadowLarge: the light's own sphere would give h / (w * t) < 1 past this distance
float largeLightMaxDist(float distToLight, float lightRadius) {{
    return distToLight * (distToLight - lightRadius) / (distToLight + lightRadius);
}}

// Light of every point light reaching the surface, with inverse square falloff and shadows
vec3 directLighting(Material mat, CollisionInfo hit, vec3 F0) {{
    vec3 total = vec3(0.0);
    for (int l = 0; l < NUM_LIGHTS; l++) {{
        vec3 toLight = LIGHT_POSITIONS[l] - hit.hitPoint;
        float distToLight = length(toLight);
        vec3 lightDir = toLight / distToLight;
        if (dot(hit.surfaceNormal, lightDir) <= 0.0) {{
            continue;
        }}
        // The light is a sphere of radiance LIGHT_EMISSIONS, seen from afar its intensity is that radiance times its projected area
        float lightArea = PI * LIGHT_RADII[l] * LIGHT_RADII[l];
        vec3 radiance = LIGHT_EMISSIONS[l] * lightArea * light_power / (distToLight * distToLight);
        vec3 shadowOrigin = hit.hitPoint + hit.surfaceNormal * NUDGE_AFTER_BOUNCE;
        float visibility;
        if (LIGHT_RADII[l] > 0.0) {{
            visibility = softShadowLarge(shadowOrigin, lightDir, largeLightMaxDist(distToLight, LIGHT_RADII[l]), LIGHT_RADII[l] / distToLight);
        }} else {{
            visibility = softShadow(shadowOrigin, lightDir, shadowMaxDist(distToLight, LIGHT_RADII[l]));
        }}
        if (visibility > 0.0) {{
            total += visibility * evaluateBRDF(mat, hit.surfaceNormal, hit.viewDir, lightDir, radiance, F0);
        }}
    }}
    return total;
}}

vec3 calculateColor(CollisionInfo collision[MAX_REFLECTION_CAP], vec3 bgColor) {{
    vec3 finalColor = vec3(0.0);
    vec3 remaining = vec3(1.0);

    vec3 ambientRadiance = vec3(0.03);

    for (int i = 0; i < max_reflection; i++) {{
        // If this bounce missed everything, add the sky color multiplied
        // by the current light throughput, and terminate.
        if (!collision[i].hit) {{
            finalColor += remaining * bgColor;
            break;
        }}

        Material mat = MATERIAL_LIST[collision[i].materialId];
        vec3 N =collision[i].surfaceNormal;
        vec3 V =collision[i].viewDir;

        // 4% reflectance seems to be a common value for dielectric materials so we use that as base.
        //water is around 0.02,glass/plastic around 0.04, dense glass 0.05. If I end up really tweaking the values, maybe I'll use 0.2.
        //
        vec3 F0 = mix(vec3(0.04), mat.albedo, mat.metallic);
        vec3 direct = directLighting(mat, collision[i], F0);
        vec3 ambient = ambientRadiance * mat.albedo * (1.0 - mat.metallic);
        vec3 surfaceColor = direct + ambient + mat.emission;
        finalColor += remaining * surfaceColor;
        vec3 F = fresnelSchlick(max(dot(N, V), 0.0), F0);
        remaining *= mix(F, mat.albedo * F, mat.metallic) * (1.0 - mat.roughness);

        // If there is not enough light remaining for the ray we stop there
        if (dot(remaining, remaining) < 0.0001) {{
            break;
        }}
    }}

    return finalColor;
}}

vec3 raymarch(vec3 ro, vec3 rd) {{
    CollisionInfo collision[MAX_REFLECTION_CAP];

    for (int j = 0; j < max_reflection; j++) {{
        collision[j].hit = false;
    }}

    for (int reflection = 0; reflection < max_reflection; reflection++) {{
        bool hitThisBounce = false;
        float total_dist = 0.0;

        for (int i = 0; i < max_steps; i++) {{
            vec3 p = ro + rd * total_dist;
            float dist = sdf_scene(p);

            if (dist <= SURF_DIST) {{
                collision[reflection] = getCollision(p, rd);
                collision[reflection].hit = true;
                hitThisBounce = true;

                rd = reflect(rd, collision[reflection].surfaceNormal);
                ro = p + collision[reflection].surfaceNormal * NUDGE_AFTER_BOUNCE;
                break;
            }}

            total_dist += dist;

            if (total_dist >= max_dist) {{
                break;
            }}
        }}

        if (!hitThisBounce) {{
            break;
        }}
    }}

    return calculateColor(collision, vec3(0.21, 0.27, 0.31));
}}

void main() {{
    vec2 uv = (gl_FragCoord.xy - 0.5 * screen_size) / screen_size.y;

    vec3 ray_origin = camera_position;
    vec3 fragment_direction = normalize(vec3(uv.x, uv.y, -1.0));
    vec3 ray_direction = rotateVector(fragment_direction);

    color = vec4(raymarch(ray_origin, ray_direction), 1.0);
}}
