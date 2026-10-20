//! The GLSL built-in functions that can be called from an expression.
//!
//! Keeping them in a table (instead of letting any name through) lets us reject typos early,
//! check the number of arguments, and later look up how to differentiate them.

#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlslFunction {
    pub name: &'static str,
    pub min_args: usize,
    pub max_args: usize,
    /// The result has the same type as the arguments (GLSL's `genType`): `sin`, `max`, `normalize`...
    /// When false the result type is fixed by the function, see [`GlslFunction::returns`].
    pub component_wise: bool,
    pub returns: Option<&'static str>,
}

/// A function whose result has the type of its arguments, taking between `min_args` and `max_args` of them.
const fn component_wise(name: &'static str, min_args: usize, max_args: usize) -> GlslFunction {
    GlslFunction {
        name,
        min_args,
        max_args,
        component_wise: true,
        returns: None,
    }
}

/// A function that takes exactly `args` arguments and always returns the glsl type `returns` (`length` is a `float`).
const fn returning(name: &'static str, args: usize, returns: &'static str) -> GlslFunction {
    GlslFunction {
        name,
        min_args: args,
        max_args: args,
        component_wise: false,
        returns: Some(returns),
    }
}

pub const GLSL_FUNCTIONS: &[GlslFunction] = &[
    // trigonometry
    component_wise("radians", 1, 1),
    component_wise("degrees", 1, 1),
    component_wise("sin", 1, 1),
    component_wise("cos", 1, 1),
    component_wise("tan", 1, 1),
    component_wise("asin", 1, 1),
    component_wise("acos", 1, 1),
    component_wise("atan", 1, 2),
    component_wise("sinh", 1, 1),
    component_wise("cosh", 1, 1),
    component_wise("tanh", 1, 1),
    // exponential
    component_wise("pow", 2, 2),
    component_wise("exp", 1, 1),
    component_wise("log", 1, 1),
    component_wise("exp2", 1, 1),
    component_wise("log2", 1, 1),
    component_wise("sqrt", 1, 1),
    component_wise("inversesqrt", 1, 1),
    // common
    component_wise("abs", 1, 1),
    component_wise("sign", 1, 1),
    component_wise("floor", 1, 1),
    component_wise("ceil", 1, 1),
    component_wise("fract", 1, 1),
    component_wise("mod", 2, 2),
    component_wise("min", 2, 2),
    component_wise("max", 2, 2),
    component_wise("clamp", 3, 3),
    component_wise("mix", 3, 3),
    component_wise("step", 2, 2),
    component_wise("smoothstep", 3, 3),
    // geometric
    returning("length", 1, "float"),
    returning("distance", 2, "float"),
    returning("dot", 2, "float"),
    returning("cross", 2, "vec3"),
    component_wise("normalize", 1, 1),
    component_wise("reflect", 2, 2),
    component_wise("refract", 3, 3),
    component_wise("faceforward", 3, 3),
];

/// The glsl function called `name`, `None` if it is not in [`GLSL_FUNCTIONS`] (so it can't be called from the language).
pub fn lookup(name: &str) -> Option<&'static GlslFunction> {
    GLSL_FUNCTIONS.iter().find(|f| f.name == name)
}
