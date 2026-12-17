//! Estimates how expensive glsl code is for the gpu, to choose between two ways of computing the same
//! thing (the exact normal of a shape, or the one estimated from its distance).
//!
//! The cost is in arbitrary units: roughly the number of simple operations (an addition or a
//! multiplication is 1). Operations on vectors cost for each component, and a local variable is free
//! to read. It only has to rank two pieces of code, not to predict a time.

use crate::{
    language::parser::{BinOp, Expr},
    precompute::optimize::{Hoisted, components, hoist},
};

/// Multiplying a `mat3` by a `vec3`
pub const MAT3_TIMES_VEC3: f32 = 15.0;

/// Testing a point against a bounding box (see `Scene::bounded_functions`): the distance to the box, which is
/// a vector subtraction on each side, a `max` and a length
pub const BOX_DISTANCE: f32 = 4.0 * 3.0 + 2.0 * 3.0 - 1.0 + SPECIAL;

/// Whether skipping an object that is far from its bounding box saves more than the box costs to test, for
/// an object whose distance costs `sdf` (`None` when it is not known). The box is tested every time, and the
/// distance only saved when the ray is far, so it has to be a lot cheaper to be worth it.
pub fn bounding_box_pays_off(sdf: Option<f32>) -> bool {
    sdf.is_none_or(|sdf| sdf > 3.0 * BOX_DISTANCE)
}

/// What is done with a gradient to get a normal: the length, the division, and a check for a null gradient
const NORMALIZE: f32 = 16.0;

/// Building the 4 points around the position and combining the 4 distances, without the distances
const FINITE_DIFFERENCE_OVERHEAD: f32 = 4.0 * 3.0 + 21.0 + NORMALIZE;

/// The cost of one operation (or function) for one component
const ADD: f32 = 1.0;
const MUL: f32 = 1.0;
/// A division is a reciprocal (quarter rate) followed by a multiplication and a refinement
const DIV: f32 = 5.0;
/// A function of the special function unit (sqrt, exp, log, sin...) runs at quarter rate on most gpus
const SPECIAL: f32 = 4.0;

/// The cost of computing `e`. `sizes` gives the number of components of the variables it uses.
pub fn expr_cost(e: &Expr, sizes: &[(String, usize)]) -> f32 {
    let width = |e: &Expr| components(e, sizes) as f32;
    let own = match e {
        Expr::Binary { op, .. } => {
            width(e)
                * match op {
                    BinOp::Add | BinOp::Sub => ADD,
                    BinOp::Mul => MUL,
                    BinOp::Div => DIV,
                }
        }
        Expr::Call { path, args } => {
            let widths: Vec<f32> = args.iter().map(|a| width(&a.value)).collect();
            call_cost(path.last().map_or("", String::as_str), width(e), &widths)
        }
        // making a vector or picking components is free, the values are in registers
        Expr::Int(_)
        | Expr::Float(_)
        | Expr::Path(_)
        | Expr::Tuple(_)
        | Expr::Swizzle { .. }
        | Expr::ModifierCall { .. } => 0.0,
    };
    own + match e {
        Expr::Tuple(items) => items.iter().map(|i| expr_cost(i, sizes)).sum(),
        Expr::Swizzle { base, .. } => expr_cost(base, sizes),
        Expr::Binary { lhs, rhs, .. } => expr_cost(lhs, sizes) + expr_cost(rhs, sizes),
        Expr::Call { args, .. } => args.iter().map(|a| expr_cost(&a.value, sizes)).sum(),
        _ => 0.0,
    }
}

