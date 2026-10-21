#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================

#define SURF_DIST (1.0/256.0)
#define SURF_DIST_TOLERENCE 1.01
#define MAX_REFLECTION 10

// The collisions that can happen
#define COLLISION_sdf_3 0
#define COLLISION_sdf_10 1
#define COLLISION_sdf_21 1
#define COLLISION_sdf_28 1
#define COLLISION_sdf_39 2
#define COLLISION_sdf_50 2
#define COLLISION_sdf_56 1
#define COLLISION_sdf_63 1
#define COLLISION_sdf_66 3
#define COLLISION_sdf_73 4
#define COLLISION_sdf_76 4
#define COLLISION_sdf_79 4
#define COLLISION_sdf_82 4
#define COLLISION_sdf_85 4
#define COLLISION_sdf_88 5
#define COLLISION_sdf_91 6
#define COLLISION_sdf_94 7
#define COLLISION_sdf_97 1
#define COLLISION_sdf_100 1
#define COLLISION_sdf_103 1
#define COLLISION_sdf_110 8
#define COLLISION_sdf_113 8
#define COLLISION_sdf_119 9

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

// A distance function per object
float sdf_value_1(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.1, 0.0)).xz) - 4.2);
    float _t1 = (abs((ray.y - 0.1)) - 0.1);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_2(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 0.1, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.2);
    float _t12 = (ray.y - 0.1);
    float _t10 = (abs(_t12) - 0.1);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
