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
#define COLLISION_sdf_2 0
#define COLLISION_sdf_6 1
#define COLLISION_sdf_12 1
#define COLLISION_sdf_16 1
#define COLLISION_sdf_22 2
#define COLLISION_sdf_28 2
#define COLLISION_sdf_33 1
#define COLLISION_sdf_37 1
#define COLLISION_sdf_39 3
#define COLLISION_sdf_43 4
#define COLLISION_sdf_45 4
#define COLLISION_sdf_47 4
#define COLLISION_sdf_49 4
#define COLLISION_sdf_51 4
#define COLLISION_sdf_53 5
#define COLLISION_sdf_55 6
#define COLLISION_sdf_57 7
#define COLLISION_sdf_59 1
#define COLLISION_sdf_61 1
#define COLLISION_sdf_63 1
#define COLLISION_sdf_67 8
#define COLLISION_sdf_69 8
#define COLLISION_sdf_72 9

uniform int max_steps;
uniform float max_dist;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;
uniform uint seed_time;

out vec4 color;

struct Material {
    vec3  albedo;
    float metallic;
    float roughness;
    float ior;
    vec3  emission;
    // 0.0 is opaque, 1.0 lets the light through (refracted according to ior)
    float transmission;
};


struct CollisionInfo {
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
};

const float PI = 3.14159265359;



//const Material MATERIAL_LIST[...] = ...
const Material MATERIAL_LIST[10] = Material[10](Material(vec3(0.62, 0.45, 0.3), 0.0, 0.7, 1.4, vec3(0, 0, 0), 0.0),Material(vec3(0.9, 0.9, 0.9), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.913, 0.921, 0.925), 1.0, 0.25, 1.0, vec3(0, 0, 0), 0.0),Material(vec3(0.55, 0.25, 0.17), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.02, 0.02, 0.02), 0.5, 0.4, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.1, 0.3, 0.1), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.05, 0.05, 0.05), 0.0, 0.85, 1.0, vec3(0, 0, 0), 0.0),Material(vec3(0.667, 0.259, 0.012), 0.0, 1.0, 1.0, vec3(2.001, 0.777, 0.036), 0.0),Material(vec3(1, 1, 1), 0.0, 0.02, 1.2, vec3(0, 0, 0), 1.0),Material(vec3(0.12, 0.25, 0.08), 0.0, 0.6, 1.45, vec3(0, 0, 0), 0.15));


vec3 rotateVector(vec3 vec) {
    return camera_rotation_mat * vec;
}

float smoothMerge(float shapeA, float shapeB, float k) {
    float h = clamp(0.5 + 0.5 * (shapeB - shapeA) / k, 0.0, 1.0);
    return mix(shapeB, shapeA, h) - k * h * (1.0 - h);
}

vec3 reflectVector(vec3 Ri, vec3 Normal) {
    return Ri - 2.0 * dot(Ri, Normal) * Normal;
}

