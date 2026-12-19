// Mathematical oddities: shapes that are tedious or impossible to build from triangles
// (fractals, infinitely thin minimal surfaces, twisted space...) but are a few lines of distance field.
//
// Every shape here is centered on the origin and fits in a sphere of radius `size`.
// The *Raw shapes are the distance fields, the public ones are the same intersected with a
// bounding sphere so that the renderer knows how big they are (and can skip them from afar).

// ---- Mandelbulb : the 3D cousin of the Mandelbrot set (power 8), a distance estimate from its orbit
shape MandelbulbRaw(ray p, float size) glsl {
    vec3 c = p / size;
    vec3 w = c;
    float m = dot(w, w);
    float dz = 1.0;
    for (int i = 0; i < 7; i++) {
        dz = 8.0 * pow(m, 3.5) * dz + 1.0;
        float r = length(w);
        float b = 8.0 * acos(clamp(w.y / r, -1.0, 1.0));
        float a = 8.0 * atan(w.x, w.z);
        w = c + pow(r, 8.0) * vec3(sin(b) * sin(a), cos(b), sin(b) * cos(a));
        m = dot(w, w);
        if (m > 256.0) {
            break;
        }
    }
    return 0.25 * log(m) * sqrt(m) / dz * size * 0.9;
}
shape Mandelbulb(float size = 1.0) {
    output: MandelbulbRaw(size: size).intersect(Sphere(radius: size * 1.25))
}

// ---- Menger sponge : a cube with a hole punched through it, again and again, at every scale
shape MengerRaw(ray p, float size) glsl {
    vec3 q = p / size;
    vec3 b = abs(q) - vec3(1.0);
    float d = length(max(b, 0.0)) + min(max(b.x, max(b.y, b.z)), 0.0);
    float s = 1.0;
    for (int i = 0; i < 4; i++) {
        vec3 a = mod(q * s, 2.0) - 1.0;
        s *= 3.0;
        vec3 r = abs(1.0 - 3.0 * abs(a));
        float da = max(r.x, r.y);
        float db = max(r.y, r.z);
        float dc = max(r.z, r.x);
        float c = (min(da, min(db, dc)) - 1.0) / s;
        d = max(d, c);
    }
    return d * size;
}
shape Menger(float size = 1.0) {
    output: MengerRaw(size: size).intersect(Sphere(radius: size * 1.8))
}

// ---- Gyroid : a triply periodic minimal surface, with no self-intersection and no edge, filling space
shape GyroidBallRaw(ray p, float size) glsl {
    vec3 q = p / size;
    float k = 8.0;
    float g = abs(dot(sin(q * k), cos(q.zxy * k))) / k - 0.035;
    float s = length(q) - 1.0;
    return max(s, g) * size * 0.6;
}
shape GyroidBall(float size = 1.0) {
    output: GyroidBallRaw(size: size).intersect(Sphere(radius: size * 1.05))
}

// ---- Schwarz P surface in a cube : another minimal surface, made of one single sheet
shape SchwarzCubeRaw(ray p, float size) glsl {
    vec3 q = p / size;
    float k = 6.2832 * 1.25;
    float g = abs(cos(q.x * k) + cos(q.y * k) + cos(q.z * k)) / k - 0.03;
    vec3 b = abs(q) - vec3(0.9);
    float box = length(max(b, 0.0)) + min(max(b.x, max(b.y, b.z)), 0.0);
    return max(box, g) * size * 0.5;
}
shape SchwarzCube(float size = 1.0) {
    output: SchwarzCubeRaw(size: size).intersect(Sphere(radius: size * 1.6))
}

// ---- Möbius strip : a surface with one side and one edge. The cross section turns by half a turn
// over a full lap, and since it is symmetric by a half turn, the seam disappears
shape MobiusRaw(ray p, float size) glsl {
    vec3 q = p / size;
    float a = atan(q.z, q.x);
    vec2 c = vec2(length(q.xz) - 0.8, q.y);
    float t = a * 0.5;
    float cs = cos(t);
    float sn = sin(t);
    c = vec2(cs * c.x + sn * c.y, 0.0 - sn * c.x + cs * c.y);
    vec2 d = abs(c) - vec2(0.3, 0.025);
    float dd = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
    return (dd - 0.012) * size * 0.7;
}
shape Mobius(float size = 1.0) {
    output: MobiusRaw(size: size).intersect(Sphere(radius: size * 1.3))
}

