#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================

#define SURF_DIST (1.0/1024.0)
#define SURF_DIST_TOLERENCE ( 1.0 + (2.0 * SURF_DIST ))
#define NUDGE_AFTER_BOUNCE (SURF_DIST * 2)

// The collisions that can happen
{object_collision_id_definition}

#define NUDGE_AFTER_REFRACT (SURF_DIST * 4)
// Reflections a ray can make inside of a transparent material before being dropped
#define MAX_INTERNAL_BOUNCES 2
// Rays carrying less light than this are dropped
#define MIN_RAY_WEIGHT 0.1
// Rays carrying less light than this don't trace shadows, their surface is considered lit
#define MIN_SHADOW_WEIGHT 0.05
// Most steps of a shadow ray, for the first surface seen by the camera and for the following ones
#define SHADOW_STEPS 128
#define SHADOW_STEPS_SECONDARY 48
#define LARGE_SHADOW_STEPS 256
#define LARGE_SHADOW_STEPS_SECONDARY 96
// A shadow ray goes at least this far at every step, plus a part of the distance it has already done. Without it a ray that
// leaves a surface at a shallow angle (like the floor towards a lamp) crawls along it with tiny steps and runs out of steps
#define SHADOW_MIN_STEP 0.01
#define SHADOW_MIN_STEP_GROWTH 0.01
// Most steps of the rays that come from a bounce or a refraction: they often skim a surface, and what they see matters less
#define MAX_STEPS_SECONDARY 150
// Most rays waiting to be traced, and most rays traced for a pixel. The stack's size must be known at compile time, so the matching uniforms are clamped to these.
#define RAY_STACK_SIZE_CAP 8
#define MAX_RAYS_CAP 40
uniform int max_steps;
uniform float max_dist;
uniform int max_reflection;
// Limits for the rays that transparent surfaces split in two, clamped to the *_CAP defines
uniform int max_rays;
uniform int ray_stack_size;
// The emissive spheres of the scene, used as lights (NUM_LIGHTS and the LIGHT_* arrays)
{lights_definition}
// A sphere that contains everything that can throw a shadow (SCENE_BOUNDED tells if it is known)
{scene_bounds_definition}
uniform float shadow_softness;
// Scales the power of all the lights
uniform float light_power;
// Hour of the day in [0, 24): the sun rises at 6 (+x), is at its highest at 12 and sets at 18 (-x)
uniform float time_of_day;
// Scales the power of the sun, the directional light
uniform float sun_intensity;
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

// A normal function per object
{normal_functions}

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
// maxSteps is the most steps the shadow ray can take, fewer is cheaper but can cut long shadows short.
float softShadow(vec3 ro, vec3 rd, float maxT, int maxSteps) {{
    float lit = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    float previousH = 1.0e20;
    for (int i = 0; i < maxSteps && t < maxT; i++) {{
        float h = sdf_scene(ro + rd * t);
        if (h <= SURF_DIST) {{
            return 0.0;
        }}
        // The closest point to the occluder is usually between two samples, and taking the sample as it is
        // makes visible bands in the penumbra. The distance of the previous sample tells where it really was
        float y = h * h / (2.0 * previousH);
        if (y >= h) {{
            y = 0.0;
        }}
        float closest = sqrt(h * h - y * y);
        lit = min(lit, shadow_softness * closest / max(t - y, 1.0e-4));
        previousH = h;
        t += max(h, SHADOW_MIN_STEP + SHADOW_MIN_STEP_GROWTH * t);
    }}
    return clamp(lit, 0.0, 1.0);
}}