/// The cost of a glsl function, for a result of `width` components and arguments of `widths`
fn call_cost(name: &str, width: f32, widths: &[f32]) -> f32 {
    let first = widths.first().copied().unwrap_or(1.0);
    match name {
        "abs" | "sign" | "floor" | "ceil" | "fract" | "min" | "max" | "step" | "radians"
        | "degrees" => width,
        "clamp" => 2.0 * width,
        "mix" => 3.0 * width,
        "smoothstep" => 5.0 * width,
        "mod" => 6.0 * width,
        "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "sqrt" | "inversesqrt" => {
            SPECIAL * width
        }
        // exp2(y * log2(x))
        "pow" => (2.0 * SPECIAL + MUL) * width,
        "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" => 2.0 * SPECIAL * width,
        // |x| for a float, otherwise the dot product and a square root
        "length" if first == 1.0 => 1.0,
        "length" => 2.0 * first - 1.0 + SPECIAL,
        "distance" => first + 2.0 * first - 1.0 + SPECIAL,
        "dot" => 2.0 * first - 1.0,
        "normalize" => 2.0 * first - 1.0 + SPECIAL + DIV + first,
        "cross" => 9.0,
        // anything else is assumed to be expensive
        _ => 10.0 * width,
    }
}

/// The cost of the locals and of the root: every local is computed once
pub fn hoisted_cost(hoisted: &Hoisted) -> f32 {
    hoisted
        .locals
        .iter()
        .map(|(_, e)| expr_cost(e, &hoisted.sizes))
        .sum::<f32>()
        + expr_cost(&hoisted.root, &hoisted.sizes)
}

/// The cost of `expr` once its repeated parts are computed only once, see [`hoist`]
pub fn body_cost(expr: &Expr, variables: &[(&str, usize)]) -> f32 {
    hoisted_cost(&hoist(expr, variables))
}

/// The cost of a normal made from a gradient that costs `gradient`
pub fn exact_normal_cost(gradient: f32) -> f32 {
    gradient + NORMALIZE
}

/// The cost of a normal estimated with finite differences from a distance that costs `sdf`:
/// the distance is computed 4 times
pub fn finite_difference_normal_cost(sdf: f32) -> f32 {
    4.0 * sdf + FINITE_DIFFERENCE_OVERHEAD
}

/// Whether the exact normal, whose gradient costs `gradient`, is cheaper than estimating it
/// from a distance that costs `sdf`
pub fn exact_normal_is_cheaper(gradient: f32, sdf: f32) -> bool {
    exact_normal_cost(gradient) <= finite_difference_normal_cost(sdf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::parser;

    fn parse(src: &str) -> Expr {
        let file = parser::parse(&format!("material M {{ a: {src} }}")).unwrap();
        let parser::Item::Material { mut fields, .. } = file.items.into_iter().next().unwrap()
        else {
            panic!()
        };
        fields.remove(0).1
    }

    fn cost(src: &str) -> f32 {
        body_cost(&parse(src), &[("ray", 3)])
    }

    #[test]
    fn operations_cost_for_each_component() {
        assert_eq!(cost("ray.x + 1"), 1.0);
        assert_eq!(cost("ray + 1"), 3.0);
        assert_eq!(cost("ray.x / 2"), DIV);
        // vectors and swizzles are free to build
        assert_eq!(cost("(ray.x, ray.y).y"), 0.0);
    }

    #[test]
    fn special_functions_are_expensive() {
        assert!(cost("sin(ray.x)") > cost("abs(ray.x)"));
        assert!(cost("pow(ray.x, 2)") > cost("sin(ray.x)"));
        assert!(cost("length(ray)") > cost("length(ray.xy)"));
    }

    #[test]
    fn a_repeated_part_is_paid_once() {
        let once = cost("length(ray - (1, 2, 3))");
        let twice = cost("length(ray - (1, 2, 3)) * length(ray - (1, 2, 3))");
        assert_eq!(twice, once + MUL);
    }

    #[test]
    fn the_estimation_pays_for_four_distances() {
        assert!(finite_difference_normal_cost(10.0) > 4.0 * 10.0);
        // a cheap gradient beats it, a gradient that is much more expensive than the distance does not
        assert!(exact_normal_is_cheaper(20.0, 20.0));
        assert!(!exact_normal_is_cheaper(500.0, 20.0));
    }
}