uint rngState = 0;
uint pcgHash(uint inputVal) {
    uint state = inputVal * 747796405u + 2891336453u;
    uint word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

float randomFloat() {
    rngState = pcgHash(rngState);
    return float(rngState) / 4294967295.0;
}

vec3 cosineWeightedSample(vec3 N) {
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
}

// A distance function per object
float sdf_value_1(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.1, 0.0)).xz) - 4.2);
    float _t1 = (abs((ray.y - 0.1)) - 0.1);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_3(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 1.5, 0.0)).xz) - 4.0);
    float _t1 = (abs((ray.y - 1.5)) - 1.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_4(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 1.5, 5.8))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_5(vec3 ray) {
    float a = sdf_value_3(ray);
    float cutter = sdf_value_4(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_7(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.6, 0.0)).xz) - 4.3);
    float _t1 = (abs((ray.y - 0.6)) - 0.4);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_8(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.6, 0.0)).xz) - 4.0);
    float _t1 = (abs((ray.y - 0.6)) - 0.5);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_modified_9(vec3 ray) {
    float a = sdf_value_7(ray);
    float cutter = sdf_value_8(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_10(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 0.6, -5.0))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_11(vec3 ray) {
    float a = sdf_modified_9(ray);
    float cutter = sdf_value_10(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_13(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 2.9, 0.0)).xz) - 4.2);
    float _t1 = (abs((ray.y - 2.9)) - 0.15);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_14(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 2.9, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_15(vec3 ray) {
    float a = sdf_value_13(ray);
    float cutter = sdf_value_14(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_17(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.9, 0.0)).xz) - 4.15);
    float _t1 = (abs((ray.y - 3.9)) - 0.03);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_18(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.9, 0.0)).xz) - 4.09);
    float _t1 = (abs((ray.y - 3.9)) - 0.06);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_modified_19(vec3 ray) {
    float a = sdf_value_17(ray);
    float cutter = sdf_value_18(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_20(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 3.9, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_21(vec3 ray) {
    float a = sdf_modified_19(ray);
    float cutter = sdf_value_20(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_23(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.4, 0.0)).xz) - 4.15);
    float _t1 = (abs((ray.y - 3.4)) - 0.015);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_24(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.4, 0.0)).xz) - 4.12);
    float _t1 = (abs((ray.y - 3.4)) - 0.03);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_modified_25(vec3 ray) {
    float a = sdf_value_23(ray);
    float cutter = sdf_value_24(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_26(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 3.4, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_27(vec3 ray) {
    float a = sdf_modified_25(ray);
    float cutter = sdf_value_26(ray);
    return max(a, (0.0 - cutter));
}
float glsl_SpiralStairs_29(vec3 p, float inner, float outer, float start, float end, float height, float steps) {

    float r = length(p.xz);
    float t = atan(p.z, p.x);
    if (t < 0.0) {
        t += 2.0 * PI;
    }
    float k = clamp((t - start) / (end - start), 0.0, 0.9999);
    float h = (floor(k * steps) + 1.0) * height / steps;
    float radial = max(inner - r, r - outer);
    float angular = max(start - t, t - end) * r;
    return 0.5 * max(max(radial, angular), p.y - h);

}
float sdf_SpiralStairs_30(vec3 ray) {
    return glsl_SpiralStairs_29(ray, 4.0, 5.4, 1.9, 3.5, 3.05, 16.0);
}
float sdf_value_31(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 1.55, 0.0)).xz) - 5.6);
    float _t1 = (abs((ray.y - 1.55)) - 1.6);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_modified_32(vec3 ray) {
    float a = sdf_SpiralStairs_30(ray);
    float b = sdf_value_31(ray);
    return max(a, b);
}
float sdf_value_34(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 5.6, -0.8)).xz) - 3.15);
    float _t1 = (abs((ray.y - 5.6)) - 0.15);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_35(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 5.6, -0.8)).xz) - 2.95);
    float _t1 = (abs((ray.y - 5.6)) - 0.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_modified_36(vec3 ray) {
    float a = sdf_value_34(ray);
    float cutter = sdf_value_35(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_38(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-3.1, 1.4, 0.82))) - vec3(0.8, 1.3, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_40(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.88))) - vec3(1.85, 1.05, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_41(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.88))) - vec3(1.75, 0.95, 0.25));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_42(vec3 ray) {
    float a = sdf_value_40(ray);
    float cutter = sdf_value_41(ray);
    return max(a, (0.0 - cutter));
}
float sdf_value_44(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-0.4, 1.4, 0.88))) - vec3(0.03, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_46(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(1.0, 1.4, 0.88))) - vec3(0.03, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_48(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 4.3, 2.2))) - vec3(0.04, 1.0, 0.06));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_50(vec3 ray) {
    float _t0 = (length((ray - vec3(3.0, 0.5, 1.0)).xz) - 0.3);
    float _t1 = (abs((ray.y - 0.5)) - 0.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_52(vec3 ray) {
    return (length((ray - vec3(3.0, 1.05, 1.0))) - 0.35);
}
float sdf_value_54(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.4, 1.8)).xz) - 0.8);
    float _t1 = (abs((ray.y - 0.4)) - 0.2);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_56(vec3 ray) {
    return (length((ray - vec3(0.0, 0.85, 1.8))) - 0.2);
}
float sdf_value_58(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-2.0, 0.45, 1.8))) - vec3(0.35, 0.15, 0.95));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_60(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(2.5, 0.45, 2.2))) - vec3(0.35, 0.15, 0.5));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_62(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 4.3, -0.8)).xz) - 3.0);
    float _t1 = (abs((ray.y - 4.3)) - 1.25);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_64(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 4.3, -0.8)).xz) - 3.05);
    float _t1 = (abs((ray.y - 4.3)) - 0.95);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
