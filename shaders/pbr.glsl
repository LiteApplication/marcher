#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================


// Ray marching, scene and camera rays shared by all the shaders
{raycast_definition}


#define NUM_RAYS_CAP 4
// Reflections a ray can make inside of a transparent material before being dropped
#define MAX_INTERNAL_BOUNCES 2
// Rays carrying less light than this are dropped
#define MIN_RAY_WEIGHT 0.01
// Most rays waiting to be traced, and most rays traced for a pixel. The stack's size must be known at compile time, so the matching uniforms are clamped to these.
#define RAY_STACK_SIZE_CAP 8
#define MAX_RAYS_CAP 40
uniform int max_reflection;
// Limits for the rays that transparent surfaces split in two, clamped to the *_CAP defines
uniform int max_rays;
uniform int ray_stack_size;
uniform int num_rays;
uniform vec3 light_direction;
uniform vec3 light_color;
uniform float light_intensity;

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

// Marches a ray until it hits a surface
bool marchRay(Ray ray, out CollisionInfo collision) {{
    int steps = max_steps;
    return castRay(ray.origin, ray.direction, ray.inside, steps, collision);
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
    vec3 ray_origin = camera_position;
    vec3 ray_direction = cameraRayDirection(gl_FragCoord.xy);
    color = vec4(raymarch(ray_origin, ray_direction), 1.0);
}}
