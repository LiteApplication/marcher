#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================

#define SURF_DIST (1.0/256.0)
#define SURF_DIST_TOLERENCE 1.01
#define NUDGE_AFTER_BOUNCE (SURF_DIST * 2)
#define NUDGE_AFTER_REFRACT (SURF_DIST * 4)
// Reflections a ray can make inside of a transparent material before being dropped
#define MAX_INTERNAL_BOUNCES 2
// Rays carrying less light than this are dropped
#define MIN_RAY_WEIGHT 0.01

// The collisions that can happen
{object_collision_id_definition}

// The emissive spheres of the scene, used as lights (NUM_LIGHTS and the LIGHT_* arrays)
{lights_definition}

uniform int max_steps;
uniform float max_dist;
uniform int max_reflection;
uniform int num_rays;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;
uniform uint seed_time;
// Hour of the day in [0, 24): the sun rises at 6 (+x), is at its highest at 12 and sets at 18 (-x)
uniform float time_of_day;
// Scales the power of the sun, the directional light
uniform float sun_intensity;
// Scales the power of the emissive objects, the lights of the scene
uniform float light_power;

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

// Frankensteining pieces of the learnopengl code
vec3 evalBRDF(Material mat, vec3 N, vec3 V, vec3 L, vec3 F0) {{
    vec3 H = normalize(V + L);
    float NdotL = max(dot(N, L), 0.0);
    float NdotV = max(dot(N, V), 0.0);

    if (NdotL <= 0.0 || NdotV <= 0.0) {{
        return vec3(0.0);
    }}

    float NDF = DistributionGGX(N, H, mat.roughness);
    float G   = GeometrySmith(N, V, L, mat.roughness);
    vec3 F    = fresnelSchlick(clamp(dot(H, V), 0.0, 1.0), F0);

    vec3 numerator = NDF * G * F;
    float denominator = 4.0 * NdotV * NdotL + 0.0001;
    vec3 specular = numerator / denominator;

    vec3 kS = F;
    vec3 kD = (vec3(1.0) - kS) * (1.0 - mat.metallic);
    vec3 diffuse = kD * mat.albedo / PI;

    return diffuse + specular;
}}
// ----------------------------------------------------------------------------

