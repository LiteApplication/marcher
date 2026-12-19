// The hall : a long gallery lit by tall arched windows, with a row of pedestals on each side and a
// Mandelbulb at the very end. Render it with the command at the end of this file.
import "./materials.mc" as mat
import "./oddities.mc"

// The five windows of each side wall, as one shape: the space is repeated along z (domain repetition),
// so five arched openings cost the same as one. Each window is a box with a half disc on top,
// extruded along x through the wall (which is between |x| = 6 and 6.75).
// `z0` is the z of the first window, `period` the distance between two of them.
shape WindowRow(ray p, float width, float rise, float bottom, float z0, float period, float count) glsl {
    float cell = clamp(floor((p.z - z0) / period + 0.5), 0.0, count - 1.0);
    vec2 q = vec2(p.z - z0 - cell * period, p.y - bottom);
    vec2 b = abs(vec2(q.x, q.y - rise * 0.5)) - vec2(width * 0.5, rise * 0.5);
    float box = length(max(b, 0.0)) + min(max(b.x, b.y), 0.0);
    float arch = length(vec2(q.x, q.y - rise)) - width * 0.5;
    float slab = abs(abs(p.x) - 6.4) - 0.75;
    return max(min(box, arch), slab);
}

// The glass of those windows: the same opening, but thin and slightly wider than the hole
shape WindowGlass(ray p, float width, float rise, float bottom, float z0, float period, float count) glsl {
    float cell = clamp(floor((p.z - z0) / period + 0.5), 0.0, count - 1.0);
    vec2 q = vec2(p.z - z0 - cell * period, p.y - bottom);
    vec2 b = abs(vec2(q.x, q.y - rise * 0.5)) - vec2(width * 0.5, rise * 0.5);
    float box = length(max(b, 0.0)) + min(max(b.x, b.y), 0.0);
    float arch = length(vec2(q.x, q.y - rise)) - width * 0.5;
    float slab = abs(abs(p.x) - 6.375) - 0.025;
    return max(min(box, arch), slab);
}

// The metal of the windows: a vertical bar, two horizontal ones, and a thin frame along the opening
shape WindowBars(ray p, float width, float rise, float bottom, float z0, float period, float count) glsl {
    float cell = clamp(floor((p.z - z0) / period + 0.5), 0.0, count - 1.0);
    vec2 q = vec2(p.z - z0 - cell * period, p.y - bottom);
    float top = rise + width * 0.5;
    vec2 b = abs(vec2(q.x, q.y - rise * 0.5)) - vec2(width * 0.5, rise * 0.5);
    float box = length(max(b, 0.0)) + min(max(b.x, b.y), 0.0);
    float arch = length(vec2(q.x, q.y - rise)) - width * 0.5;
    float opening = min(box, arch);
    float vert = max(abs(q.x) - 0.045, abs(q.y - top * 0.5) - top * 0.5);
    float hor = min(abs(q.y - rise * 0.42), abs(q.y - rise * 0.75)) - 0.045;
    float frame = abs(opening + 0.04) - 0.04;
    float metal = max(min(min(vert, hor), frame), opening);
    float slab = abs(abs(p.x) - 6.375) - 0.06;
    return max(metal, slab);
}

// Pilasters between the windows, along both walls, and the ceiling beams, also repeated
shape Pilasters(ray p, float z0, float period, float count) glsl {
    float cell = clamp(floor((p.z - z0) / period + 0.5), 0.0, count - 1.0);
    vec3 q = vec3(abs(p.x) - 5.65, p.y - 4.5, p.z - z0 - cell * period);
    vec3 b = abs(q) - vec3(0.35, 4.5, 0.35);
    float shaft = length(max(b, 0.0)) + min(max(b.x, max(b.y, b.z)), 0.0);
    // base and capital
    vec3 bb = abs(vec3(q.x, abs(q.y - 0.0) - 4.3, q.z)) - vec3(0.45, 0.2, 0.45);
    float ends = length(max(bb, 0.0)) + min(max(bb.x, max(bb.y, bb.z)), 0.0);
    return min(shaft, ends);
}
shape Beams(ray p, float z0, float period, float count) glsl {
    float cell = clamp(floor((p.z - z0) / period + 0.5), 0.0, count - 1.0);
    vec3 q = vec3(p.x, p.y - 8.7, p.z - z0 - cell * period);
    vec3 b = abs(q) - vec3(6.0, 0.3, 0.25);
    return length(max(b, 0.0)) + min(max(b.x, max(b.y, b.z)), 0.0);
}

