#version 460

// =========================================================================
// This file is a template that will get filled in at runtime, but it is
// included at compile time so do not forget to recompile if you  modify it.
// Also it requires double curly brackets for templates reasons
// =========================================================================


// Ray marching, scene and camera rays shared by all the shaders
// =========================================================================
// Raycasting shared by every fragment shader: the scene (objects, SDF, normals), the
// camera rays and the ray marching. The shaders only decide what to do with the hits,
// so improving the marching here improves all of them.
//
// This file is a template that will get filled in at runtime (by
// TestFragmentBuilder::raycast_definition) and then pasted in the shaders, where
// the raycast_definition placeholder is. It is included at compile time so do not forget to
// recompile if you modify it. It requires double curly brackets for templates reasons.
// =========================================================================

// The distance under which a ray is considered to have hit a surface
#define SURF_DIST (1.0/1024.0)
#define SURF_DIST_TOLERENCE ( 1.0 + (2.0 * SURF_DIST ))
// Over-relaxed sphere tracing: the rays step RELAXATION times the distance to the scene, which saves steps when
// the ray travels far from the surfaces. Where that stepped over a surface the ray goes back (see castRay).
// 1.0 is the classic sphere tracing.
#define RELAXATION 1.4
// How far a ray is moved out of the surface it just left, so it doesn't hit it again
#define NUDGE_AFTER_BOUNCE (SURF_DIST * 2)
// Same when the ray crosses the surface, it has to go further than a bounce would
#define NUDGE_AFTER_REFRACT (SURF_DIST * 4)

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
#define COLLISION_sdf_114 8
#define COLLISION_sdf_117 8
#define COLLISION_sdf_126 9

uniform int max_steps;
uniform float max_dist;
uniform vec3 camera_position;
uniform mat3 camera_rotation_mat;
uniform vec2 screen_size;

const float PI = 3.14159265359;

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
    // Set by castRay: how far the ray went from its origin, and how many steps it took
    float travelled;
    int steps;
};

vec3 rotateVector(vec3 vec) {
    return camera_rotation_mat * vec;
}

// Direction of the camera ray going through a pixel, in the same coordinates as gl_FragCoord
// (which can be moved by less than a pixel to sample inside of it). Its origin is camera_position.
vec3 cameraRayDirection(vec2 pixel) {
    vec2 uv = (pixel - 0.5 * screen_size) / screen_size.y;
    return rotateVector(normalize(vec3(uv.x, uv.y, -1.0)));
}

// The distance from p to the box from lo to hi (0 inside). An infinite side is a very big value, which
// doesn't overflow here since only the positive parts are squared.
float boxDistance(vec3 p, vec3 lo, vec3 hi) {
    return length(max(max(lo - p, p - hi), 0.0));
}