// Is there nothing between ro and the point at distance maxDist along rd
bool unoccluded(vec3 ro, vec3 rd, float maxDist) {{
    float t = 0.0;
    for (int step = 0; step < max_steps; step++) {{
        float dist = sdf_scene(ro + rd * t);
        if (dist <= SURF_DIST) {{
            return false;
        }}
        t += dist;
        if (t >= maxDist) {{
            return true;
        }}
    }}
    return false;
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
// (only when withSun is true, otherwise the sun is left to the direct illumination)
vec3 skyColor(vec3 rd, bool withSun) {{
    vec3 sunDir = sunDirection();
    float day = dayAmount(sunDir);
    float h = pow(clamp(rd.y, 0.0, 1.0), 0.5);
    vec3 daySky = mix(vec3(0.6, 0.75, 0.9), vec3(0.2, 0.42, 0.85), h);
    vec3 nightSky = mix(vec3(0.03, 0.04, 0.08), vec3(0.005, 0.008, 0.025), h);
    vec3 sky = mix(nightSky, daySky, day);

    float towardsSun = max(dot(rd, sunDir), 0.0);
    float twilight = 1.0 - smoothstep(0.0, 0.4, abs(sunDir.y));
    sky += vec3(1.0, 0.4, 0.15) * pow(towardsSun, 6.0) * twilight * 0.8;
    if (withSun && sunDir.y > -0.05) {{
        sky += sunColor(sunDir) * smoothstep(0.9995, 0.9998, towardsSun) * 10.0;
    }}
    return sky;
}}

// Direct illumination from the sun, it is far enough for its rays to be parallel.
// p is the shading point, already nudged out of the surface.
vec3 sampleSun(Material mat, vec3 N, vec3 V, vec3 p, vec3 F0) {{
    vec3 sunDir = sunDirection();
    if (sunDir.z < 0) return vec3(0.0); // exit early at night
    vec3 radiance = sunColor(sunDir) * sun_intensity;
    float NdotL = dot(N, sunDir);
    if (NdotL <= 0.0 || dot(radiance, radiance) == 0.0) {{
        return vec3(0.0);
    }}
    vec3 brdf = evalBRDF(mat, N, V, sunDir, F0);
    if (dot(brdf, brdf) == 0.0 || !unoccluded(p, sunDir, max_dist)) {{
        return vec3(0.0);
    }}
    return brdf * radiance * NdotL;
}}

// Does this point lie on the surface of one of the lights. Their emission is already counted by the
// direct illumination, so a ray that hits them after a diffuse bounce must not count it twice.
bool isOnLight(vec3 p) {{
    for (int i = 0; i < NUM_LIGHTS; i++) {{
        if (abs(length(p - LIGHT_POSITIONS[i]) - LIGHT_RADII[i]) < SURF_DIST * 4.0) {{
            return true;
        }}
    }}
    return false;
}}

// Direct illumination from one light picked at random (next event estimation).
// p is the shading point, already nudged out of the surface.
vec3 sampleDirectLight(Material mat, vec3 N, vec3 V, vec3 p, vec3 F0) {{
#if NUM_LIGHTS > 0
    int i = min(int(randomFloat() * float(NUM_LIGHTS)), NUM_LIGHTS - 1);
    vec3 center = LIGHT_POSITIONS[i];
    float radius = LIGHT_RADII[i];
    vec3 emission = LIGHT_EMISSIONS[i] * light_power;

    // Point on the sphere, uniform over its area
    vec3 lightN = vec3(0.0, 1.0, 0.0);
    vec3 target = center;
    if (radius > 0.0) {{
        float z = 1.0 - 2.0 * randomFloat();
        float phi = 2.0 * PI * randomFloat();
        float r = sqrt(max(0.0, 1.0 - z * z));
        lightN = vec3(r * cos(phi), r * sin(phi), z);
        target = center + lightN * radius;
    }}

    vec3 toLight = target - p;
    float dist2 = dot(toLight, toLight);
    float dist = sqrt(dist2);
    vec3 L = toLight / dist;

    float NdotL = dot(N, L);
    if (NdotL <= 0.0) {{
        return vec3(0.0);
    }}

    // Converts the area density of the sample into a density over the solid angle
    float geometry;
    if (radius > 0.0) {{
        float cosLight = dot(lightN, -L);
        if (cosLight <= 0.0) {{
            return vec3(0.0);
        }}
        geometry = cosLight * 4.0 * PI * radius * radius / dist2;
    }} else {{
        // A point light, its emission is the intensity
        geometry = 1.0 / dist2;
    }}

    vec3 brdf = evalBRDF(mat, N, V, L, F0);
    if (dot(brdf, brdf) == 0.0) {{
        return vec3(0.0);
    }}
    if (!unoccluded(p, L, dist - NUDGE_AFTER_BOUNCE * 2.0)) {{
        return vec3(0.0);
    }}

    // Dividing by the probability of picking this light, 1/NUM_LIGHTS
    return brdf * emission * NdotL * geometry * float(NUM_LIGHTS);
#else
    return vec3(0.0);
#endif
}}

// taken straight from wikipedia
vec3 raymarch(vec3 ro, vec3 rd) {{
    vec3 throughput = vec3(1.0);
    vec3 radiance = vec3(0.0);
    // Is the ray travelling inside of a transparent material
    bool inside = false;
    int internalBounces = 0;
    // The last bounce was diffuse, so the lights were sampled directly
    bool sampledLights = false;

    for (int bounce = 0; bounce < max_reflection; bounce++) {{
        bool hit = false;
        float total_dist = 0.0;
        CollisionInfo col;

        for (int step = 0; step < max_steps; step++) {{
            vec3 p = ro + rd * total_dist;
            // Inside of a transparent material the SDF is negative, so we march on its opposite
            float dist = inside ? -sdf_scene(p) : sdf_scene(p);

            if (dist <= SURF_DIST) {{
                col = getCollision(p, rd);
                col.hit = true;
                hit = true;
                break;
            }}

            total_dist += dist;

            if (total_dist >= max_dist) {{
                break;
            }}
        }}

        if (!hit) {{
            // The sun is sampled directly after a diffuse bounce, so it is only seen by the other rays
            radiance += throughput * skyColor(rd, !sampledLights);
            break;
        }}

        Material mat = MATERIAL_LIST[col.materialId];

        // 1. Accumulate emissive light
        if (!(sampledLights && isOnLight(col.hitPoint))) {{
            radiance += throughput * mat.emission * light_power;
        }}
        sampledLights = false;

        // Make the normal face the ray, whichever side of the surface it comes from
        vec3 N = inside ? -col.surfaceNormal : col.surfaceNormal;

        if (randomFloat() < mat.transmission) {{
            // 2. Transparent surface: reflect or refract, picked with a probability equal to the Fresnel
            // reflectance, so neither branch needs to be weighted
            // Rough glass scatters the rays, using a random microfacet normal
            vec3 Nm = roughNormal(N, mat.roughness, rd);
            vec3 refractDir;
            float F = dielectricFresnel(rd, Nm, mat.ior, inside, refractDir);
            if (F < 1.0 && dot(refractDir, N) >= 0.0) {{
                // the microfacet sent it the wrong way
                Nm = N;
                F = dielectricFresnel(rd, N, mat.ior, inside, refractDir);
            }}
            if (randomFloat() < F) {{
                if (inside && ++internalBounces > MAX_INTERNAL_BOUNCES) {{
                    break;
                }}
                vec3 reflectDir = reflect(rd, Nm);
                if (dot(reflectDir, N) <= 0.0) {{
                    reflectDir = reflect(rd, N);
                }}
                ro = col.hitPoint + N * NUDGE_AFTER_BOUNCE;
                rd = reflectDir;
            }} else {{
                // The material tints the light going through it
                throughput *= mat.albedo;
                // Cross the surface, further than a bounce would so we don't hit it again
                ro = col.hitPoint - N * NUDGE_AFTER_REFRACT;
                rd = refractDir;
                inside = !inside;
            }}
        }} else {{
            // 2. Sample new direction via cosine-weighted distribution
            vec3 V = -rd;
            vec3 newDir = cosineWeightedSample(N);

            // 3. Update throughput: throughput *= PI * BRDF
            vec3 F0 = mix(vec3(iorToF0(mat.ior)), mat.albedo, mat.metallic);

            // Direct illumination from a random light
            vec3 shadingPoint = col.hitPoint + N * NUDGE_AFTER_BOUNCE;
            radiance += throughput * sampleDirectLight(mat, N, V, shadingPoint, F0);
            radiance += throughput * sampleSun(mat, N, V, shadingPoint, F0);
            sampledLights = true;

            vec3 brdf = evalBRDF(mat, N, V, newDir, F0);
            throughput *= PI * brdf;

            // 4. Update ray state for the next bounce
            ro = col.hitPoint + N * NUDGE_AFTER_BOUNCE;
            rd = newDir;
            inside = false;
        }}

        if (max(throughput.r, max(throughput.g, throughput.b)) < MIN_RAY_WEIGHT) {{
            break;
        }}

        // 5. Russian Roulette path termination
        if (bounce > 2) {{
            float pSurvive = clamp(max(throughput.r, max(throughput.g, throughput.b)), 0.05, 0.95);
            if (randomFloat() > pSurvive) {{
                break;
            }}
            throughput /= pSurvive;
        }}
    }}

    return radiance;
}}

void main() {{
    uvec2 pixelCoord = uvec2(gl_FragCoord.xy);
    uint pixelIndex = pixelCoord.x + pixelCoord.y * uint(screen_size.x);
    rngState = pcgHash(pixelIndex) ^ (pcgHash(seed_time));

    vec3 total_radiance = vec3(0.0);

    for (int s = 0; s < num_rays; s++) {{
        vec2 jitter = vec2(randomFloat() - 0.5, randomFloat() - 0.5);
        //vec2 jitter = vec2(0);
        vec2 uv = ((gl_FragCoord.xy + jitter) - 0.5 * screen_size) / screen_size.y;

        vec3 ray_origin = camera_position;
        vec3 fragment_direction = normalize(vec3(uv.x, uv.y, -1.0));
        vec3 ray_direction = rotateVector(fragment_direction);

        total_radiance += raymarch(ray_origin, ray_direction);
    }}

    vec3 col = total_radiance / float(num_rays);

    // Reinhard tonemapping and gamma correction
    col = col / (col + vec3(1.0));
    col = pow(col, vec3(1.0 / 2.2));

    color = vec4(col, 1.0);
}}
