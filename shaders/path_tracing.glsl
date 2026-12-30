#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================


// Ray marching, scene and camera rays shared by all the shaders
{raycast_definition}
// Reflections a ray can make inside of a transparent material before being dropped
#define MAX_INTERNAL_BOUNCES 2
// Rays carrying less light than this are dropped
#define MIN_RAY_WEIGHT 0.01
// Smoother opaque surfaces than this are treated as this rough: at 0 the specular lobe is infinitely thin,
// which its density and the direct illumination can't handle
#define MIN_ROUGHNESS 0.05


// The emissive spheres of the scene, used as lights (NUM_LIGHTS and the LIGHT_* arrays)
{lights_definition}

uniform int max_reflection;
uniform int num_rays;
uniform uint seed_time;
// Hour of the day in [0, 24): the sun rises at 6 (+x), is at its highest at 12 and sets at 18 (-x)
uniform float time_of_day;
// Scales the power of the sun, the directional light
uniform float sun_intensity;
// Scales the power of the emissive objects, the lights of the scene
uniform float light_power;

// Number of sub-pixel positions whose first hit is cached while the view doesn't change (see ui.rs, which
// defines it when the shader can use the cache, and PRIMARY_PASS for the pass that fills the cache)
#ifndef PRIMARY_LAYERS
#define PRIMARY_LAYERS 0
#endif

#ifdef PRIMARY_PASS
out uvec4 color;
#else
layout(location = 0) out vec4 color;
// What the first hit of the camera rays looks like, for the denoiser (see denoise.glsl):
// its normal (zero when nothing is hit) and the distance from the camera to it
layout(location = 1) out vec4 guide_out;
#endif
// Is the first hit of the rays read from primary_cache instead of being marched
uniform int use_primary_cache;
uniform usampler2D primary_cache;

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

// Sampling of the bounces off opaque surfaces: a direction is picked either from the specular (GGX) lobe
// or from the diffuse (cosine-weighted) one, and weighted by the density of the two mixed together.

// The probability of picking the specular lobe, from how much light each lobe is expected to reflect
float specularProbability(Material mat, vec3 N, vec3 V, vec3 F0) {{
    vec3 F = fresnelSchlick(clamp(dot(N, V), 0.0, 1.0), F0);
    vec3 luminance = vec3(0.2126, 0.7152, 0.0722);
    float specular = dot(F, luminance);
    float diffuse = dot((vec3(1.0) - F) * (1.0 - mat.metallic) * mat.albedo, luminance);
    if (diffuse <= 0.0) {{
        return 1.0;
    }}
    // Neither lobe is left out, so that the weight of a sample stays bounded
    return clamp(specular / (specular + diffuse), 0.1, 0.9);
}}

// Direction of a bounce in the specular lobe: V reflected on a microfacet picked among the ones that V can
// see (Heitz 2018, Sampling the GGX Distribution of Visible Normals). It can point below the surface.
vec3 ggxSample(vec3 N, vec3 V, float roughness) {{
    float alpha = roughness * roughness;
    vec3 up = abs(N.z) < 0.999 ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(up, N));
    vec3 bitangent = cross(N, tangent);

    // V in the frame of the surface, stretched to the configuration where the microfacets form a hemisphere
    vec3 Vh = normalize(vec3(alpha * dot(V, tangent), alpha * dot(V, bitangent), max(dot(V, N), 1.0e-4)));
    float len2 = dot(Vh.xy, Vh.xy);
    vec3 T1 = len2 > 0.0 ? vec3(-Vh.y, Vh.x, 0.0) / sqrt(len2) : vec3(1.0, 0.0, 0.0);
    vec3 T2 = cross(Vh, T1);

    // Point on the projection of the visible part of the hemisphere
    float r = sqrt(randomFloat());
    float phi = 2.0 * PI * randomFloat();
    float t1 = r * cos(phi);
    float t2 = mix(sqrt(max(0.0, 1.0 - t1 * t1)), r * sin(phi), 0.5 * (1.0 + Vh.z));
    vec3 Nh = t1 * T1 + t2 * T2 + sqrt(max(0.0, 1.0 - t1 * t1 - t2 * t2)) * Vh;

    // Unstretched, then back in the world
    vec3 H = normalize(vec3(alpha * Nh.xy, max(0.0, Nh.z)));
    return reflect(-V, tangent * H.x + bitangent * H.y + N * H.z);
}}

