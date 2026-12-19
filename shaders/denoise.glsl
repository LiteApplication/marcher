#version 460

// =========================================================================
// One pass of an edge-avoiding à-trous wavelet filter (Dammertz et al. 2010), to denoise the path tracer.
// Every pass blurs with a 5x5 kernel whose taps are step_size pixels apart (1, 2, 4, 8...), so a few passes
// cover a large area. A neighbor counts less when its color, normal or position is different from the pixel's,
// which keeps the edges sharp. The normals and distances come from the first hit of the camera rays
// (the guide texture, see path_tracing.glsl).
// =========================================================================

uniform sampler2D noisy;
uniform sampler2D guide;
uniform int step_size;
uniform int iteration;
// How many frames the noisy image averages, the more there are the less noise there is to remove
uniform float frames;
// Scales how different the colors can be and still be mixed
uniform float denoise_strength;

uniform vec2 screen_size;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;

out vec4 color;

const float KERNEL[3] = float[3](3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0);

// Same rays as cameraRayDirection in raymarch.glsl
vec3 positionOf(ivec2 pixel, float distance) {
    vec2 uv = (vec2(pixel) + 0.5 - 0.5 * screen_size) / screen_size.y;
    return camera_position + camera_rotation_mat * normalize(vec3(uv, -1.0)) * distance;
}

// A single infinite or NaN sample (a path that hit a small bright light) would turn into NaN once multiplied by a
// weight of 0, and spread to the whole image, so those are dropped and the huge ones are capped
vec3 sane(vec3 c) {
    if (any(isnan(c)) || any(isinf(c))) {
        return vec3(0.0);
    }
    return min(c, vec3(30.0));
}

void main() {
    ivec2 size = ivec2(screen_size);
    ivec2 p = ivec2(gl_FragCoord.xy);
    vec3 centerColor = sane(texelFetch(noisy, p, 0).rgb);
    vec4 centerGuide = texelFetch(guide, p, 0);
    float centerLength = length(centerGuide.xyz);
    bool centerSky = centerLength < 0.5;
    vec3 centerNormal = centerSky ? vec3(0.0) : centerGuide.xyz / centerLength;
    vec3 centerPosition = positionOf(p, centerGuide.w);

    // Averaging n frames divides the variance of the noise by n, and the next passes work on already smoothed colors
    float phiColor = 0.25 * denoise_strength * exp2(-float(iteration)) / frames;
    float tolerance = 0.01 + 0.004 * centerGuide.w;

    vec3 sum = vec3(0.0);
    float weights = 0.0;
    for (int dy = -2; dy <= 2; dy++) {
        for (int dx = -2; dx <= 2; dx++) {
            ivec2 q = p + ivec2(dx, dy) * step_size;
            if (any(lessThan(q, ivec2(0))) || any(greaterThanEqual(q, size))) {
                continue;
            }
            float weight = KERNEL[abs(dx)] * KERNEL[abs(dy)];
            vec3 c = sane(texelFetch(noisy, q, 0).rgb);
            if (dx != 0 || dy != 0) {
                vec4 g = texelFetch(guide, q, 0);
                float l = length(g.xyz);
                bool sky = l < 0.5;
                if (sky || centerSky) {
                    // The sky only mixes with the sky
                    weight *= (sky && centerSky) ? 1.0 : 0.0;
                } else {
                    vec3 n = g.xyz / l;
                    weight *= pow(max(dot(centerNormal, n), 0.0), 64.0);
                    // Distance to the tangent plane of the pixel, so that slanted surfaces are not cut
                    float planeDistance = abs(dot(centerNormal, positionOf(q, g.w) - centerPosition));
                    weight *= exp(-planeDistance / tolerance);
                }
                vec3 diff = c - centerColor;
                weight *= exp(-dot(diff, diff) / max(phiColor, 1.0e-6));
            }
            sum += c * weight;
            weights += weight;
        }
    }
    color = vec4(sum / weights, 1.0);
}
