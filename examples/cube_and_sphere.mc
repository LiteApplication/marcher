import "./materials.mc" as mat
import "./custom_shapes.mc" as shapes // if the name is ommited, the things can be used without a namespace

// An object is a shape with a material applied to it
// multiple output can be specified for objects, as long as they are separate objects
// if a material is applied to multiple objects, then they are turned back into a shape and replaced by
// a single object with the material applied
object goldenThing() {
    output : shapes::SmoothCubeSphere(
        sphereOffset: (0,0.5,0),
        cubeSize: 1, // ints can be converted to floats implicitely
        sphereDiameter: 1
        // the default value (0.1) is used for unionSmooth
    ).material(mat::Gold)
    .shapes::translate((1.0, -0.5, 0))
}

// A scene is what contains all the objects
scene World {
    let test = 1.0

    // Variables are defined with `let`
    let final_object = goldenThing()

    // Several outputs can be given, each one is an object of the scene
    output: final_object

    output: Sphere(position: (0, 0, 2 * test), radius: 1).material(mat::PolishedGold)
    output: Sphere(position: (1, 0, 5 * test), radius: 2).material(mat::PinkGold)

    output: Box(position: (0, 3, 0), dimensions: (1, 1, 1)).material(mat::Aluminum)
    output: Box(position: (1, 3, 2), dimensions: (1, 2, 2)).material(mat::Glass)

    output: InfinitePlane(y: -0.5).material(mat::PlasticWhite)

    // The lamps are small emissive spheres
    output: Sphere(position: (3, 2, 2), radius: 0.2).material(mat::FireLamp)
    output: SphereLight(center: (3, 2, 2), radius: 0.2).material(mat::FireLamp)
    output: Sphere(position: (-1, 2, 4), radius: 0.2).material(mat::BlueLamp)
    output: SphereLight(center: (-1, 2, 4), radius: 0.2).material(mat::BlueLamp)
    output: Sphere(position: (-2, 3, 1), radius: 0.2).material(mat::RedLamp)
    output: SphereLight(center: (-2, 3, 1), radius: 0.2).material(mat::RedLamp)
}