// A distance function per object, then the ones that skip it when it is far from its bounding box (see
// Scene::bounded_functions) and the ones that skip a group of objects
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
mat3 jacobian_rotate_119(vec3 ray) {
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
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
    float _t0 = (length((ray - vec3(0.0, 4.3, -0.8)).xz) - 3.02);
    float _t1 = (abs((ray.y - 4.3)) - 1.25);
    return (min(max(_t0, _t1), 0.0) + length(max(vec2(_t0, _t1), 0.0)));
}
vec3 grad_value_107(vec3 ray) {
    vec2 _t9 = (ray - vec3(0.0, 4.3, -0.8)).xz;
    float _t8 = length(_t9);
    float _t6 = (_t9.x / _t8);
    float _t7 = (_t8 - 3.02);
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
float sdf_modified_108(vec3 ray) {
    float a = sdf_value_104(ray);
    float cutter = sdf_value_106(ray);
    return max(a, (0.0 - cutter));
}
vec3 grad_modified_109(vec3 ray) {
    float a = sdf_value_104(ray);
    float cutter = sdf_value_106(ray);
    vec3 g_a = grad_value_105(ray);
    vec3 g_cutter = grad_value_107(ray);
    float _t0 = step(0.0, (a - (0.0 - cutter)));
    return ((_t0 * g_a) + ((-1.0 * (1.0 - _t0)) * g_cutter));
}
float sdf_value_110(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.0, 4.3, 2.0))) - vec3(2.25, 1.5, 0.7));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_111(vec3 ray) {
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
float sdf_modified_112(vec3 ray) {
    float a = sdf_modified_108(ray);
    float b = sdf_value_110(ray);
    return max(a, b);
}
vec3 grad_modified_113(vec3 ray) {
    float a = sdf_modified_108(ray);
    float b = sdf_value_110(ray);
    vec3 g_a = grad_modified_109(ray);
    vec3 g_b = grad_value_111(ray);
    float _t0 = step(0.0, (a - b));
    return ((_t0 * g_a) + ((1.0 - _t0) * g_b));
}
float sdf_value_115(vec3 ray) {
    vec3 _t0 = (abs((ray - vec3(0.8, 1.4, 0.86))) - vec3(1.8, 1.0, 0.02));
    return (length(max(_t0, 0.0)) + min(max(_t0.x, max(_t0.y, _t0.z)), 0.0));
}
vec3 grad_value_116(vec3 ray) {
    vec3 _t17 = (ray - vec3(0.8, 1.4, 0.86));
    vec3 _t12 = (abs(_t17) - vec3(1.8, 1.0, 0.02));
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
float sdf_value_120(vec3 ray) {
    return ray.y;
}
vec3 grad_value_121(vec3 ray) {
    return vec3(0.0, 1.0, 0.0);
}
float sdf_value_122(vec3 ray) {
    return (length(ray) - 7.0);
}
vec3 grad_value_123(vec3 ray) {
    float _t0 = length(ray);
    return vec3((ray.x / _t0), (ray.y / _t0), (ray.z / _t0));
}
float sdf_modified_124(vec3 ray) {
    float a = sdf_value_120(ray);
    float b = sdf_value_122(ray);
    return max(a, b);
}
vec3 grad_modified_125(vec3 ray) {
    float a = sdf_value_120(ray);
    float b = sdf_value_122(ray);
    vec3 g_a = grad_value_121(ray);
    vec3 g_b = grad_value_123(ray);
    float _t0 = step(0.0, (a - b));
    return ((_t0 * g_a) + ((1.0 - _t0) * g_b));
}
float sdf_3(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_1(ray);
}
float sdf_10(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_8(ray);
}
float sdf_21(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_19(ray);
}
float sdf_28(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_26(ray);
}
float sdf_39(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_37(ray);
}
float sdf_50(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_48(ray);
}
float sdf_56(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_55(ray);
}
float sdf_63(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_61(ray);
}
float sdf_66(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_64(ray);
}
float sdf_73(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_71(ray);
}
float sdf_76(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_74(ray);
}
float sdf_79(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_77(ray);
}
float sdf_82(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_80(ray);
}
float sdf_85(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_83(ray);
}
float sdf_88(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_86(ray);
}
float sdf_91(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_89(ray);
}
float sdf_94(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_92(ray);
}
float sdf_97(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_95(ray);
}
float sdf_100(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_98(ray);
}
float sdf_103(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_101(ray);
}
float sdf_114(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_modified_112(ray);
}
float sdf_117(vec3 ray) {
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    return sdf_value_115(ray);
}
float sdf_126(vec3 ray) {
    return sdf_modified_124(ray);
}
float bounded_sdf_21(vec3 ray) {
    float bound = boxDistance(ray, vec3(-2.6042295, 0.077788904, -3.966311), vec3(4.552519, 1.1223148, 4.5622754));
    if (bound > 0.05) {
        return bound;
    }
    return sdf_21(ray);
}
float bounded_sdf_39(vec3 ray) {
    float bound = boxDistance(ray, vec3(-4.488649, 3.7580678, -4.488649), vec3(4.4886494, 4.0403337, 4.4886494));
    if (bound > 0.05) {
        return bound;
    }
    return sdf_39(ray);
}
float bounded_sdf_50(vec3 ray) {
    float bound = boxDistance(ray, vec3(-4.488649, 3.2756808, -4.488649), vec3(4.4886494, 3.5240498, 4.4886494));
    if (bound > 0.05) {
        return bound;
    }
    return sdf_50(ray);
}
float bounded_sdf_56(vec3 ray) {
    float bound = boxDistance(ray, vec3(-4.761656, -0.24880879, 2.09069), vec3(3.8496318, 3.3167596, 5.653949));
    if (bound > 0.05) {
        return bound;
    }
    return sdf_56(ray);
}
float bounded_sdf_114(vec3 ray) {
    float bound = boxDistance(ray, vec3(-0.25081372, 3.263941, -1.3478901), vec3(2.503573, 5.3395114, 2.742162));
    if (bound > 0.05) {
        return bound;
    }
    return sdf_114(ray);
}
float sdf_group_118(vec3 ray) {
    float bound = length(ray - vec3(-0.069910064, 2.2735043, -0.044888735)) - 6.5564427;
    if (bound > 2.1391106) {
        return bound;
    }
    return min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(min(sdf_3(ray), sdf_10(ray)), sdf_21(ray)), sdf_28(ray)), sdf_39(ray)), sdf_50(ray)), sdf_56(ray)), sdf_63(ray)), sdf_66(ray)), sdf_73(ray)), sdf_76(ray)), sdf_79(ray)), sdf_82(ray)), sdf_85(ray)), sdf_88(ray)), sdf_91(ray)), sdf_94(ray)), sdf_97(ray)), sdf_100(ray)), sdf_103(ray)), sdf_114(ray)), sdf_117(ray));
}

// The distance to the object with that index
float objectDistance(int object, vec3 ray) {
    switch (object) {
        case 0: return sdf_3(ray);
        case 1: return sdf_10(ray);
        case 2: return sdf_21(ray);
        case 3: return sdf_28(ray);
        case 4: return sdf_39(ray);
        case 5: return sdf_50(ray);
        case 6: return sdf_56(ray);
        case 7: return sdf_63(ray);
        case 8: return sdf_66(ray);
        case 9: return sdf_73(ray);
        case 10: return sdf_76(ray);
        case 11: return sdf_79(ray);
        case 12: return sdf_82(ray);
        case 13: return sdf_85(ray);
        case 14: return sdf_88(ray);
        case 15: return sdf_91(ray);
        case 16: return sdf_94(ray);
        case 17: return sdf_97(ray);
        case 18: return sdf_100(ray);
        case 19: return sdf_103(ray);
        case 20: return sdf_114(ray);
        case 21: return sdf_117(ray);
        case 22: return sdf_126(ray);
    }
    return 1.0e30;
}

// The scene sampled on a grid before the first frame (see precompute/sdf_grid.rs), when there is one
// =========================================================================
// What the shaders read of the precomputed SDF grid (see precompute/sdf_grid.rs and shaders/sdf_grid.glsl):
//  - sdfGridBound: a lower bound of the distance to the scene, which is cheap to get far from the objects
//  - sdfGridCandidates, closestCandidate, sdfEvalCandidates: the objects that can be the closest to a point
//    (stored per cell), which are the only ones that are evaluated when close to the objects
//
// This file is a template that will get filled in at runtime (by GridInfo::glsl, which goes where
// sdf_grid_definition is in shaders/raymarch.glsl). It is included at compile time so do not forget to
// recompile if you modify it. It requires double curly brackets for templates reasons.
// It needs boxDistance and objectDistance (shaders/raymarch.glsl).
// =========================================================================

// Is there a grid, and how many 32 bit words the mask of the candidates takes
#define SDF_GRID 1
#define SDF_MASK_WORDS 1

#if SDF_GRID

