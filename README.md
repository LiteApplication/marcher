# marcher
A raymarching program that uses signed distance fields to visualize objects

## Building and running
This is a rust codebase, so it's pretty easy to build and run the program :
```sh
git clone https://github.com/LiteApplication/marcher
cd marcher
cargo run --release # or without the --release to build and run the debug version
```

## Pipeline

1. Object list 
  Translate the scene description into a list of objects, each one having a material
2. Primitive expansion
  Split the object into its primitive shapes (forming a tree)
3. Materials list building
  Pack all the materials used in the scene into a C-style array to put directly in the GLSL code 
4. Object function creation
  Transform the tree of each object into a GLSL Signed Distance Field function
5. Scene function creation
  Put all the object funcitons into a scene function to be able to both raymarch and identify individual hits on an object
6. Template filling
  Use the results from above to combine everything into a compilable shader that is then sent to the GPU

For now, the program only uses a fragment shader for the rendering. the whole scene is rendered onto a triangle that fills the whole screen


## Optimisations

An interesting part of this project is the optimisation. There are a few steps to this, implemented roughly in this order :
- Precomputing the operations involving constants
- Extracting the vectors swizzled with only one component
- Applying math operaitons like sin, cos, ... inside vectors too
- Hoisting repeated expression out of the big lines, and into variables.
- Doing the same thing inside the hoisted expressions
- Using automatic derivation by walking the expression trees to get an exact formula for normals

This last point is not as beneficial as it seems, because the formula for the 3D derivative often involves a lot more operations than the straightforward evaluation used in the approximate method, and makes it very difficult to guess "smart" formula that don't treat the 3 components of the vectors as separate variables.

For that reason, I introduced a cost calculator that checks which version of the calculation is the most efficient, and discards the "slowest" one. This proved to be quite challenging because there are many more factors that influence the speed at which the shader runs, and for my use case it doesn't look like operation speed has anything to do with how fast it runs. As it turns out, removing the stray `* 1.0` and `* -0.0` from the generated GLSL code had a far greater impact than this.
