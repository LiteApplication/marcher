// A function returns a value and can be used inside any expression, including other functions.
// It can take int/float/vec2/vec3/vec4 parameters (with defaults), and use `let` before its single `output`.
// Functions cannot be recursive.
function diameterToRadius(float diameter) float {
    output: diameter / 2
}

function cubeDiagonal(float side, float scale = 1.0) float {
    let squared = side * side
    output: sqrt(3 * squared) * scale // glsl functions like sqrt, max, length... are available
}

// Box and Sphere come from the standard library
shape SmoothCubeSphere(vec3 sphereOffset, float cubeSize, float sphereDiameter, float unionSmooth = 0.1) {
    let cube = Box(
        dimensions: (cubeSize, cubeSize, cubeSize)
    )

    let sphere = Sphere(
        position: sphereOffset,
        radius: diameterToRadius(sphereDiameter)
    )

    output: union_smooth(cube, sphere, unionSmooth)
}


// Custom glsl shapes have to define a "ray" parameter
shape Link(ray p, float le, float r1, float r2) glsl {
    vec3 q = vec3( p.x, max(abs(p.y)-le,0.0), p.z );
    return length(vec2(length(q.xy)-r1,q.z)) - r2;
}

// A transformer can be applied to a shape, and modify the ray vector
// glsl functions without a return statement will be treated as inline
transformer translate(ray p, vec3 translation) {
    output: p - translation
}

// Modifiers can take shapes. `a` is the shape it is applied to, `b` is the argument,
// both are floats (their distance at the ray) inside the function.
transformer intersect_example(shape a, shape b) {
    output: max(a, b)
}