uniform sampler3D sdf_grid;
uniform usampler3D sdf_cells;
const vec3 SDF_GRID_LO = vec3(-8.3544035, -8.12336, -8.3544035);
const vec3 SDF_GRID_HI = vec3(8.3544035, 6.627384, 8.3544035);
const float SDF_GRID_CELL = 0.04351252;
const ivec3 SDF_GRID_DIMS = ivec3(384, 339, 384);
// Under this lower bound the objects are evaluated, so that the ray gets to the surface at its pace
const float SDF_GRID_USE_ABOVE = 0.02175626;
// Whether every object is inside of the grid, so the distance outside is at least the one to the grid
#define SDF_GRID_OUTSIDE_EMPTY 1

// A lower bound of the distance to the scene (negative or 0 when the grid does not tell more than that).
// The texture is interpolated linearly between the centers of its texels. The distance is 1-Lipschitz, so the
// interpolation is at most 0.87 cells away from it: a full cell is removed to stay under the real distance
// (also with the imprecise weights of the hardware).
float sdfGridBound(vec3 p) {
    vec3 q = (p - SDF_GRID_LO) / (SDF_GRID_HI - SDF_GRID_LO);
    if (any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) {
#if SDF_GRID_OUTSIDE_EMPTY
        return boxDistance(p, SDF_GRID_LO, SDF_GRID_HI);
#else
        return 0.0;
#endif
    }
    return textureLod(sdf_grid, q, 0.0).r - SDF_GRID_CELL;
}

// The objects that can be the closest to p (one bit each, the object i is the bit i % 32 of the word i / 32),
// false outside of the grid
bool sdfGridCandidates(vec3 p, out uvec4 mask) {
    vec3 q = (p - SDF_GRID_LO) / (SDF_GRID_HI - SDF_GRID_LO);
    if (any(lessThan(q, vec3(0.0))) || any(greaterThan(q, vec3(1.0)))) {
        mask = uvec4(0u);
        return false;
    }
    mask = texelFetch(sdf_cells, min(ivec3(q * vec3(SDF_GRID_DIMS)), SDF_GRID_DIMS - 1), 0);
    return true;
}

#else

// Without the grid nothing is known, so the objects are all evaluated
const float SDF_GRID_USE_ABOVE = 0.0;

float sdfGridBound(vec3 p) {
    return 0.0;
}

bool sdfGridCandidates(vec3 p, out uvec4 mask) {
    mask = uvec4(0u);
    return false;
}

#endif

#if SDF_GRID && SDF_MASK_WORDS > 0

// The exact distance to the closest of the candidates, which is the one of the scene
float sdfEvalCandidates(vec3 ray, uvec4 mask) {
    float d = 1.0e30;
    for (int word = 0; word < SDF_MASK_WORDS; word++) {
        uint bits = mask[word];
        while (bits != 0u) {
            int object = 32 * word + findLSB(bits);
            bits &= bits - 1u;
            d = min(d, objectDistance(object, ray));
        }
    }
    return d;
}

// Same, and also gives the closest object. Ties go to the first object.
void closestCandidate(vec3 ray, uvec4 mask, out float bestDist, out int bestIndex) {
    bestDist = 1.0e30;
    bestIndex = 0;
    for (int word = 0; word < SDF_MASK_WORDS; word++) {
        uint bits = mask[word];
        while (bits != 0u) {
            int object = 32 * word + findLSB(bits);
            bits &= bits - 1u;
            float d = objectDistance(object, ray);
            if (d < bestDist) {
                bestDist = d;
                bestIndex = object;
            }
        }
    }
}

#else

float sdfEvalCandidates(vec3 ray, uvec4 mask) {
    return 0.0;
}

void closestCandidate(vec3 ray, uvec4 mask, out float bestDist, out int bestIndex) {
    bestDist = 1.0e30;
    bestIndex = 0;
}

#endif