vec3 transform_rotate_115(vec3 ray) {
    float _t2 = ((1.0 * ray.x) - (-0.0 * ray.y));
    float _t1 = ((-0.0 * ray.x) + (1.0 * ray.y));
    float _t0 = ((0.5403023 * ray.z) - (-0.84147096 * _t2));
    return vec3(((0.5403023 * _t2) + (-0.84147096 * ray.z)), ((1.0 * _t1) - (-0.0 * _t0)), ((-0.0 * _t1) + (1.0 * _t0)));
}
mat3 jacobian_rotate_116(vec3 ray) {
    return mat3(0.5403023, 0.0, -0.84147096, 0.0, 1.0, 0.0, 0.84147096, -0.0, 0.5403023);
}
float sdf_value_4(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 1.5, 0.0)).xz) - 4.0);
    float _t1 = (abs((ray.y - 1.5)) - 1.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_5(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 1.5, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.0);
    float _t12 = (ray.y - 1.5);
    float _t10 = (abs(_t12) - 1.3);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_6(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 1.5, 5.8))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_7(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 1.5, 5.8));
    vec3 _t12 = (abs(_t17) - vec3(6.0, 2.0, 5.0));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_8(vec3 ray) {
    float a = sdf_value_4(ray);
    float cutter = sdf_value_6(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_9(vec3 ray) {
    float a = sdf_value_4(ray);
    float cutter = sdf_value_6(ray);
    vec3 g_a = grad_value_5(ray);
    vec3 g_cutter = grad_value_7(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_11(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.6, 0.0)).xz) - 4.3);
    float _t1 = (abs((ray.y - 0.6)) - 0.4);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_12(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 0.6, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.3);
    float _t12 = (ray.y - 0.6);
    float _t10 = (abs(_t12) - 0.4);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_13(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.6, 0.0)).xz) - 4.0);
    float _t1 = (abs((ray.y - 0.6)) - 0.5);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_14(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 0.6, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.0);
    float _t12 = (ray.y - 0.6);
    float _t10 = (abs(_t12) - 0.5);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_modified_15(vec3 ray) {
    float a = sdf_value_11(ray);
    float cutter = sdf_value_13(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_16(vec3 ray) {
    float a = sdf_value_11(ray);
    float cutter = sdf_value_13(ray);
    vec3 g_a = grad_value_12(ray);
    vec3 g_cutter = grad_value_14(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_17(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 0.6, -5.0))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_18(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 0.6, -5.0));
    vec3 _t12 = (abs(_t17) - vec3(6.0, 2.0, 5.0));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_19(vec3 ray) {
    float a = sdf_modified_15(ray);
    float cutter = sdf_value_17(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_20(vec3 ray) {
    float a = sdf_modified_15(ray);
    float cutter = sdf_value_17(ray);
    vec3 g_a = grad_modified_16(ray);
    vec3 g_cutter = grad_value_18(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_22(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 2.9, 0.0)).xz) - 4.2);
    float _t1 = (abs((ray.y - 2.9)) - 0.15);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_23(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 2.9, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.2);
    float _t12 = (ray.y - 2.9);
    float _t10 = (abs(_t12) - 0.15);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_24(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 2.9, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_25(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 2.9, 8.2));
    vec3 _t12 = (abs(_t17) - vec3(6.0, 2.0, 5.0));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_26(vec3 ray) {
    float a = sdf_value_22(ray);
    float cutter = sdf_value_24(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_27(vec3 ray) {
    float a = sdf_value_22(ray);
    float cutter = sdf_value_24(ray);
    vec3 g_a = grad_value_23(ray);
    vec3 g_cutter = grad_value_25(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_29(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.9, 0.0)).xz) - 4.15);
    float _t1 = (abs((ray.y - 3.9)) - 0.03);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_30(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 3.9, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.15);
    float _t12 = (ray.y - 3.9);
    float _t10 = (abs(_t12) - 0.03);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_31(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.9, 0.0)).xz) - 4.09);
    float _t1 = (abs((ray.y - 3.9)) - 0.06);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_32(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 3.9, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.09);
    float _t12 = (ray.y - 3.9);
    float _t10 = (abs(_t12) - 0.06);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_modified_33(vec3 ray) {
    float a = sdf_value_29(ray);
    float cutter = sdf_value_31(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_34(vec3 ray) {
    float a = sdf_value_29(ray);
    float cutter = sdf_value_31(ray);
    vec3 g_a = grad_value_30(ray);
    vec3 g_cutter = grad_value_32(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_35(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 3.9, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_36(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 3.9, 8.2));
    vec3 _t12 = (abs(_t17) - vec3(6.0, 2.0, 5.0));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_37(vec3 ray) {
    float a = sdf_modified_33(ray);
    float cutter = sdf_value_35(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_38(vec3 ray) {
    float a = sdf_modified_33(ray);
    float cutter = sdf_value_35(ray);
    vec3 g_a = grad_modified_34(ray);
    vec3 g_cutter = grad_value_36(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_40(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.4, 0.0)).xz) - 4.15);
    float _t1 = (abs((ray.y - 3.4)) - 0.015);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_41(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 3.4, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.15);
    float _t12 = (ray.y - 3.4);
    float _t10 = (abs(_t12) - 0.015);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_42(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 3.4, 0.0)).xz) - 4.12);
    float _t1 = (abs((ray.y - 3.4)) - 0.03);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_43(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 3.4, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 4.12);
    float _t12 = (ray.y - 3.4);
    float _t10 = (abs(_t12) - 0.03);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_modified_44(vec3 ray) {
    float a = sdf_value_40(ray);
    float cutter = sdf_value_42(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_45(vec3 ray) {
    float a = sdf_value_40(ray);
    float cutter = sdf_value_42(ray);
    vec3 g_a = grad_value_41(ray);
    vec3 g_cutter = grad_value_43(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_46(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 3.4, 8.2))) - vec3(6.0, 2.0, 5.0));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_47(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 3.4, 8.2));
    vec3 _t12 = (abs(_t17) - vec3(6.0, 2.0, 5.0));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_48(vec3 ray) {
    float a = sdf_modified_44(ray);
    float cutter = sdf_value_46(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_49(vec3 ray) {
    float a = sdf_modified_44(ray);
    float cutter = sdf_value_46(ray);
    vec3 g_a = grad_modified_45(ray);
    vec3 g_cutter = grad_value_47(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float glsl_SpiralStairs_51(vec3 p, float inner, float outer, float start, float end, float height, float steps) {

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
float sdf_SpiralStairs_52(vec3 ray) {
    return glsl_SpiralStairs_51(ray, 4.0, 5.4, 1.9, 3.5, 3.05, 16.0);
}
float sdf_value_53(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 1.55, 0.0)).xz) - 5.6);
    float _t1 = (abs((ray.y - 1.55)) - 1.6);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_54(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 1.55, 0.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 5.6);
    float _t12 = (ray.y - 1.55);
    float _t10 = (abs(_t12) - 1.6);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_modified_55(vec3 ray) {
    float a = sdf_SpiralStairs_52(ray);
    float b = sdf_value_53(ray);
    return max(a, b);
}
float sdf_value_57(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 5.6, -0.8)).xz) - 3.15);
    float _t1 = (abs((ray.y - 5.6)) - 0.15);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_58(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 5.6, -0.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 3.15);
    float _t12 = (ray.y - 5.6);
    float _t10 = (abs(_t12) - 0.15);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_59(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 5.6, -0.8)).xz) - 2.95);
    float _t1 = (abs((ray.y - 5.6)) - 0.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_60(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 5.6, -0.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 2.95);
    float _t12 = (ray.y - 5.6);
    float _t10 = (abs(_t12) - 0.3);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_modified_61(vec3 ray) {
    float a = sdf_value_57(ray);
    float cutter = sdf_value_59(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_62(vec3 ray) {
    float a = sdf_value_57(ray);
    float cutter = sdf_value_59(ray);
    vec3 g_a = grad_value_58(ray);
    vec3 g_cutter = grad_value_60(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_64(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-3.1, 1.4, 0.82))) - vec3(0.8, 1.3, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_65(vec3 ray) {
    vec3 _t17 = (ray - vec3(-3.1, 1.4, 0.82));
    vec3 _t12 = (abs(_t17) - vec3(0.8, 1.3, 0.05));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_67(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.88))) - vec3(1.85, 1.05, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_68(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.8, 1.4, 0.88));
    vec3 _t12 = (abs(_t17) - vec3(1.85, 1.05, 0.05));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_69(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.88))) - vec3(1.75, 0.95, 0.25));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_70(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.8, 1.4, 0.88));
    vec3 _t12 = (abs(_t17) - vec3(1.75, 0.95, 0.25));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_71(vec3 ray) {
    float a = sdf_value_67(ray);
    float cutter = sdf_value_69(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_72(vec3 ray) {
    float a = sdf_value_67(ray);
    float cutter = sdf_value_69(ray);
    vec3 g_a = grad_value_68(ray);
    vec3 g_cutter = grad_value_70(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_74(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-0.4, 1.4, 0.88))) - vec3(0.03, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_75(vec3 ray) {
    vec3 _t17 = (ray - vec3(-0.4, 1.4, 0.88));
    vec3 _t12 = (abs(_t17) - vec3(0.03, 1.0, 0.05));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_77(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(1.0, 1.4, 0.88))) - vec3(0.03, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_78(vec3 ray) {
    vec3 _t17 = (ray - vec3(1.0, 1.4, 0.88));
    vec3 _t12 = (abs(_t17) - vec3(0.03, 1.0, 0.05));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_80(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 4.3, 2.2))) - vec3(0.04, 1.0, 0.06));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_81(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 4.3, 2.2));
    vec3 _t12 = (abs(_t17) - vec3(0.04, 1.0, 0.06));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_83(vec3 ray) {
    float _t0 = (length((ray - vec3(3.0, 0.5, 1.0)).xz) - 0.3);
    float _t1 = (abs((ray.y - 0.5)) - 0.3);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_84(vec3 ray) {
    vec2 _t9 = (ray - vec3(3.0, 0.5, 1.0)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 0.3);
    float _t12 = (ray.y - 0.5);
    float _t10 = (abs(_t12) - 0.3);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_86(vec3 ray) {
    return (length((ray - vec3(3.0, 1.05, 1.0))) - 0.35);
}
vec3 grad_value_87(vec3 ray) {
    vec3 _t1 = (ray - vec3(3.0, 1.05, 1.0));
    float _t0 = length(_t1);
    return vec3((_t1.x / _t0), (_t1.y / _t0), (_t1.z / _t0));
}
float sdf_value_89(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 0.4, 1.8)).xz) - 0.8);
    float _t1 = (abs((ray.y - 0.4)) - 0.2);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_90(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 0.4, 1.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 0.8);
    float _t12 = (ray.y - 0.4);
    float _t10 = (abs(_t12) - 0.2);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_92(vec3 ray) {
    return (length((ray - vec3(0.0, 0.85, 1.8))) - 0.2);
}
vec3 grad_value_93(vec3 ray) {
    vec3 _t1 = (ray - vec3(0.0, 0.85, 1.8));
    float _t0 = length(_t1);
    return vec3((_t1.x / _t0), (_t1.y / _t0), (_t1.z / _t0));
}
float sdf_value_95(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(-2.0, 0.45, 1.8))) - vec3(0.35, 0.15, 0.95));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_96(vec3 ray) {
    vec3 _t17 = (ray - vec3(-2.0, 0.45, 1.8));
    vec3 _t12 = (abs(_t17) - vec3(0.35, 0.15, 0.95));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_98(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(2.5, 0.45, 2.2))) - vec3(0.35, 0.15, 0.5));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_99(vec3 ray) {
    vec3 _t17 = (ray - vec3(2.5, 0.45, 2.2));
    vec3 _t12 = (abs(_t17) - vec3(0.35, 0.15, 0.5));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_101(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 4.3, -0.8)).xz) - 3.0);
    float _t1 = (abs((ray.y - 4.3)) - 1.25);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_102(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 4.3, -0.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 3.0);
    float _t12 = (ray.y - 4.3);
    float _t10 = (abs(_t12) - 1.25);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_104(vec3 ray) {
    float _t0 = (length((ray - vec3(0.0, 4.3, -0.8)).xz) - 3.05);
    float _t1 = (abs((ray.y - 4.3)) - 0.95);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_105(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 4.3, -0.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 3.05);
    float _t12 = (ray.y - 4.3);
    float _t10 = (abs(_t12) - 0.95);
    float _t4 = step(0.0, (_t7 - _t10));
    float _t0 = (1.0 - step(0.0, max(_t7, _t10)));
    vec2 _t3 = max(vec2(_t7, _t10), 0.0);
    vec2 _t2 = step(0.0, vec2(_t7, _t10));
    float _t1 = length(_t3);
    float _t11 = sign(_t12);
    float _t5 = (_t9.y / _t8);
    return vec3((((_t6 * _t4) * _t0) + (dot(_t3, (vec2(_t6, 0.0) * _t2)) / _t1)), (((_t11 * (1.0 - _t4)) * _t0) + (dot(_t3, (vec2(0.0, _t11) * _t2)) / _t1)), (((_t5 * _t4) * _t0) + (dot(_t3, (vec2(_t5, 0.0) * _t2)) / _t1)));
}
float sdf_value_106(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 4.3, 2.0))) - vec3(2.25, 1.5, 0.7));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_107(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.0, 4.3, 2.0));
    vec3 _t12 = (abs(_t17) - vec3(2.25, 1.5, 0.7));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_modified_108(vec3 ray) {
    float a = sdf_value_104(ray);
    float b = sdf_value_106(ray);
    return max(a, b);
}
vec3 grad_modified_109(vec3 ray) {
    float a = sdf_value_104(ray);
    float b = sdf_value_106(ray);
    vec3 g_a = grad_value_105(ray);
    vec3 g_b = grad_value_107(ray);
    float _t0 = step(0.0, (a - b));
    return ((vec3(0.0, 0.0, 0.0) + (_t0 * g_a)) + ((1.0 - _t0) * g_b));
}
float sdf_value_111(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.82))) - vec3(1.8, 1.0, 0.05));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_112(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.8, 1.4, 0.82));
    vec3 _t12 = (abs(_t17) - vec3(1.8, 1.0, 0.05));
    vec3 _t8 = max(_t12, 0.0);
    vec3 _t16 = sign(_t17);
    vec3 _t15 = (_t16 * vec3(1.0, 0.0, 0.0));
    vec3 _t7 = step(0.0, _t12);
    float _t6 = length(_t8);
    float _t11 = _t12.x;
    float _t10 = _t12.y;
    float _t9 = _t12.z;
    float _t5 = max(_t10, _t9);
    float _t2 = step(0.0, (_t11 - _t5));
    float _t4 = step(0.0, (_t10 - _t9));
    float _t3 = (1.0 - _t4);
    float _t1 = (1.0 - _t2);
    float _t0 = (1.0 - step(0.0, max(_t11, _t5)));
    vec3 _t14 = (_t16 * vec3(0.0, 1.0, 0.0));
    vec3 _t13 = (_t16 * vec3(0.0, 0.0, 1.0));
    return vec3(((dot(_t8, (_t15 * _t7)) / _t6) + (((_t15.x * _t2) + (((_t15.y * _t4) + (_t15.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t14 * _t7)) / _t6) + (((_t14.x * _t2) + (((_t14.y * _t4) + (_t14.z * _t3)) * _t1)) * _t0)), ((dot(_t8, (_t13 * _t7)) / _t6) + (((_t13.x * _t2) + (((_t13.y * _t4) + (_t13.z * _t3)) * _t1)) * _t0)));
}
float sdf_value_117(vec3 ray) {
    return (ray.y - 0.0);
}
vec3 grad_value_118(vec3 ray) {
    return vec3(0.0, 1.0, 0.0);
}
float sdf_3(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_1(ray);
}
float sdf_10(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_8(ray);
}
float sdf_21(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_19(ray);
}
float sdf_28(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_26(ray);
}
float sdf_39(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_37(ray);
}
float sdf_50(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_48(ray);
}
float sdf_56(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_55(ray);
}
float sdf_63(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_61(ray);
}
float sdf_66(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_64(ray);
}
float sdf_73(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_71(ray);
}
float sdf_76(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_74(ray);
}
float sdf_79(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_77(ray);
}
float sdf_82(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_80(ray);
}
float sdf_85(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_83(ray);
}
float sdf_88(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_86(ray);
}
float sdf_91(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_89(ray);
}
float sdf_94(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_92(ray);
}
float sdf_97(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_95(ray);
}
float sdf_100(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_98(ray);
}
float sdf_103(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_101(ray);
}
float sdf_110(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_modified_108(ray);
}
float sdf_113(vec3 ray) {
    ray = transform_rotate_115(ray);
    return sdf_value_111(ray);
}
float sdf_119(vec3 ray) {
    return sdf_value_117(ray);
}
float sdf_group_114(vec3 ray) {
    float bound = length(ray - vec3(-0.069910064, 2.2735043, -0.044888735)) - 6.5564427;
    if (bound > 2.1391106) {
        return bound;
    }
    return min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(sdf_3(ray), sdf_10(ray)), sdf_21(ray)), sdf_28(ray)), sdf_39(ray)), sdf_50(ray)), sdf_56(ray)), sdf_63(ray)), sdf_66(ray)), sdf_73(ray)), sdf_76(ray)), sdf_79(ray)), sdf_82(ray)), sdf_85(ray)), sdf_88(ray)), sdf_91(ray)), sdf_94(ray)), sdf_97(ray)), sdf_100(ray)), sdf_103(ray)), sdf_110(ray)), sdf_113(ray));
}

// SDF
float sdf_scene(vec3 ray) {
    return min(sdf_group_114(ray),sdf_119(ray));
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