float sdf_value_65(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 4.3, 2.0))) - vec3(2.25, 1.5, 0.7));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_modified_66(vec3 ray) {
    float a = sdf_value_64(ray);
    float b = sdf_value_65(ray);
    return max(a, b);
}
float sdf_value_68(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.82))) - vec3(1.8, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
float sdf_value_71(vec3 ray) {
    return (ray.y - 0.0);
}
float sdf_2(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_1(ray);
}
float sdf_6(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_5(ray);
}
float sdf_12(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_11(ray);
}
float sdf_16(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_15(ray);
}
float sdf_22(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_21(ray);
}
float sdf_28(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_27(ray);
}
float sdf_33(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_32(ray);
}
float sdf_37(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_36(ray);
}
float sdf_39(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_38(ray);
}
float sdf_43(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_42(ray);
}
float sdf_45(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_44(ray);
}
float sdf_47(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_46(ray);
}
float sdf_49(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_48(ray);
}
float sdf_51(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_50(ray);
}
float sdf_53(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_52(ray);
}
float sdf_55(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_54(ray);
}
float sdf_57(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_56(ray);
}
float sdf_59(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_58(ray);
}
float sdf_61(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_60(ray);
}
float sdf_63(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_62(ray);
}
float sdf_67(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_modified_66(ray);
}
float sdf_69(vec3 ray) {
    ray = vec3(((0.5403023 * ((1.0 * ray.x) - (-0.0 * ray.y))) + (-0.84147096 * ray.z)), ((1.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) - (-0.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))), ((-0.0 * ((-0.0 * ray.x) + (1.0 * ray.y))) + (1.0 * ((0.5403023 * ray.z) - (-0.84147096 * ((1.0 * ray.x) - (-0.0 * ray.y)))))));
    return sdf_value_68(ray);
}
float sdf_72(vec3 ray) {
    return sdf_value_71(ray);
}
float sdf_group_70(vec3 ray) {
    float bound = length(ray - vec3(-0.069910064, 2.2735043, -0.044888735)) - 6.5564427;
    if (bound > 2.1391106) {
        return bound;
    }
    return min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(sdf_2(ray), sdf_6(ray)), sdf_12(ray)), sdf_16(ray)), sdf_22(ray)), sdf_28(ray)), sdf_33(ray)), sdf_37(ray)), sdf_39(ray)), sdf_43(ray)), sdf_45(ray)), sdf_47(ray)), sdf_49(ray)), sdf_51(ray)), sdf_53(ray)), sdf_55(ray)), sdf_57(ray)), sdf_59(ray)), sdf_61(ray)), sdf_63(ray)), sdf_67(ray)), sdf_69(ray));
}