// A normal function per object
#define NORMAL_CALCULATION_VECTOR vec2(0.001, 0.0)
vec3 normal_sdf_3_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_3(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_3(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_3(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_3(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_3(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_2(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_3_estimated(start);
}
vec3 normal_sdf_10(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_10(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_10(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_10(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_10(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_21(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_21(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_21(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_21(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_21(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_28(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_28(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_28(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_28(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_28(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_39(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_39(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_39(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_39(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_39(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_50(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_50(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_50(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_50(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_50(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_56(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_56(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_56(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_56(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_56(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_63_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_63(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_63(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_63(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_63(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_63(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_modified_62(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_63_estimated(start);
}
vec3 normal_sdf_66_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_66(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_66(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_66(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_66(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_66(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_65(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_66_estimated(start);
}
vec3 normal_sdf_73(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_73(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_73(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_73(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_73(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_76_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_76(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_76(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_76(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_76(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_76(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_75(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_76_estimated(start);
}
vec3 normal_sdf_79_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_79(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_79(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_79(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_79(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_79(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_78(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_79_estimated(start);
}
vec3 normal_sdf_82_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_82(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_82(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_82(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_82(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_82(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_81(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_82_estimated(start);
}
vec3 normal_sdf_85_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_85(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_85(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_85(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_85(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_85(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_84(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_85_estimated(start);
}
vec3 normal_sdf_88_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_88(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_88(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_88(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_88(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_88(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_87(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_88_estimated(start);
}
vec3 normal_sdf_91_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_91(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_91(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_91(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_91(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_91(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_90(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_91_estimated(start);
}
vec3 normal_sdf_94_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_94(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_94(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_94(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_94(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_94(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_93(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_94_estimated(start);
}
vec3 normal_sdf_97_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_97(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_97(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_97(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_97(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_97(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_96(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_97_estimated(start);
}
vec3 normal_sdf_100_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_100(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_100(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_100(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_100(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_100(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_99(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_100_estimated(start);
}
vec3 normal_sdf_103_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_103(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_103(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_103(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_103(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_103(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_102(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_103_estimated(start);
}
vec3 normal_sdf_114(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_114(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_114(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_114(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_114(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_117_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_117(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_117(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_117(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_117(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_117(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    jacobian = jacobian * jacobian_rotate_119(ray);
    ray = vec3(((0.5403023 * ray.x) + (-0.84147096 * ray.z)), ray.y, ((0.5403023 * ray.z) - (-0.84147096 * ray.x)));
    vec3 g = jacobian * grad_value_116(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_117_estimated(start);
}
vec3 normal_sdf_126_estimated(vec3 ray) {
    return normalize(vec3(1.0, -1.0, -1.0) * sdf_126(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * sdf_126(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * sdf_126(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * sdf_126(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}
vec3 normal_sdf_126(vec3 ray) {
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
    vec3 g = jacobian * grad_modified_125(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : normal_sdf_126_estimated(start);
}

// The material and the normal of the closest object (the normal only when withNormal is set, it is not
// needed to know what a ray went through)
CollisionInfo getCollision(vec3 ray, vec3 rd, bool withNormal) {
    CollisionInfo collisionInfo;

    // Default values if we miss everything
    collisionInfo.hit = false;
    collisionInfo.materialId = 0u;
    collisionInfo.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collisionInfo.hitPoint = ray;
    collisionInfo.viewDir = -rd;
    collisionInfo.travelled = 0.0;
    collisionInfo.steps = 0;

    float bestDist = 1.0e30;
    int bestIndex = 0;
    uvec4 mask;
    if (sdfGridCandidates(ray, mask)) {
        closestCandidate(ray, mask, bestDist, bestIndex);
    }
#if !(SDF_GRID && SDF_GRID_OUTSIDE_EMPTY)
    else {
        { float d = sdf_3(ray); if (d < bestDist) { bestDist = d; bestIndex = 0; } }
        { float d = sdf_10(ray); if (d < bestDist) { bestDist = d; bestIndex = 1; } }
        { float d = sdf_21(ray); if (d < bestDist) { bestDist = d; bestIndex = 2; } }
        { float d = sdf_28(ray); if (d < bestDist) { bestDist = d; bestIndex = 3; } }
        { float d = sdf_39(ray); if (d < bestDist) { bestDist = d; bestIndex = 4; } }
        { float d = sdf_50(ray); if (d < bestDist) { bestDist = d; bestIndex = 5; } }
        { float d = sdf_56(ray); if (d < bestDist) { bestDist = d; bestIndex = 6; } }
        { float d = sdf_63(ray); if (d < bestDist) { bestDist = d; bestIndex = 7; } }
        { float d = sdf_66(ray); if (d < bestDist) { bestDist = d; bestIndex = 8; } }
        { float d = sdf_73(ray); if (d < bestDist) { bestDist = d; bestIndex = 9; } }
        { float d = sdf_76(ray); if (d < bestDist) { bestDist = d; bestIndex = 10; } }
        { float d = sdf_79(ray); if (d < bestDist) { bestDist = d; bestIndex = 11; } }
        { float d = sdf_82(ray); if (d < bestDist) { bestDist = d; bestIndex = 12; } }
        { float d = sdf_85(ray); if (d < bestDist) { bestDist = d; bestIndex = 13; } }
        { float d = sdf_88(ray); if (d < bestDist) { bestDist = d; bestIndex = 14; } }
        { float d = sdf_91(ray); if (d < bestDist) { bestDist = d; bestIndex = 15; } }
        { float d = sdf_94(ray); if (d < bestDist) { bestDist = d; bestIndex = 16; } }
        { float d = sdf_97(ray); if (d < bestDist) { bestDist = d; bestIndex = 17; } }
        { float d = sdf_100(ray); if (d < bestDist) { bestDist = d; bestIndex = 18; } }
        { float d = sdf_103(ray); if (d < bestDist) { bestDist = d; bestIndex = 19; } }
        { float d = sdf_114(ray); if (d < bestDist) { bestDist = d; bestIndex = 20; } }
        { float d = sdf_117(ray); if (d < bestDist) { bestDist = d; bestIndex = 21; } }
        { float d = sdf_126(ray); if (d < bestDist) { bestDist = d; bestIndex = 22; } }
    }
#endif
    if (bestDist <= SURF_DIST * SURF_DIST_TOLERENCE) {
        collisionInfo.hit = true;
        switch (bestIndex) {
        case 0: collisionInfo.materialId = COLLISION_sdf_3; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_3(ray); } break;
        case 1: collisionInfo.materialId = COLLISION_sdf_10; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_10(ray); } break;
        case 2: collisionInfo.materialId = COLLISION_sdf_21; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_21(ray); } break;
        case 3: collisionInfo.materialId = COLLISION_sdf_28; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_28(ray); } break;
        case 4: collisionInfo.materialId = COLLISION_sdf_39; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_39(ray); } break;
        case 5: collisionInfo.materialId = COLLISION_sdf_50; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_50(ray); } break;
        case 6: collisionInfo.materialId = COLLISION_sdf_56; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_56(ray); } break;
        case 7: collisionInfo.materialId = COLLISION_sdf_63; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_63(ray); } break;
        case 8: collisionInfo.materialId = COLLISION_sdf_66; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_66(ray); } break;
        case 9: collisionInfo.materialId = COLLISION_sdf_73; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_73(ray); } break;
        case 10: collisionInfo.materialId = COLLISION_sdf_76; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_76(ray); } break;
        case 11: collisionInfo.materialId = COLLISION_sdf_79; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_79(ray); } break;
        case 12: collisionInfo.materialId = COLLISION_sdf_82; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_82(ray); } break;
        case 13: collisionInfo.materialId = COLLISION_sdf_85; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_85(ray); } break;
        case 14: collisionInfo.materialId = COLLISION_sdf_88; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_88(ray); } break;
        case 15: collisionInfo.materialId = COLLISION_sdf_91; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_91(ray); } break;
        case 16: collisionInfo.materialId = COLLISION_sdf_94; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_94(ray); } break;
        case 17: collisionInfo.materialId = COLLISION_sdf_97; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_97(ray); } break;
        case 18: collisionInfo.materialId = COLLISION_sdf_100; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_100(ray); } break;
        case 19: collisionInfo.materialId = COLLISION_sdf_103; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_103(ray); } break;
        case 20: collisionInfo.materialId = COLLISION_sdf_114; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_114(ray); } break;
        case 21: collisionInfo.materialId = COLLISION_sdf_117; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_117(ray); } break;
        case 22: collisionInfo.materialId = COLLISION_sdf_126; if (withNormal) { collisionInfo.surfaceNormal = normal_sdf_126(ray); } break;
        }
    }

    return collisionInfo;
}

// SDF
float sdf_scene(vec3 ray) {
    // Inside of the precomputed grid, the objects that cannot be the closest are skipped: the result is the same
    uvec4 candidates;
    if (sdfGridCandidates(ray, candidates)) {
        return sdfEvalCandidates(ray, candidates);
    }
    return min(sdf_group_118(ray),sdf_126(ray));
}

// Same as sdf_scene, but far from the bounding box of an object (see Scene::bounded_functions) the distance
// to the box is given instead of the one of the object. It is only a lower bound, so it is good to march
// with but not to measure how close a ray passes to something, like the soft shadows do.
float sdf_scene_bounded(vec3 ray) {
    // Far from everything the precomputed grid gives a lower bound without evaluating any object
    float grid = sdfGridBound(ray);
    if (grid > SDF_GRID_USE_ABOVE) {
        return grid;
    }
    // Close to something, only the objects that can be the closest from here (precomputed per cell)
    uvec4 candidates;
    if (sdfGridCandidates(ray, candidates)) {
        return sdfEvalCandidates(ray, candidates);
    }
#if SDF_GRID && SDF_GRID_OUTSIDE_EMPTY
    // Outside of the grid, which is padded around the objects: nothing is closer than the grid (and a little more)
    return max(grid, SDF_GRID_CELL);
#else
    return min(sdf_group_118(ray),sdf_126(ray));
#endif
}

// Marches from ro along rd (normalized) until a surface is hit, giving up after maxSteps steps or maxDistance.
// Inside of a transparent material the SDF is negative, so we march on its opposite. The normal of the
// collision always faces the ray, whichever side of the surface it comes from.
// On a miss, only collision.travelled and collision.steps are meaningful (travelled >= max_dist when the ray
// left the scene, otherwise it ran out of steps).
bool castRayLimited(vec3 ro, vec3 rd, bool inside, int maxSteps, float maxDistance, bool withNormal, out CollisionInfo collision) {
    float total_dist = 0.0;
    // The distance of the previous step, and how far it went (more than that distance while relaxed)
    float prevDist = 0.0;
    float stepLength = 0.0;
    float omega = RELAXATION;
    int i = 0;
    for (; i < maxSteps; i++) {
        vec3 p = ro + rd * total_dist;
        float dist = inside ? -sdf_scene_bounded(p) : sdf_scene_bounded(p);

        // The spheres of the two last points must overlap, or a surface could have been stepped over:
        // then go back and continue from the previous point, without relaxation from now on
        if (omega > 1.0 && dist + prevDist < stepLength) {
            total_dist += prevDist - stepLength;
            omega = 1.0;
            prevDist = 0.0;
            stepLength = 0.0;
            continue;
        }

        if (dist <= SURF_DIST) {
            collision = getCollision(p, rd, withNormal);
            collision.hit = true;
            // Facing the ray: from inside of a transparent material its own surface is seen from the back, but
            // an opaque object it contains is seen from the front
            if (dot(collision.surfaceNormal, rd) > 0.0) {
                collision.surfaceNormal = -collision.surfaceNormal;
            }
            collision.travelled = total_dist;
            collision.steps = i;
            return true;
        }

        prevDist = dist;
        stepLength = dist * omega;
        total_dist += stepLength;

        if (total_dist >= maxDistance) {
            break;
        }
    }
    collision.hit = false;
    collision.materialId = 0u;
    collision.surfaceNormal = vec3(0.0, 1.0, 0.0);
    collision.hitPoint = ro + rd * total_dist;
    collision.viewDir = -rd;
    collision.travelled = total_dist;
    collision.steps = i;
    return false;
}

bool castRay(vec3 ro, vec3 rd, bool inside, int maxSteps, out CollisionInfo collision) {
    return castRayLimited(ro, rd, inside, maxSteps, max_dist, true, collision);
}

// Is there nothing between ro and the point at distance maxDist along rd (normalized)
bool unoccluded(vec3 ro, vec3 rd, float maxDist) {
    float t = 0.0;
    float prevDist = 0.0;
    float stepLength = 0.0;
    float omega = RELAXATION;
    for (int i = 0; i < max_steps; i++) {
        float dist = sdf_scene_bounded(ro + rd * t);
        // Went through something: go back and continue without relaxation (see castRay)
        if (omega > 1.0 && dist + prevDist < stepLength) {
            t += prevDist - stepLength;
            omega = 1.0;
            prevDist = 0.0;
            stepLength = 0.0;
            continue;
        }
        if (dist <= SURF_DIST) {
            return false;
        }
        prevDist = dist;
        stepLength = dist * omega;
        t += stepLength;
        if (t >= maxDist) {
            return true;
        }
    }
    return false;
}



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
uniform int max_reflection;
// Limits for the rays that transparent surfaces split in two, clamped to the *_CAP defines
uniform int max_rays;
uniform int ray_stack_size;
// The emissive spheres of the scene, used as lights (NUM_LIGHTS and the LIGHT_* arrays)
#define NUM_LIGHTS 1
const vec3 LIGHT_POSITIONS[1] = vec3[1](vec3(1.5146477,0.85,0.9725441));
const vec3 LIGHT_EMISSIONS[1] = vec3[1](vec3(2.001,0.777,0.036));
const float LIGHT_RADII[1] = float[1](0.2);
// A sphere that contains everything that can throw a shadow (SCENE_BOUNDED tells if it is known)
#define SCENE_BOUNDED 1
const vec3 SCENE_CENTER = vec3(-0.028139904, 0.9151213, -0.018068423);
const float SCENE_RADIUS = 7.9157324;
uniform float shadow_softness;
// Scales the power of all the lights
uniform float light_power;
// Hour of the day in [0, 24): the sun rises at 6 (+x), is at its highest at 12 and sets at 18 (-x)
uniform float time_of_day;
// Scales the power of the sun, the directional light
uniform float sun_intensity;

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




//const Material MATERIAL_LIST[...] = ...
const Material MATERIAL_LIST[10] = Material[10](Material(vec3(0.62, 0.45, 0.3), 0.0, 0.7, 1.4, vec3(0, 0, 0), 0.0),Material(vec3(0.9, 0.9, 0.9), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.913, 0.921, 0.925), 1.0, 0.25, 1.0, vec3(0, 0, 0), 0.0),Material(vec3(0.55, 0.25, 0.17), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.02, 0.02, 0.02), 0.5, 0.4, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.1, 0.3, 0.1), 0.0, 0.9, 1.5, vec3(0, 0, 0), 0.0),Material(vec3(0.05, 0.05, 0.05), 0.0, 0.85, 1.0, vec3(0, 0, 0), 0.0),Material(vec3(0.667, 0.259, 0.012), 0.0, 1.0, 1.0, vec3(2.001, 0.777, 0.036), 0.0),Material(vec3(1, 1, 1), 0.0, 0.02, 1.2, vec3(0, 0, 0), 1.0),Material(vec3(0.12, 0.25, 0.08), 0.0, 1.0, 1.45, vec3(0, 0, 0), 0.0));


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

// Normal of a random microfacet, the rougher the surface the further it can be from N.
// Used to scatter the rays going through or bouncing off rough glass.
vec3 roughNormal(vec3 N, float roughness, vec3 rd) {
    float alpha = roughness * roughness;
    vec3 Nm = normalize(mix(N, cosineWeightedSample(N), alpha));
    // A microfacet facing away from the ray can't be hit
    return dot(rd, Nm) < 0.0 ? Nm : N;
}





// Shamelessly yoinked from https://learnopengl.com/PBR/Lighting
// ----------------------------------------------------------------------------
float DistributionGGX(vec3 N, vec3 H, float roughness)
{
    float a = roughness*roughness;
    float a2 = a*a;
    float NdotH = max(dot(N, H), 0.0);
    float NdotH2 = NdotH*NdotH;

    float nom   = a2;
    float denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;

    return nom / denom;
}

float GeometrySchlickGGX(float NdotV, float roughness)
{
    float r = (roughness + 1.0);
    float k = (r*r) / 8.0;

    float nom   = NdotV;
    float denom = NdotV * (1.0 - k) + k;

    return nom / denom;
}

float GeometrySmith(vec3 N, vec3 V, vec3 L, float roughness)
{
    float NdotV = max(dot(N, V), 0.0);
    float NdotL = max(dot(N, L), 0.0);
    float ggx2 = GeometrySchlickGGX(NdotV, roughness);
    float ggx1 = GeometrySchlickGGX(NdotL, roughness);

    return ggx1 * ggx2;
}

// Reflectance of a dielectric at normal incidence, from its index of refraction (air being 1.0)
float iorToF0(float ior) {
    float r = (ior - 1.0) / (ior + 1.0);
    return r * r;
}

// Fresnel reflectance of an interface between air and a transparent material (Schlick approximation).
// N faces the ray, inside tells if the ray is currently travelling inside of the material.
// Also gives the refracted direction, the reflectance is 1.0 on total internal reflection.
float dielectricFresnel(vec3 rd, vec3 N, float ior, bool inside, out vec3 refractDir) {
    float eta = inside ? ior : 1.0 / ior;
    refractDir = refract(rd, N, eta);
    if (dot(refractDir, refractDir) == 0.0) {
        return 1.0;
    }
    // Schlick is only valid with the angle on the less dense side
    float cosTheta = inside ? dot(refractDir, -N) : dot(-rd, N);
    float F0 = iorToF0(ior);
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

vec3 fresnelSchlick(float cosTheta, vec3 F0)
{
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

// Frankensteining pieces of the learnopengl code for my purposes
vec3 evaluateBRDF(Material mat,vec3 N,vec3 V, vec3 lightDir,vec3 lightRadiance, vec3 F0){
    vec3 H = normalize(V + lightDir);
    float NdotL = dot(N, lightDir);

    if (NdotL <= 0.0) { // let's not calculate anything if the surface faces away from the light
        return vec3(0.0);
    }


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

}
// ----------------------------------------------------------------------------




// Soft shadow from the SDF, returns 0 when fully shadowed and 1 when fully lit.
// The smaller the SDF gets relative to the distance travelled, the closer we are to an edge.
// maxSteps is the most steps the shadow ray can take, fewer is cheaper but can cut long shadows short.
float softShadow(vec3 ro, vec3 rd, float maxT, int maxSteps) {
    float lit = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    float previousH = 1.0e20;
    for (int i = 0; i < maxSteps && t < maxT; i++) {
        float h = sdf_scene(ro + rd * t);
        if (h <= SURF_DIST) {
            return 0.0;
        }
        // The closest point to the occluder is usually between two samples, and taking the sample as it is
        // makes visible bands in the penumbra. The distance of the previous sample tells where it really was
        float y = h * h / (2.0 * previousH);
        if (y >= h) {
            y = 0.0;
        }
        float closest = sqrt(h * h - y * y);
        lit = min(lit, shadow_softness * closest / max(t - y, 1.0e-4));
        previousH = h;
        t += max(h, SHADOW_MIN_STEP + SHADOW_MIN_STEP_GROWTH * t);
    }
    return clamp(lit, 0.0, 1.0);
}

// Soft shadow for a light with a size, from https://iquilezles.org/articles/rmshadows/ ("inner penumbra" version).
// w is the size of the light as seen from the surface (radius / distance). The march also goes through occluders,
// which gives the inner part of the penumbra, and the result is remapped with a smoothstep from [-1, 1] to [0, 1].
// maxSteps is the most steps the shadow ray can take, see softShadow.
float softShadowLarge(vec3 ro, vec3 rd, float maxT, float w, int maxSteps) {
    float res = 1.0;
    float t = NUDGE_AFTER_BOUNCE;
    for (int i = 0; i < maxSteps && t < maxT; i++) {
        float h = sdf_scene(ro + rd * t);
        res = min(res, h / (w * t));
        t += clamp(h, SHADOW_MIN_STEP + SHADOW_MIN_STEP_GROWTH * t, 0.5);
        if (res < -1.0) {
            break;
        }
    }
    res = clamp(res, -1.0, 1.0);
    return 0.25 * (1.0 + res) * (1.0 + res) * (2.0 - res);
}

// How far a shadow ray should go. The light is part of the SDF, so near its surface h/t gets tiny
// and would darken the penumbra with banding. Stopping when h/t is still >= 1/shadow_softness avoids that,
// at the cost of ignoring occluders in the last 1/shadow_softness of the way to the light.
float shadowMaxDist(float distToLight, float lightRadius) {
    return distToLight - lightRadius - distToLight / shadow_softness;
}

// Same as above for softShadowLarge: the light's own sphere would give h / (w * t) < 1 past this distance
float largeLightMaxDist(float distToLight, float lightRadius) {
    return 0.9 * distToLight * (distToLight - lightRadius) / (distToLight + lightRadius);
}

// Direction pointing towards the sun
vec3 sunDirection() {
    float angle = (time_of_day - 6.0) / 24.0 * 2.0 * PI;
    return normalize(vec3(cos(angle), sin(angle), 0.3));
}

// How much of the daylight there is, 0 at night and 1 in the day
float dayAmount(vec3 sunDir) {
    return smoothstep(-0.1, 0.25, sunDir.y);
}

// Color of the sunlight: orange close to the horizon, whiter higher up, and gone once the sun is down
vec3 sunColor(vec3 sunDir) {
    vec3 tint = mix(vec3(1.0, 0.4, 0.12), vec3(1.0, 0.95, 0.85), smoothstep(0.0, 0.5, sunDir.y));
    return tint * smoothstep(-0.05, 0.1, sunDir.y);
}

// Color of the sky in a direction, with a gradient, a glow around the sun at dusk and dawn, and the sun itself
// taken from an old project
vec3 skyColor(vec3 rd) {
    vec3 sunDir = sunDirection();
    float day = dayAmount(sunDir);
    float h = pow(clamp(rd.y, 0.0, 1.0), 0.5);
    vec3 daySky = mix(vec3(0.6, 0.75, 0.9), vec3(0.2, 0.42, 0.85), h);
    vec3 nightSky = mix(vec3(0.03, 0.04, 0.08), vec3(0.005, 0.008, 0.025), h);
    vec3 sky = mix(nightSky, daySky, day);

    float towardsSun = max(dot(rd, sunDir), 0.0);
    float twilight = 1.0 - smoothstep(0.0, 0.4, abs(sunDir.y));
    sky += vec3(1.0, 0.4, 0.15) * pow(towardsSun, 6.0) * twilight * 0.8;
    if (sunDir.y > -0.05) {
        sky += sunColor(sunDir) * smoothstep(0.9995, 0.9998, towardsSun) * 10.0;
    }
    return sky;
}

// Light coming from the whole sky: bright and bluish in the day, a dim moonlit blue at night,
// and warmer at dusk and dawn
vec3 ambientLight() {
    vec3 sunDir = sunDirection();
    float day = dayAmount(sunDir);
    float twilight = 1.0 - smoothstep(0.0, 0.4, abs(sunDir.y));
    vec3 dayAmbient = vec3(0.6, 0.75, 0.95) * 0.2;
    vec3 nightAmbient = vec3(0.1, 0.13, 0.25) * 0.03;
    vec3 ambient = mix(nightAmbient, dayAmbient, day);
    ambient += vec3(1.0, 0.5, 0.25) * 0.04 * twilight * day;
    return ambient;
}

// How far a shadow ray going from ro towards rd can meet something: no further than the far side of the scene
float shadowRayLength(vec3 ro, vec3 rd) {
#if SCENE_BOUNDED
    return min(max_dist, max(dot(SCENE_CENTER - ro, rd) + SCENE_RADIUS, 0.0));
#else
    return max_dist;
#endif
}

// Light of the sun reaching the surface, it is far enough for its rays to be parallel.
// `traceShadows` is false when the shadow doesn't matter enough to be worth tracing.
vec3 sunLighting(Material mat, CollisionInfo hit, vec3 F0, bool traceShadows, int shadowSteps) {
    vec3 sunDir = sunDirection();
    vec3 radiance = sunColor(sunDir) * sun_intensity;
    if (dot(hit.surfaceNormal, sunDir) <= 0.0 || dot(radiance, radiance) == 0.0) {
        return vec3(0.0);
    }
    vec3 shadowOrigin = hit.hitPoint + hit.surfaceNormal * NUDGE_AFTER_BOUNCE;
    float visibility = traceShadows ? softShadow(shadowOrigin, sunDir, shadowRayLength(shadowOrigin, sunDir), shadowSteps) : 1.0;
    return visibility * evaluateBRDF(mat, hit.surfaceNormal, hit.viewDir, sunDir, radiance, F0);
}

// Light of every point light reaching the surface, with inverse square falloff and shadows
// `weight` is how much of the final color the ray that hit the surface is responsible for, and `depth` the number of surfaces it hit before
vec3 directLighting(Material mat, CollisionInfo hit, vec3 F0, vec3 weight, int depth) {
    bool traceShadows = max(weight.x, max(weight.y, weight.z)) >= MIN_SHADOW_WEIGHT;
    bool secondary = depth > 0;
    int shadowSteps = secondary ? SHADOW_STEPS_SECONDARY : SHADOW_STEPS;
    int largeShadowSteps = secondary ? LARGE_SHADOW_STEPS_SECONDARY : LARGE_SHADOW_STEPS;
    vec3 total = sunLighting(mat, hit, F0, traceShadows, shadowSteps);
    for (int l = 0; l < NUM_LIGHTS; l++) {
        vec3 toLight = LIGHT_POSITIONS[l] - hit.hitPoint;
        float distToLight = length(toLight);
        vec3 lightDir = toLight / distToLight;
        if (dot(hit.surfaceNormal, lightDir) <= 0.0) {
            continue;
        }
        // The light is a sphere of radiance LIGHT_EMISSIONS, seen from afar its intensity is that radiance times its projected area
        // A point light (radius 0) has no area, its emission is its intensity
        float lightArea = LIGHT_RADII[l] > 0.0 ? PI * LIGHT_RADII[l] * LIGHT_RADII[l] : 1.0;
        vec3 radiance = LIGHT_EMISSIONS[l] * lightArea * light_power / (distToLight * distToLight);
        vec3 shadowOrigin = hit.hitPoint + hit.surfaceNormal * NUDGE_AFTER_BOUNCE;
        float visibility = 1.0;
        if (!traceShadows) {
            // not worth a shadow ray
        } else if (LIGHT_RADII[l] > 0.0) {
            visibility = softShadowLarge(shadowOrigin, lightDir, largeLightMaxDist(distToLight, LIGHT_RADII[l]), LIGHT_RADII[l] / distToLight, largeShadowSteps);
        } else {
            visibility = softShadow(shadowOrigin, lightDir, shadowMaxDist(distToLight, LIGHT_RADII[l]), shadowSteps);
        }
        if (visibility > 0.0) {
            total += visibility * evaluateBRDF(mat, hit.surfaceNormal, hit.viewDir, lightDir, radiance, F0);
        }
    }
    return total;
}

// A ray waiting to be traced, transparent surfaces split a ray in a reflected one and a refracted one
struct Ray {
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
};

// Marches a ray until it hits a surface
bool marchRay(Ray ray, out CollisionInfo collision) {
    int steps = ray.depth > 0 ? min(max_steps, MAX_STEPS_SECONDARY) : max_steps;
    return castRay(ray.origin, ray.direction, ray.inside, steps, collision);
}

vec3 raymarch(vec3 ro, vec3 rd) {
    vec3 finalColor = vec3(0.0);

    // The sky above lights the scene softly from every direction, the time of day defines how much
    vec3 ambientRadiance = ambientLight();

    Ray stack[RAY_STACK_SIZE_CAP];
    int stackLimit = min(ray_stack_size, RAY_STACK_SIZE_CAP);
    int stackSize = 0;
    stack[stackSize++] = Ray(ro, rd, vec3(1.0), false, 0, 0);

    for (int traced = 0; traced < min(max_rays, MAX_RAYS_CAP) && stackSize > 0; traced++) {
        Ray ray = stack[--stackSize];
        CollisionInfo collision;

        // If this ray missed everything, add the sky color multiplied
        // by the light it carries, and move on to the next ray.
        if (!marchRay(ray, collision)) {
            finalColor += ray.weight * skyColor(ray.direction);
            continue;
        }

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
        if (T > 0.0) {
            // Rough glass scatters the rays, using a random microfacet normal
            vec3 Nm = roughNormal(N, mat.roughness, ray.direction);
            float Fd = dielectricFresnel(ray.direction, Nm, mat.ior, ray.inside, refractDir);
            if (Fd < 1.0 && dot(refractDir, N) >= 0.0) {
                // the microfacet sent it the wrong way
                Nm = N;
                Fd = dielectricFresnel(ray.direction, N, mat.ior, ray.inside, refractDir);
            }
            reflectDir = reflect(ray.direction, Nm);
            if (dot(reflectDir, N) <= 0.0) {
                reflectDir = reflect(ray.direction, N);
            }
            reflectWeight = mix(reflectWeight, vec3(Fd), T);
            refractWeight = T * (1.0 - Fd) * mat.albedo;
        }

        if (ray.depth + 1 >= max_reflection) {
            continue;
        }

        // If there is not enough light left for a ray we drop it
        vec3 reflected = ray.weight * reflectWeight;
        bool tooManyInternalBounces = ray.inside && ray.internalBounces >= MAX_INTERNAL_BOUNCES;
        if (!tooManyInternalBounces && dot(reflected, reflected) >= MIN_RAY_WEIGHT * MIN_RAY_WEIGHT && stackSize < stackLimit) {
            stack[stackSize++] = Ray(collision.hitPoint + N * NUDGE_AFTER_BOUNCE, reflectDir, reflected, ray.inside, ray.depth + 1, ray.inside ? ray.internalBounces + 1 : 0);
        }
        vec3 refracted = ray.weight * refractWeight;
        if (dot(refracted, refracted) >= MIN_RAY_WEIGHT * MIN_RAY_WEIGHT && stackSize < stackLimit) {
            // Cross the surface, further than a bounce would so we don't hit it again
            stack[stackSize++] = Ray(collision.hitPoint - N * NUDGE_AFTER_REFRACT, refractDir, refracted, !ray.inside, ray.depth + 1, ray.internalBounces);
        }
    }

    return finalColor;
}

void main() {
    rngState = pcgHash(uint(gl_FragCoord.x) + uint(gl_FragCoord.y) * uint(screen_size.x));
    vec3 ray_origin = camera_position;
    vec3 ray_direction = cameraRayDirection(gl_FragCoord.xy);
    color = vec4(raymarch(ray_origin, ray_direction), 1.0);
}
