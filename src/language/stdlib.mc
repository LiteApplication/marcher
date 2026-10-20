// The standard library, available everywhere without an import.
// A name defined in your own file takes precedence over the one defined here.

// `position` is the center of the sphere
shape Sphere(ray p, vec3 position = (0, 0, 0), float radius = 1.0) {
    output : length(p - position) - radius
}

// `dimensions` is the full size of the box on each axis, `position` is its center
shape Box(ray p, vec3 position = (0, 0, 0), vec3 dimensions = (1, 1, 1)) {
    let q = abs(p - position) - dimensions * 0.5
    output: length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0)
}

// A vertical cylinder, `height` is its full size and `position` is its center
shape Cylinder(ray p, vec3 position = (0, 0, 0), float radius = 1.0, float height = 1.0) {
    let d = (length((p - position).xz) - radius, abs(p.y - position.y) - height * 0.5)
    output: min(max(d.x, d.y), 0.0) + length(max(d, 0.0))
}

// A plane that goes on forever, `y` is its height
shape InfinitePlane(ray p, float y = 0.0) {
    output: p.y - y
}

// A hollow cylinder, `thickness` is the width of its wall
shape Ring(ray p, vec3 position, float radius, float thickness, float height) {
    output: Cylinder(position: position, radius: radius, height: height)
        .subtract(Cylinder(position: position, radius: radius - thickness, height: height * 2.0))
}

// The transformers below move the lights too (`PointLight` and `SphereLight`), as long as their
// arguments are constants. Any other transformer is ignored by lights.

// Moves the shape by `translation`
transformer translate(ray p, vec3 translation) {
    output: p - translation
}

// Scales the shape from the origin, the same on every axis
transformer scale(ray p, float factor) {
    output: p / factor
}

// Rotates the shape around the origin, `angles` are in radians around x, then y, then z
transformer rotate(ray p, vec3 angles) {
    let s = sin(angles * -1.0)
    let c = cos(angles * -1.0)
    let around_z = (c.z * p.x - s.z * p.y, s.z * p.x + c.z * p.y, p.z)
    let around_y = (c.y * around_z.x + s.y * around_z.z, around_z.y, c.y * around_z.z - s.y * around_z.x)
    output: (around_y.x, c.x * around_y.y - s.x * around_y.z, s.x * around_y.y + c.x * around_y.z)
}

// `x_shear` is how much of y and z is added to x, `y_shear` how much of x and z is added to y...
transformer shear(ray p, vec2 x_shear = (0, 0), vec2 y_shear = (0, 0), vec2 z_shear = (0, 0)) glsl {
    return inverse(mat3(1.0, y_shear.x, z_shear.x, x_shear.x, 1.0, z_shear.y, x_shear.y, y_shear.y, 1.0)) * p;
}

// The transformers below take shapes: the shape they are applied to is the first `shape` parameter,
// the others are arguments. In the body a shape is a float, its distance at the ray, and the
// result is a new shape. `ray` can still be declared, but it is optional.

// Keeps what is inside both shapes: `Box().intersect(Sphere())`
transformer intersect(shape a, shape b) {
    output: max(a, b)
}

// Removes `cutter` from the shape: `Box().subtract(Sphere())`
transformer subtract(shape a, shape cutter) {
    output: max(a, 0 - cutter)
}

// Merges the two shapes, rounding the junction by up to `smoothness`: `Box().union_smooth(Sphere(), 0.3)`,
// or `union_smooth(Box(), Sphere(), 0.3)`
transformer union_smooth(shape a, shape b, float smoothness) {
    let k = max(smoothness, 0.000001)
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0)
    output: mix(b, a, h) - k * h * (1.0 - h)
}