// ---- Twisted cross : space itself is rotated more and more along the height
shape TwistedCrossRaw(ray p, float size) glsl {
    vec3 q = p / size;
    float ang = q.y * 3.2;
    float c = cos(ang);
    float s = sin(ang);
    q.xz = vec2(c * q.x - s * q.z, s * q.x + c * q.z);
    vec2 b1 = abs(q.xz) - vec2(0.6, 0.1);
    vec2 b2 = abs(q.xz) - vec2(0.1, 0.6);
    float d1 = length(max(b1, 0.0)) + min(max(b1.x, b1.y), 0.0);
    float d2 = length(max(b2, 0.0)) + min(max(b2.x, b2.y), 0.0);
    vec2 w = vec2(min(d1, d2), abs(q.y) - 1.1);
    float d = min(max(w.x, w.y), 0.0) + length(max(w, 0.0));
    return (d - 0.015) * size * 0.45;
}
shape TwistedCross(float size = 1.0) {
    output: TwistedCrossRaw(size: size).intersect(Sphere(radius: size * 1.3))
}

// ---- Sierpinski tetrahedron : fold space onto one corner, zoom in, repeat
shape SierpinskiRaw(ray p, float size) glsl {
    vec3 z = p / size * 1.8;
    float n = 0.0;
    for (int i = 0; i < 8; i++) {
        if (z.x + z.y < 0.0) z.xy = -z.yx;
        if (z.x + z.z < 0.0) z.xz = -z.zx;
        if (z.y + z.z < 0.0) z.zy = -z.yz;
        z = z * 2.0 - vec3(1.0);
        n += 1.0;
    }
    return (length(z) - 1.35) * exp2(-n) / 1.8 * size;
}
shape Sierpinski(float size = 1.0) {
    output: SierpinskiRaw(size: size).intersect(Sphere(radius: size * 1.15))
}

// ---- Apollonian gasket : the space is folded and inverted through spheres, giving a packing of spheres
// that never ends
shape ApollonianRaw(ray p, float size) glsl {
    vec3 q = p / size;
    float s = 1.0;
    float scale = 1.0;
    for (int i = 0; i < 7; i++) {
        q = -1.0 + 2.0 * fract(0.5 * q + 0.5);
        float r2 = dot(q, q);
        float k = s / r2;
        q *= k;
        scale *= k;
    }
    float ap = 0.25 * abs(q.y) / scale;
    return max(length(p / size) - 1.0, ap - 0.0015) * size;
}
shape Apollonian(float size = 1.0) {
    output: ApollonianRaw(size: size).intersect(Sphere(radius: size * 1.05))
}

// ---- Metaballs : spheres merged with a smooth union, like drops of liquid about to touch
shape Metaballs(float size = 1.0) {
    let k = 0.4 * size
    let core = Sphere(radius: 0.55 * size)
    let b1 = Sphere(position: (0.75 * size, 0.35 * size, 0.0), radius: 0.38 * size)
    let b2 = Sphere(position: (-0.55 * size, 0.55 * size, 0.35 * size), radius: 0.34 * size)
    let b3 = Sphere(position: (-0.2 * size, -0.6 * size, 0.55 * size), radius: 0.4 * size)
    let b4 = Sphere(position: (0.35 * size, -0.45 * size, -0.65 * size), radius: 0.33 * size)
    let b5 = Sphere(position: (-0.45 * size, -0.05 * size, -0.7 * size), radius: 0.3 * size)
    let b6 = Sphere(position: (0.1 * size, 0.95 * size, -0.2 * size), radius: 0.25 * size)
    output: core.union_smooth(b1, k).union_smooth(b2, k).union_smooth(b3, k).union_smooth(b4, k).union_smooth(b5, k).union_smooth(b6, k)
}