// Soft shadow for a light with a size, from https://iquilezles.org/articles/rmshadows/ ("inner penumbra" version).
// w is the size of the light as seen from the surface (radius / distance). The march also goes through occluders,
// which gives the inner part of the penumbra, and the result is remapped with a smoothstep from [-1, 1] to [0, 1].
// maxSteps is the most steps the shadow ray can take, see softShadow.
float softShadowLarge(vec3 ro, vec3 rd, float maxT, float w, int maxSteps) {{
    float res = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    for (int i = 0; i < maxSteps && t < maxT; i++) {{
        float h = sdf_scene(ro + rd * t);
        res = min(res, h / (w * t));
        t += clamp(h, SHADOW_MIN_STEP + SHADOW_MIN_STEP_GROWTH * t, 0.5);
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
    return 0.9 * distToLight * (distToLight - lightRadius) / (distToLight + lightRadius);
}}

// Direction pointing towards the sun
vec3 sunDirection() {{
    float angle = (time_of_day - 6.0) / 24.0 * 2.0 * PI;
    return normalize(vec3(cos(angle), sin(angle), 0.3));
}}

// How much of the daylight there is, 0 at night and 1 in the day
float dayAmount(vec3 sunDir) {{
    return smoothstep(-0.1, 0.25, sunDir.y);
}}

// Color of the sunlight: orange close to the horizon, whiter higher up, and gone once the sun is down
vec3 sunColor(vec3 sunDir) {{
    vec3 tint = mix(vec3(1.0, 0.4, 0.12), vec3(1.0, 0.95, 0.85), smoothstep(0.0, 0.5, sunDir.y));
    return tint * smoothstep(-0.05, 0.1, sunDir.y);
}}

// Color of the sky in a direction, with a gradient, a glow around the sun at dusk and dawn, and the sun itself
// taken from an old project
vec3 skyColor(vec3 rd) {{
    vec3 sunDir = sunDirection();
    float day = dayAmount(sunDir);
    float h = pow(clamp(rd.y, 0.0, 1.0), 0.5);
    vec3 daySky = mix(vec3(0.6, 0.75, 0.9), vec3(0.2, 0.42, 0.85), h);
    vec3 nightSky = mix(vec3(0.03, 0.04, 0.08), vec3(0.005, 0.008, 0.025), h);
    vec3 sky = mix(nightSky, daySky, day);

    float towardsSun = max(dot(rd, sunDir), 0.0);
    float twilight = 1.0 - smoothstep(0.0, 0.4, abs(sunDir.y));
    sky += vec3(1.0, 0.4, 0.15) * pow(towardsSun, 6.0) * twilight * 0.8;
    if (sunDir.y > -0.05) {{
        sky += sunColor(sunDir) * smoothstep(0.9995, 0.9998, towardsSun) * 10.0;
    }}
    return sky;
}}

// Light coming from the whole sky: bright and bluish in the day, a dim moonlit blue at night,
// and warmer at dusk and dawn
vec3 ambientLight() {{
    vec3 sunDir = sunDirection();
    float day = dayAmount(sunDir);
    float twilight = 1.0 - smoothstep(0.0, 0.4, abs(sunDir.y));
    vec3 dayAmbient = vec3(0.6, 0.75, 0.95) * 0.2;
    vec3 nightAmbient = vec3(0.1, 0.13, 0.25) * 0.03;
    vec3 ambient = mix(nightAmbient, dayAmbient, day);
    ambient += vec3(1.0, 0.5, 0.25) * 0.04 * twilight * day;
    return ambient;
}}

// How far a shadow ray going from ro towards rd can meet something: no further than the far side of the scene
float shadowRayLength(vec3 ro, vec3 rd) {{
#if SCENE_BOUNDED
    return min(max_dist, max(dot(SCENE_CENTER - ro, rd) + SCENE_RADIUS, 0.0));
#else
    return max_dist;
#endif
}}

// Light of the sun reaching the surface, it is far enough for its rays to be parallel.
// `traceShadows` is false when the shadow doesn't matter enough to be worth tracing.
vec3 sunLighting(Material mat, CollisionInfo hit, vec3 F0, bool traceShadows, int shadowSteps) {{
    vec3 sunDir = sunDirection();
    vec3 radiance = sunColor(sunDir) * sun_intensity;
    if (dot(hit.surfaceNormal, sunDir) <= 0.0 || dot(radiance, radiance) == 0.0) {{
        return vec3(0.0);
    }}
    vec3 shadowOrigin = hit.hitPoint + hit.surfaceNormal * NUDGE_AFTER_BOUNCE;
    float visibility = traceShadows ? softShadow(shadowOrigin, sunDir, shadowRayLength(shadowOrigin, sunDir), shadowSteps) : 1.0;
    return visibility * evaluateBRDF(mat, hit.surfaceNormal, hit.viewDir, sunDir, radiance, F0);
}}

// Light of every point light reaching the surface, with inverse square falloff and shadows
// `weight` is how much of the final color the ray that hit the surface is responsible for, and `depth` the number of surfaces it hit before
vec3 directLighting(Material mat, CollisionInfo hit, vec3 F0, vec3 weight, int depth) {{
    bool traceShadows = max(weight.x, max(weight.y, weight.z)) >= MIN_SHADOW_WEIGHT;
    bool secondary = depth > 0;
    int shadowSteps = secondary ? SHADOW_STEPS_SECONDARY : SHADOW_STEPS;
    int largeShadowSteps = secondary ? LARGE_SHADOW_STEPS_SECONDARY : LARGE_SHADOW_STEPS;
    vec3 total = sunLighting(mat, hit, F0, traceShadows, shadowSteps);
    for (int l = 0; l < NUM_LIGHTS; l++) {{
        vec3 toLight = LIGHT_POSITIONS[l] - hit.hitPoint;
        float distToLight = length(toLight);
        vec3 lightDir = toLight / distToLight;
        if (dot(hit.surfaceNormal, lightDir) <= 0.0) {{
            continue;
        }}
        // The light is a sphere of radiance LIGHT_EMISSIONS, seen from afar its intensity is that radiance times its projected area
        // A point light (radius 0) has no area, its emission is its intensity
        float lightArea = LIGHT_RADII[l] > 0.0 ? PI * LIGHT_RADII[l] * LIGHT_RADII[l] : 1.0;
        vec3 radiance = LIGHT_EMISSIONS[l] * lightArea * light_power / (distToLight * distToLight);
        vec3 shadowOrigin = hit.hitPoint + hit.surfaceNormal * NUDGE_AFTER_BOUNCE;
        float visibility = 1.0;
        if (!traceShadows) {{
            // not worth a shadow ray
        }} else if (LIGHT_RADII[l] > 0.0) {{
            visibility = softShadowLarge(shadowOrigin, lightDir, largeLightMaxDist(distToLight, LIGHT_RADII[l]), LIGHT_RADII[l] / distToLight, largeShadowSteps);
        }} else {{
            visibility = softShadow(shadowOrigin, lightDir, shadowMaxDist(distToLight, LIGHT_RADII[l]), shadowSteps);
        }}
        if (visibility > 0.0) {{
            total += visibility * evaluateBRDF(mat, hit.surfaceNormal, hit.viewDir, lightDir, radiance, F0);
        }}
    }}
    return total;
}}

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
    int steps = ray.depth > 0 ? min(max_steps, MAX_STEPS_SECONDARY) : max_steps;
    for (int i = 0; i < steps; i++) {{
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
    vec3 finalColor = vec3(0.0);

    // The sky above lights the scene softly from every direction, the time of day defines how much
    vec3 ambientRadiance = ambientLight();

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
            finalColor += ray.weight * skyColor(ray.direction);
            continue;
        }}

        Material mat = MATERIAL_LIST[collision.materialId];
        vec3 N = collision.surfaceNormal;
        vec3 V = collision.viewDir;
        float T = mat.transmission;

        // Dielectric reflectance at normal incidence comes from the index of refraction (about 4% for glass and plastic, 2% for water).
        vec3 F0 = mix(vec3(iorToF0(mat.ior)), mat.albedo, mat.metallic);
        vec3 direct = directLighting(mat, collision, F0, ray.weight, ray.depth);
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