// Density, over the solid angle, of a bounce off an opaque surface going towards L
float bouncePdf(Material mat, vec3 N, vec3 V, vec3 L, vec3 F0) {{
    float NdotL = dot(N, L);
    if (NdotL <= 0.0) {{
        return 0.0;
    }}
    float alpha = mat.roughness * mat.roughness;
    float a2 = alpha * alpha;
    float NdotV = max(dot(N, V), 1.0e-4);
    // D * G1(V) / (4 NdotV), with the exact Smith masking G1 of GGX
    float specular = DistributionGGX(N, normalize(V + L), mat.roughness)
        / (2.0 * (NdotV + sqrt(a2 + (1.0 - a2) * NdotV * NdotV)));
    return mix(NdotL / PI, specular, specularProbability(mat, N, V, F0));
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

// How much of the light goes from ro along rd (normalized) over maxDist: a color, black when an opaque
// object is in the way. Transparent materials let it through, tinted by their color, and without being bent
// (the glass is thin, and the light is not sampled where it ends up after a refraction anyway).
vec3 lightTransmittance(vec3 ro, vec3 rd, float maxDist) {{
    vec3 result = vec3(1.0);
    vec3 origin = ro;
    float remaining = maxDist;
    // Alternates between going through the air and through a material (a single call of castRayLimited,
    // which is big, as the shader compiler repeats every call)
    bool inside = false;
    for (int crossing = 0; crossing < 8; crossing++) {{
        CollisionInfo col;
        if (!castRayLimited(origin, rd, inside, max_steps, remaining, false, col)) {{
            // Reached the light (or left the scene), or ran out of steps, or the light is inside of a material
            return (!inside && col.travelled >= remaining) ? result : vec3(0.0);
        }}
        if (!inside) {{
            Material mat = MATERIAL_LIST[col.materialId];
            if (mat.transmission <= 0.0) {{
                return vec3(0.0);
            }}
            // Reflected part at the way in and the way out, then the tint
            float F0 = iorToF0(mat.ior);
            float F = F0 + (1.0 - F0) * pow(clamp(1.0 - abs(dot(col.surfaceNormal, rd)), 0.0, 1.0), 5.0);
            result *= mat.transmission * (1.0 - F) * (1.0 - F) * mat.albedo;
        }}
        // Crossed a surface, on to the other side of it
        inside = !inside;
        origin = col.hitPoint + rd * NUDGE_AFTER_REFRACT;
        remaining = maxDist - dot(origin - ro, rd);
        if (remaining <= 0.0) {{
            return inside ? vec3(0.0) : result;
        }}
    }}
    return vec3(0.0);
}}

// Direct illumination from the sun, it is far enough for its rays to be parallel.
// p is the shading point, already nudged out of the surface.
// It does not check that the light gets to the point (see lightTransmittance): what it gives has to be
// multiplied by that, along the ray going from p in the direction L over the distance maxDist.
vec3 sampleSun(Material mat, vec3 N, vec3 V, vec3 p, vec3 F0, out vec3 L, out float maxDist) {{
    vec3 sunDir = sunDirection();
    L = sunDir;
    maxDist = max_dist;
    if (sunDir.z < 0) return vec3(0.0); // exit early at night
    vec3 radiance = sunColor(sunDir) * sun_intensity;
    float NdotL = dot(N, sunDir);
    if (NdotL <= 0.0 || dot(radiance, radiance) == 0.0) {{
        return vec3(0.0);
    }}
    vec3 brdf = evalBRDF(mat, N, V, sunDir, F0);
    if (dot(brdf, brdf) == 0.0) {{
        return vec3(0.0);
    }}
    return brdf * radiance * NdotL;
}}

#if NUM_LIGHTS > 0
// How much a light is expected to light the point p, used to pick the lights that matter the most more often:
// its power over the squared distance (for a point light the emission is the intensity)
float lightWeight(int i, vec3 p) {{
    vec3 emission = LIGHT_EMISSIONS[i] * light_power;
    float power = dot(emission, vec3(0.2126, 0.7152, 0.0722));
    float radius = LIGHT_RADII[i];
    vec3 toLight = LIGHT_POSITIONS[i] - p;
    float dist2 = max(dot(toLight, toLight), radius * radius + 1.0e-4);
    return power * (radius > 0.0 ? 4.0 * PI * radius * radius : 1.0) / dist2;
}}

float lightWeightsSum(vec3 p) {{
    float sum = 0.0;
    for (int i = 0; i < NUM_LIGHTS; i++) {{
        sum += lightWeight(i, p);
    }}
    return sum;
}}
#endif

// The index of the light whose surface contains this point, or -1. Their emission is sampled directly
// after an opaque bounce, so a ray that hits them then must not count all of it again (see the MIS in raymarch).
int lightAt(vec3 p) {{
    for (int i = 0; i < NUM_LIGHTS; i++) {{
        if (LIGHT_RADII[i] > 0.0 && abs(length(p - LIGHT_POSITIONS[i]) - LIGHT_RADII[i]) < SURF_DIST * 4.0) {{
            return i;
        }}
    }}
    return -1;
}}

// Direct illumination from one light picked at random (next event estimation), the lights that are
// the brightest for the point being picked more often.
// The result is weighted against the chance that a ray bouncing off the surface hits that light by itself
// (multiple importance sampling, the other half is in raymarch), so sampling the lights is not
// wasted on glossy surfaces. p is the shading point, already nudged out of the surface.
// Like sampleSun, the visibility is left to the caller (it only lets one shadow ray be in the shader)
vec3 sampleDirectLight(Material mat, vec3 N, vec3 V, vec3 p, vec3 F0, out vec3 shadowDir, out float shadowDist) {{
    shadowDir = vec3(0.0, 1.0, 0.0);
    shadowDist = 0.0;
#if NUM_LIGHTS > 0
    float total = lightWeightsSum(p);
    if (total <= 0.0) {{
        return vec3(0.0);
    }}
    float pick = randomFloat() * total;
    int i = NUM_LIGHTS - 1;
    float pLight = 0.0;
    for (int j = 0; j < NUM_LIGHTS; j++) {{
        float w = lightWeight(j, p);
        if (pick < w || j == NUM_LIGHTS - 1) {{
            i = j;
            pLight = w / total;
            break;
        }}
        pick -= w;
    }}
    if (pLight <= 0.0) {{
        return vec3(0.0);
    }}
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
    float misWeight = 1.0;
    if (radius > 0.0) {{
        float cosLight = dot(lightN, -L);
        if (cosLight <= 0.0) {{
            return vec3(0.0);
        }}
        geometry = cosLight * 4.0 * PI * radius * radius / dist2;
        // Density over the solid angle of this sample, and of a bounce going the same way
        float pdfLight = pLight / geometry;
        float pdfBounce = bouncePdf(mat, N, V, L, F0);
        misWeight = pdfLight * pdfLight / (pdfLight * pdfLight + pdfBounce * pdfBounce);
    }} else {{
        // A point light, its emission is the intensity
        geometry = 1.0 / dist2;
    }}

    vec3 brdf = evalBRDF(mat, N, V, L, F0);
    if (dot(brdf, brdf) == 0.0) {{
        return vec3(0.0);
    }}
    shadowDir = L;
    shadowDist = dist - NUDGE_AFTER_BOUNCE * 2.0;

    // Dividing by the probability of picking this light
    return brdf * emission * NdotL * geometry / pLight * misWeight;
#else
    return vec3(0.0);
#endif
}}

#if PRIMARY_LAYERS > 0
// Low discrepancy sequence, so that few positions cover the pixel evenly
float halton(int index, int base) {{
    float f = 1.0;
    float r = 0.0;
    for (int i = index; i > 0; i /= base) {{
        f /= float(base);
        r += f * float(i % base);
    }}
    return r;
}}

// Offset in the pixel of the camera rays whose first hit is in the given layer of the cache
vec2 primaryJitter(int layer) {{
    return vec2(halton(layer + 1, 2), halton(layer + 1, 3)) - 0.5;
}}

// The first hit of a ray is stored as uvec4(position as floats, material << 22 | normal x << 11 | normal y)
// with the normal in octahedral encoding. A material of 1023 is a ray that hit nothing.
const uint PRIMARY_MISS = 1023u;

vec2 octEncode(vec3 n) {{
    n /= abs(n.x) + abs(n.y) + abs(n.z);
    vec2 e = n.xy;
    if (n.z < 0.0) {{
        e = (1.0 - abs(e.yx)) * vec2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
    }}
    return e;
}}

vec3 octDecode(vec2 e) {{
    vec3 n = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if (n.z < 0.0) {{
        n.xy = (1.0 - abs(n.yx)) * vec2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
    }}
    return normalize(n);
}}

uvec4 packPrimary(bool hit, CollisionInfo col) {{
    if (!hit) {{
        return uvec4(0u, 0u, 0u, PRIMARY_MISS << 22);
    }}
    uvec2 n = uvec2(clamp((octEncode(col.surfaceNormal) * 0.5 + 0.5) * 2047.0 + 0.5, 0.0, 2047.0));
    return uvec4(floatBitsToUint(col.hitPoint), (col.materialId << 22) | (n.x << 11) | n.y);
}}

bool unpackPrimary(uvec4 data, vec3 rd, out CollisionInfo col) {{
    uint material = data.w >> 22;
    col.hit = material != PRIMARY_MISS;
    col.materialId = material;
    col.hitPoint = uintBitsToFloat(data.xyz);
    vec2 n = vec2(uvec2((data.w >> 11) & 2047u, data.w & 2047u)) / 2047.0 * 2.0 - 1.0;
    col.surfaceNormal = octDecode(n);
    col.viewDir = -rd;
    col.travelled = 0.0;
    col.steps = 0;
    return col.hit;
}}
#endif

// taken straight from wikipedia.
// When cachedFirst is set, first is the result of the first castRay (the one from the camera).
// Also gives the normal and distance of the first hit in guide.
vec3 raymarch(vec3 ro, vec3 rd, bool cachedFirst, CollisionInfo first, out vec4 guide) {{
    guide = vec4(0.0, 0.0, 0.0, max_dist);
    vec3 throughput = vec3(1.0);
    vec3 radiance = vec3(0.0);
    // Is the ray travelling inside of a transparent material
    bool inside = false;
    int internalBounces = 0;
    // The last bounce was off an opaque surface, so the lights were sampled directly. Then, where it was and the
    // density of the direction it took, to weigh the light that the new ray may hit against that sampling
    bool sampledLights = false;
    vec3 previousPoint = ro;
    float previousPdf = 1.0;

    for (int bounce = 0; bounce < max_reflection; bounce++) {{
        CollisionInfo col;
        bool hit;
        if (bounce == 0 && cachedFirst) {{
            col = first;
            hit = first.hit;
        }} else {{
            hit = castRay(ro, rd, inside, max_steps, col);
        }}
        if (bounce == 0 && hit) {{
            guide = vec4(col.surfaceNormal, length(col.hitPoint - ro));
        }}

        if (!hit) {{
            // The sun is sampled directly after an opaque bounce, so it is only seen by the other rays
            radiance += throughput * skyColor(rd, !sampledLights);
            break;
        }}

        Material mat = MATERIAL_LIST[col.materialId];

        // 1. Accumulate emissive light
        int light = sampledLights ? lightAt(col.hitPoint) : -1;
        if (light < 0) {{
            radiance += throughput * mat.emission * light_power;
        }} else {{
#if NUM_LIGHTS > 0
            // A light that was also sampled directly: the share of the light that sampling did not count
            vec3 toHit = col.hitPoint - previousPoint;
            float radius = LIGHT_RADII[light];
            float cosLight = max(dot(normalize(col.hitPoint - LIGHT_POSITIONS[light]), -rd), 1.0e-4);
            float pLight = lightWeight(light, previousPoint) / lightWeightsSum(previousPoint);
            float pdfLight = pLight * dot(toHit, toHit) / (cosLight * 4.0 * PI * radius * radius);
            float misWeight = previousPdf * previousPdf / (previousPdf * previousPdf + pdfLight * pdfLight);
            radiance += throughput * mat.emission * light_power * misWeight;
#endif
        }}
        sampledLights = false;

        // castRay makes the normal face the ray, whichever side of the surface it comes from
        vec3 N = col.surfaceNormal;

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
            // 2. Sample new direction from the specular or the diffuse lobe
            mat.roughness = max(mat.roughness, MIN_ROUGHNESS);
            vec3 V = -rd;
            vec3 F0 = mix(vec3(iorToF0(mat.ior)), mat.albedo, mat.metallic);
            vec3 newDir = randomFloat() < specularProbability(mat, N, V, F0)
                ? ggxSample(N, V, mat.roughness)
                : cosineWeightedSample(N);
            float pdf = bouncePdf(mat, N, V, newDir, F0);

            // Direct illumination from a random light
            vec3 shadingPoint = col.hitPoint + N * NUDGE_AFTER_BOUNCE;
            // The light and the sun, each with a shadow ray (one loop, so that the shadow ray is only once in the shader)
            vec3 shadowDirs[2];
            float shadowDists[2];
            vec3 direct[2];
            direct[0] = sampleDirectLight(mat, N, V, shadingPoint, F0, shadowDirs[0], shadowDists[0]);
            direct[1] = sampleSun(mat, N, V, shadingPoint, F0, shadowDirs[1], shadowDists[1]);
            for (int k = 0; k < 2; k++) {{
                if (dot(direct[k], direct[k]) > 0.0) {{
                    radiance += throughput * direct[k] * lightTransmittance(shadingPoint, shadowDirs[k], shadowDists[k]);
                }}
            }}
            sampledLights = true;
            previousPoint = shadingPoint;
            previousPdf = pdf;

            // The specular lobe can send the ray below the surface, where nothing is reflected
            if (pdf <= 0.0) {{
                break;
            }}

            // 3. Update throughput: throughput *= BRDF * cos / pdf
            throughput *= evalBRDF(mat, N, V, newDir, F0) * max(dot(N, newDir), 0.0) / pdf;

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

#ifdef PRIMARY_PASS
// Fills the cache: PRIMARY_LAYERS images of the view stacked vertically, each with its own sub-pixel offset
void main() {{
    int layer = int(gl_FragCoord.y / screen_size.y);
    vec2 pixel = vec2(gl_FragCoord.x, gl_FragCoord.y - float(layer) * screen_size.y) + primaryJitter(layer);
    vec3 rd = cameraRayDirection(pixel);
    CollisionInfo col;
    bool hit = castRay(camera_position, rd, false, max_steps, col);
    color = packPrimary(hit, col);
}}
#else
void main() {{
    uvec2 pixelCoord = uvec2(gl_FragCoord.xy);
    uint pixelIndex = pixelCoord.x + pixelCoord.y * uint(screen_size.x);
    rngState = pcgHash(pixelIndex) ^ (pcgHash(seed_time));

    vec3 total_radiance = vec3(0.0);
    vec4 total_guide = vec4(0.0);

    for (int s = 0; s < num_rays; s++) {{
        vec2 jitter;
        vec4 guide;
        bool cached = false;
        CollisionInfo first;
        vec3 ray_origin = camera_position;
#if PRIMARY_LAYERS > 0
        if (use_primary_cache != 0) {{
            // One of the sub-pixel positions of the cache, picked at random
            int layer = min(int(randomFloat() * float(PRIMARY_LAYERS)), PRIMARY_LAYERS - 1);
            jitter = primaryJitter(layer);
            vec3 ray_direction = cameraRayDirection(gl_FragCoord.xy + jitter);
            uvec4 data = texelFetch(primary_cache, ivec2(gl_FragCoord.x, gl_FragCoord.y + float(layer) * screen_size.y), 0);
            unpackPrimary(data, ray_direction, first);
            total_radiance += raymarch(ray_origin, ray_direction, true, first, guide);
            total_guide += guide;
            continue;
        }}
#endif
        jitter = vec2(randomFloat() - 0.5, randomFloat() - 0.5);
        vec3 ray_direction = cameraRayDirection(gl_FragCoord.xy + jitter);

        total_radiance += raymarch(ray_origin, ray_direction, false, first, guide);
        total_guide += guide;
    }}

    vec3 col = total_radiance / float(num_rays);

    // Reinhard tonemapping and gamma correction
    col = col / (col + vec3(1.0));
    col = pow(col, vec3(1.0 / 2.2));

    color = vec4(col, 1.0);
    guide_out = total_guide / float(num_rays);
}}
#endif
