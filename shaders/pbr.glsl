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

#define NUM_RAYS_CAP 4
#define NUDGE_AFTER_REFRACT (SURF_DIST * 4)
// Reflections a ray can make inside of a transparent material before being dropped
#define MAX_INTERNAL_BOUNCES 2
// Rays carrying less light than this are dropped
#define MIN_RAY_WEIGHT 0.01
// Most rays waiting to be traced, and most rays traced for a pixel. The stack's size must be known at compile time, so the matching uniforms are clamped to these.
#define RAY_STACK_SIZE_CAP 8
#define MAX_RAYS_CAP 40
uniform int max_steps;
uniform float max_dist;
uniform int max_reflection;
// Limits for the rays that transparent surfaces split in two, clamped to the *_CAP defines
uniform int max_rays;
uniform int ray_stack_size;
uniform int num_rays;
uniform vec3 light_direction;
uniform vec3 light_color;
uniform float light_intensity;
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

// Normal of a random microfacet, the rougher the surface the further it can be from N.
// Used to scatter the rays going through or bouncing off rough glass.
vec3 roughNormal(vec3 N, float roughness, vec3 rd) {{
    float alpha = roughness * roughness;
    vec3 Nm = normalize(mix(N, cosineWeightedSample(N), alpha));
    // A microfacet facing away from the ray can't be hit
    return dot(rd, Nm) < 0.0 ? Nm : N;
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

// Reflectance of a dielectric at normal incidence, from its index of refraction (air being 1.0)
float iorToF0(float ior) {{
    float r = (ior - 1.0) / (ior + 1.0);
    return r * r;
}}

// Fresnel reflectance of an interface between air and a transparent material (Schlick approximation).
// N faces the ray, inside tells if the ray is currently travelling inside of the material.
// Also gives the refracted direction, the reflectance is 1.0 on total internal reflection.
float dielectricFresnel(vec3 rd, vec3 N, float ior, bool inside, out vec3 refractDir) {{
    float eta = inside ? ior : 1.0 / ior;
    refractDir = refract(rd, N, eta);
    if (dot(refractDir, refractDir) == 0.0) {{
        return 1.0;
    }}
    // Schlick is only valid with the angle on the less dense side
    float cosTheta = inside ? dot(refractDir, -N) : dot(-rd, N);
    float F0 = iorToF0(ior);
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}}

vec3 fresnelSchlick(float cosTheta, vec3 F0)
{{
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}}

// Frankensteining pieces of the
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




// A ray waiting to be traced, transparent surfaces split a ray in a reflected one and a refracted one
struct Ray {{
    vec3 origin;
    vec3 direction;
    // How much of the final color this ray is responsible for
    vec3 weight;
    // Is this ray travelling inside of a transparent material
    bool inside;
    // Number of surfaces that were hit before this ray
    int depth;
    // Number of reflections this ray made while inside of a transparent material
    int internalBounces;
}};

// Marches until a surface is hit. Inside of a transparent material the SDF is negative, so we march on its opposite.
bool marchRay(Ray ray, out CollisionInfo collision) {{
    float total_dist = 0.0;
    for (int i = 0; i < max_steps; i++) {{
        vec3 p = ray.origin + ray.direction * total_dist;
        float dist = ray.inside ? -sdf_scene(p) : sdf_scene(p);

        if (dist <= SURF_DIST) {{
            collision = getCollision(p, ray.direction);
            collision.hit = true;
            // Make the normal face the ray, whichever side of the surface it comes from
            if (ray.inside) {{
                collision.surfaceNormal = -collision.surfaceNormal;
            }}
            return true;
        }}

        total_dist += dist;

        if (total_dist >= max_dist) {{
            break;
        }}
    }}
    return false;
}}

vec3 raymarch(vec3 ro, vec3 rd) {{
    vec3 bgColor = vec3(0.21, 0.27, 0.31);
    vec3 finalColor = vec3(0.0);

    vec3 lightDir = normalize(light_direction);
    vec3 lightRadiance = light_color * light_intensity;
    vec3 ambientRadiance = vec3(0.03);

    Ray stack[RAY_STACK_SIZE_CAP];
    int stackLimit = min(ray_stack_size, RAY_STACK_SIZE_CAP);
    int stackSize = 0;
    stack[stackSize++] = Ray(ro, rd, vec3(1.0), false, 0, 0);

    for (int traced = 0; traced < min(max_rays, MAX_RAYS_CAP) && stackSize > 0; traced++) {{
        Ray ray = stack[--stackSize];
        CollisionInfo collision;

        // If this ray missed everything, add the sky color multiplied
        // by the light it carries, and move on to the next ray.
        if (!marchRay(ray, collision)) {{
            finalColor += ray.weight * bgColor;
            continue;
        }}

        Material mat = MATERIAL_LIST[collision.materialId];
        vec3 N = collision.surfaceNormal;
        vec3 V = collision.viewDir;
        float T = mat.transmission;

        // Dielectric reflectance at normal incidence comes from the index of refraction (about 4% for glass and plastic, 2% for water).
        vec3 F0 = mix(vec3(iorToF0(mat.ior)), mat.albedo, mat.metallic);
        vec3 direct = evaluateBRDF(mat, N, V, lightDir, lightRadiance, F0);
        vec3 ambient = ambientRadiance * mat.albedo * (1.0 - mat.metallic);
        // The part of the light that goes through the surface doesn't get scattered by it
        finalColor += ray.weight * ((1.0 - T) * (direct + ambient) + mat.emission);

        vec3 F = fresnelSchlick(max(dot(N, V), 0.0), F0);
        vec3 reflectWeight = mix(F, mat.albedo * F, mat.metallic) * (1.0 - mat.roughness);
        vec3 refractWeight = vec3(0.0);
        vec3 refractDir = vec3(0.0);
        vec3 reflectDir = reflect(ray.direction, N);
        if (T > 0.0) {{
            // Rough glass scatters the rays, using a random microfacet normal
            vec3 Nm = roughNormal(N, mat.roughness, ray.direction);
            float Fd = dielectricFresnel(ray.direction, Nm, mat.ior, ray.inside, refractDir);
            if (Fd < 1.0 && dot(refractDir, N) >= 0.0) {{
                // the microfacet sent it the wrong way
                Nm = N;
                Fd = dielectricFresnel(ray.direction, N, mat.ior, ray.inside, refractDir);
            }}
            reflectDir = reflect(ray.direction, Nm);
            if (dot(reflectDir, N) <= 0.0) {{
                reflectDir = reflect(ray.direction, N);
            }}
            reflectWeight = mix(reflectWeight, vec3(Fd), T);
            refractWeight = T * (1.0 - Fd) * mat.albedo;
        }}

        if (ray.depth + 1 >= max_reflection) {{
            continue;
        }}

        // If there is not enough light left for a ray we drop it
        vec3 reflected = ray.weight * reflectWeight;
        bool tooManyInternalBounces = ray.inside && ray.internalBounces >= MAX_INTERNAL_BOUNCES;
        if (!tooManyInternalBounces && dot(reflected, reflected) >= MIN_RAY_WEIGHT * MIN_RAY_WEIGHT && stackSize < stackLimit) {{
            stack[stackSize++] = Ray(collision.hitPoint + N * NUDGE_AFTER_BOUNCE, reflectDir, reflected, ray.inside, ray.depth + 1, ray.inside ? ray.internalBounces + 1 : 0);
        }}
        vec3 refracted = ray.weight * refractWeight;
        if (dot(refracted, refracted) >= MIN_RAY_WEIGHT * MIN_RAY_WEIGHT && stackSize < stackLimit) {{
            // Cross the surface, further than a bounce would so we don't hit it again
            stack[stackSize++] = Ray(collision.hitPoint - N * NUDGE_AFTER_REFRACT, refractDir, refracted, !ray.inside, ray.depth + 1, ray.internalBounces);
        }}
    }}

    return finalColor;
}}

void main() {{
    rngState = pcgHash(uint(gl_FragCoord.x) + uint(gl_FragCoord.y) * uint(screen_size.x));
    vec2 uv = (gl_FragCoord.xy - 0.5 * screen_size) / screen_size.y;

    vec3 ray_origin = camera_position;
    vec3 fragment_direction = normalize(vec3(uv.x, uv.y, -1.0));
    vec3 ray_direction = rotateVector(fragment_direction);

    color = vec4(raymarch(ray_origin, ray_direction), 1.0);
}}