// A pedestal : a base, a shaft and a capital, centered on its position on the floor (top at y = 1.2)
object Plinth() {
    output : Cylinder(position: (0, 0.1, 0), radius: 0.8, height: 0.2).material(mat::DarkStone)
    output : Cylinder(position: (0, 0.65, 0), radius: 0.55, height: 0.9).material(mat::WhiteMarble)
    output : Cylinder(position: (0, 1.1, 0), radius: 0.72, height: 0.2).material(mat::DarkStone)
}

// The pedestal of the Mandelbulb: three steps
object GrandPlinth() {
    output : Cylinder(position: (0, 0.12, 0), radius: 2.1, height: 0.24).material(mat::DarkStone)
    output : Cylinder(position: (0, 0.4, 0), radius: 1.6, height: 0.32).material(mat::WhiteMarble)
    output : Cylinder(position: (0, 0.9, 0), radius: 1.1, height: 0.7).material(mat::DarkStone)
    output : Cylinder(position: (0, 1.35, 0), radius: 1.3, height: 0.2).material(mat::WhiteMarble)
}

object floor() {
    output : Box(position: (0, -0.5, 10), dimensions: (12.4, 1.0, 20.0)).material(mat::MarbleFloor)
    // The carpet along the middle of the hall
    output : Box(position: (0, 0.01, 10), dimensions: (2.6, 0.02, 19.0)).material(mat::Carpet)
    output : Box(position: (0, 0.012, 10), dimensions: (2.9, 0.014, 19.0)).material(mat::Bronze)
}

object architecture() {
    // The shell of the hall, emptied, with the windows cut through the side walls and an oculus in the roof
    output : Box(position: (0, 4.375, 10), dimensions: (13.5, 10.75, 21.5))
        .subtract(Box(position: (0, 4.0, 10), dimensions: (12.0, 10.0, 20.0)))
        .subtract(WindowRow(width: 2.6, rise: 5.0, bottom: 1.0, z0: 4.5, period: 7.0, count: 2.0)
            .intersect(Box(position: (0, 4.0, 10), dimensions: (14.0, 9.0, 20.0))))
        .subtract(Cylinder(position: (0, 9.5, 16.5), radius: 2.4, height: 3.0))
        .material(mat::Stone)

    // Pilasters between the windows, and the beams of the ceiling
    output : Pilasters(z0: 1.0, period: 7.0, count: 3.0)
        .intersect(Box(position: (0, 4.5, 8.0), dimensions: (12.5, 9.2, 16.5)))
        .material(mat::Stone)
    output : Beams(z0: 4.0, period: 6.0, count: 3.0)
        .intersect(Box(position: (0, 8.7, 10.0), dimensions: (12.2, 0.7, 13.0)))
        .material(mat::DarkStone)

    // Glass in the windows, and their metal bars
    output : WindowGlass(width: 2.62, rise: 5.0, bottom: 1.0, z0: 4.5, period: 7.0, count: 2.0)
        .intersect(Box(position: (0, 4.0, 8.0), dimensions: (13.6, 9.0, 14.0)))
        .material(mat::TintedGlass)
    output : WindowBars(width: 2.6, rise: 5.0, bottom: 1.0, z0: 4.5, period: 7.0, count: 2.0)
        .intersect(Box(position: (0, 4.0, 8.0), dimensions: (13.6, 9.0, 14.0)))
        .material(mat::FrameMetal)

    // A glowing halo on the end wall, behind the Mandelbulb
    output : Ring(position: (0, 0, 0), radius: 3.3, thickness: 0.14, height: 0.1)
        .rotate((1.5708, 0.0, 0.0))
        .translate((0, 4.9, 19.85))
        .material(mat::GlowViolet)
    output : Ring(position: (0, 0, 0), radius: 2.9, thickness: 0.05, height: 0.1)
        .rotate((1.5708, 0.0, 0.0))
        .translate((0, 4.9, 19.85))
        .material(mat::GlowCyan)
}

// A lamp: a visible emissive sphere and the light that goes with it. (An emissive sphere alone does not
// light anything, only `SphereLight` does, so the two have to be given together.)
object CyanOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::CyanLamp)
    output : SphereLight(center: position, radius: radius).material(mat::CyanLamp)
}

object MagentaOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::MagentaLamp)
    output : SphereLight(center: position, radius: radius).material(mat::MagentaLamp)
}

object AmberOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::AmberLamp)
    output : SphereLight(center: position, radius: radius).material(mat::AmberLamp)
}

object VioletOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::VioletLamp)
    output : SphereLight(center: position, radius: radius).material(mat::VioletLamp)
}

object GreenOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::GreenLamp)
    output : SphereLight(center: position, radius: radius).material(mat::GreenLamp)
}

object KeyCyanOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::KeyCyan)
    output : SphereLight(center: position, radius: radius).material(mat::KeyCyan)
}

object KeyMagentaOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::KeyMagenta)
    output : SphereLight(center: position, radius: radius).material(mat::KeyMagenta)
}

object KeyAmberOrb(vec3 position, float radius) {
    output : Sphere(position: position, radius: radius).material(mat::KeyAmber)
    output : SphereLight(center: position, radius: radius).material(mat::KeyAmber)
}

scene Hall {
    output: floor()
    output: architecture()

    // ---- The exhibits: pedestal, glowing ring, the oddity floating above it and a little lamp over it

    // Menger
    output : Plinth().translate((-3.3, 0.0, 5))
    output : Ring(position: (-3.3, 1.23, 5), radius: 0.62, thickness: 0.05, height: 0.04).material(mat::GlowCyan)
    output : Menger(size: 0.85).rotate((0.5, 0.6, 0.0)).translate((-3.3, 2.55, 5)).material(mat::Gold)
    output : CyanOrb(position: (-3.3, 9.0, 5), radius: 0.8)

    // GyroidBall
    output : Plinth().translate((-3.3, 0.0, 11))
    output : Ring(position: (-3.3, 1.23, 11), radius: 0.62, thickness: 0.05, height: 0.04).material(mat::GlowAmber)
    output : GyroidBall(size: 0.85).translate((-3.3, 2.55, 11)).material(mat::Copper)
    output : AmberOrb(position: (-3.3, 9.0, 11), radius: 0.8)

    // Mobius
    output : Plinth().translate((3.3, 0.0, 11))
    output : Ring(position: (3.3, 1.23, 11), radius: 0.62, thickness: 0.05, height: 0.04).material(mat::GlowViolet)
    output : Mobius(size: 0.95).rotate((0.5, 0.0, 0.25)).translate((3.3, 2.55, 11)).material(mat::Chrome)
    output : VioletOrb(position: (3.3, 9.0, 11), radius: 0.8)

    // TwistedCross
    output : Plinth().translate((3.3, 0.0, 5))
    output : Ring(position: (3.3, 1.23, 5), radius: 0.62, thickness: 0.05, height: 0.04).material(mat::GlowMagenta)
    output : TwistedCross(size: 0.8).translate((3.3, 2.55, 5)).material(mat::Ruby)
    output : MagentaOrb(position: (3.3, 9.0, 5), radius: 0.8)


    // ---- The Mandelbulb, at the end of the hall
    output : GrandPlinth().translate((0, 0, 16.5))
    output : Ring(position: (0, 1.47, 16.5), radius: 1.2, thickness: 0.06, height: 0.04).material(mat::GlowCyan)
    output : Mandelbulb(size: 1.5).rotate((0.0, 3.4, 0.0)).translate((0, 3.45, 16.5)).material(mat::Gold)
    output : CyanOrb(position: (-3.6, 9.0, 16.5), radius: 0.8)
    output : MagentaOrb(position: (3.6, 9.0, 16.5), radius: 0.8)



    // ---- Big lamps sunk into the ceiling, along the middle of the hall
    output : CyanOrb(position: (0, 9.1, 3), radius: 1.1)
    output : MagentaOrb(position: (0, 9.1, 8), radius: 1.1)
    output : AmberOrb(position: (0, 9.1, 13), radius: 1.1)
                }

// To walk through it (WASD-style controls of the viewer), starting at the entrance, at dusk:
//
//   cargo run --release -- final_scene/hall.mc Hall -p 0 1.8 1.5 -t 0 2.6 14 \
//       --shader path_tracing --average --set time_of_day=15 --set max_dist=60 --set sun_intensity=30 --set max_reflection=5