CollisionInfo getCollision(vec3 ray, vec3 rd) {
    CollisionInfo collisionInfo;

    // Default values if we miss everything
    collisionInfo.hit = false;
    collisionInfo.materialId = 0u;
    collisionInfo.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collisionInfo.hitPoint = ray;
    collisionInfo.viewDir = -rd;

    float bestDist = sdf_2(ray);
    int bestIndex = 0;
    { float d = sdf_6(ray); if (d < bestDist) { bestDist = d; bestIndex = 1; } }
    { float d = sdf_12(ray); if (d < bestDist) { bestDist = d; bestIndex = 2; } }
    { float d = sdf_16(ray); if (d < bestDist) { bestDist = d; bestIndex = 3; } }
    { float d = sdf_22(ray); if (d < bestDist) { bestDist = d; bestIndex = 4; } }
    { float d = sdf_28(ray); if (d < bestDist) { bestDist = d; bestIndex = 5; } }
    { float d = sdf_33(ray); if (d < bestDist) { bestDist = d; bestIndex = 6; } }
    { float d = sdf_37(ray); if (d < bestDist) { bestDist = d; bestIndex = 7; } }
    { float d = sdf_39(ray); if (d < bestDist) { bestDist = d; bestIndex = 8; } }
    { float d = sdf_43(ray); if (d < bestDist) { bestDist = d; bestIndex = 9; } }
    { float d = sdf_45(ray); if (d < bestDist) { bestDist = d; bestIndex = 10; } }
    { float d = sdf_47(ray); if (d < bestDist) { bestDist = d; bestIndex = 11; } }
    { float d = sdf_49(ray); if (d < bestDist) { bestDist = d; bestIndex = 12; } }
    { float d = sdf_51(ray); if (d < bestDist) { bestDist = d; bestIndex = 13; } }
    { float d = sdf_53(ray); if (d < bestDist) { bestDist = d; bestIndex = 14; } }
    { float d = sdf_55(ray); if (d < bestDist) { bestDist = d; bestIndex = 15; } }
    { float d = sdf_57(ray); if (d < bestDist) { bestDist = d; bestIndex = 16; } }
    { float d = sdf_59(ray); if (d < bestDist) { bestDist = d; bestIndex = 17; } }
    { float d = sdf_61(ray); if (d < bestDist) { bestDist = d; bestIndex = 18; } }
    { float d = sdf_63(ray); if (d < bestDist) { bestDist = d; bestIndex = 19; } }
    { float d = sdf_67(ray); if (d < bestDist) { bestDist = d; bestIndex = 20; } }
    { float d = sdf_69(ray); if (d < bestDist) { bestDist = d; bestIndex = 21; } }
    { float d = sdf_72(ray); if (d < bestDist) { bestDist = d; bestIndex = 22; } }
    if (bestDist <= SURF_DIST * SURF_DIST_TOLERENCE) {
        collisionInfo.hit = true;
        switch (bestIndex) {
        case 0: collisionInfo.materialId = COLLISION_sdf_2; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_2(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_2(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_2(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_2(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 1: collisionInfo.materialId = COLLISION_sdf_6; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_6(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_6(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_6(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_6(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 2: collisionInfo.materialId = COLLISION_sdf_12; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_12(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_12(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_12(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_12(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 3: collisionInfo.materialId = COLLISION_sdf_16; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_16(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_16(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_16(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_16(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 4: collisionInfo.materialId = COLLISION_sdf_22; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_22(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_22(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_22(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_22(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 5: collisionInfo.materialId = COLLISION_sdf_28; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_28(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_28(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_28(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_28(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 6: collisionInfo.materialId = COLLISION_sdf_33; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_33(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_33(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_33(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_33(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 7: collisionInfo.materialId = COLLISION_sdf_37; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_37(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_37(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_37(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_37(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 8: collisionInfo.materialId = COLLISION_sdf_39; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_39(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_39(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_39(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_39(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 9: collisionInfo.materialId = COLLISION_sdf_43; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_43(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_43(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_43(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_43(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 10: collisionInfo.materialId = COLLISION_sdf_45; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_45(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_45(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_45(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_45(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 11: collisionInfo.materialId = COLLISION_sdf_47; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_47(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_47(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_47(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_47(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 12: collisionInfo.materialId = COLLISION_sdf_49; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_49(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_49(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_49(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_49(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 13: collisionInfo.materialId = COLLISION_sdf_51; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_51(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_51(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_51(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_51(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 14: collisionInfo.materialId = COLLISION_sdf_53; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_53(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_53(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_53(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_53(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 15: collisionInfo.materialId = COLLISION_sdf_55; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_55(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_55(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_55(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_55(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 16: collisionInfo.materialId = COLLISION_sdf_57; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_57(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_57(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_57(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_57(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 17: collisionInfo.materialId = COLLISION_sdf_59; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_59(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_59(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_59(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_59(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 18: collisionInfo.materialId = COLLISION_sdf_61; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_61(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_61(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_61(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_61(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 19: collisionInfo.materialId = COLLISION_sdf_63; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_63(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_63(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_63(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_63(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 20: collisionInfo.materialId = COLLISION_sdf_67; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_67(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_67(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_67(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_67(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 21: collisionInfo.materialId = COLLISION_sdf_69; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_69(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_69(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_69(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_69(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        case 22: collisionInfo.materialId = COLLISION_sdf_72; collisionInfo.surfaceNormal = normalize(vec3(1.0, -1.0, -1.0) * sdf_72(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, -1.0, 1.0) * sdf_72(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(-1.0, 1.0, -1.0) * sdf_72(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
                    + vec3(1.0) * sdf_72(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x)); break;
        }
    }

    return collisionInfo;
}

// SDF
float sdf_scene(vec3 ray) {
    return min(sdf_group_70(ray),sdf_72(ray));
}

// ----------------------------------------------------------------------------

vec3 raymarch(vec3 ro, vec3 rd) {
    float total_dist = 0.0;
int step = 0;
    for (; step < max_steps; step++) {
        vec3 p = ro + rd * total_dist;
        float dist = sdf_scene(p);

        if (dist <= SURF_DIST) {
            return vec3(0.0, 1.0 - (total_dist / float(max_dist)), float(step) / float(max_steps));
        }

        total_dist += dist;

        if (total_dist >= max_dist) {
            break;
        }
    }

    return vec3(0.0, 0.0,  float(step) / float(max_steps));
}

void main() {
    uvec2 pixelCoord = uvec2(gl_FragCoord.xy);
    vec2 uv = ((gl_FragCoord.xy) - 0.5 * screen_size) / screen_size.y;
    vec3 ray_origin = camera_position;
    vec3 fragment_direction = normalize(vec3(uv.x, uv.y, -1.0));
    vec3 ray_direction = rotateVector(fragment_direction);
    color =  vec4(raymarch(ray_origin, ray_direction), 1.0);
}
