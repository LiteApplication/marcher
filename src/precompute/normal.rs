//! The glsl that gives the normal of a surface exactly, from the expression of its distance.
//!
//! The normal is the direction of the gradient of the signed distance field, which
//! [`differentiate`](super::differentiate) computes. Every function here gives `None` when the
//! expression can't be differentiated (the caller then keeps estimating the normal from the distance).

use crate::{
    language::parser::{BinOp, Expr},
    precompute::{
        cost::hoisted_cost,
        differentiate::gradient,
        optimize::{constant, emit_body, hoist},
    },
};

/// The body of a glsl function, and how expensive it is to run it (see [`cost`](super::cost))
pub struct Code {
    pub body: String,
    pub cost: f32,
}

/// The code for `expr`, whose repeated parts are computed once
fn code(expr: &Expr, variables: &[(&str, usize)]) -> Option<Code> {
    let hoisted = hoist(expr, variables);
    Some(Code {
        cost: hoisted_cost(&hoisted),
        body: emit_body(&hoisted).ok()?,
    })
}

fn sizes(variables: &[(&str, usize)]) -> Vec<(String, usize)> {
    variables.iter().map(|(n, s)| (n.to_string(), *s)).collect()
}

/// The body of a function `vec3 f(vec3 ray)` that returns the gradient of `distance`, a float
/// expression of `ray` whose functions are already expanded.
pub fn distance_gradient_body(distance: &Expr) -> Option<Code> {
    let variables = [("ray", 3)];
    let gradient = gradient(distance, "ray", &sizes(&variables)).ok()?;
    code(&gradient, &variables)
}

/// The body of a function `mat3 f(vec3 ray)` for the vec3 expression `transformed`, whose columns are
/// the gradients of its x, y and z with respect to `ray`.
pub fn jacobian_body(transformed: &Expr) -> Option<Code> {
    let variables = [("ray", 3)];
    let sizes = sizes(&variables);
    let mut columns = Vec::new();
    for component in ["x", "y", "z"] {
        let component = Expr::Swizzle {
            base: Box::new(transformed.clone()),
            components: component.to_string(),
        };
        let Expr::Tuple(partials) = gradient(&component, "ray", &sizes).ok()? else {
            return None;
        };
        columns.extend(partials);
    }
    let Code { body, cost } = code(&Expr::Tuple(columns), &variables)?;
    // The nine values are written as a `vec9`, which is the constructor of a `mat3` with the columns one after the other
    let (locals, last) = body.rsplit_once("return vec9(")?;
    Some(Code {
        body: format!("{locals}return mat3({last}"),
        cost,
    })
}

/// The body of a function `vec3 f(vec3 ray)` for a shape made from other shapes, whose distance is
/// `combination`, an expression of `ray` and of the distances of `shapes`. The body can use the
/// gradient of each shape as the variable `g_{name}`.
pub fn combination_gradient_body(combination: &Expr, shapes: &[&str]) -> Option<Code> {
    let mut variables = vec![("ray", 3)];
    variables.extend(shapes.iter().map(|name| (*name, 1)));
    let names: Vec<String> = shapes.iter().map(|name| format!("g_{name}")).collect();
    let gradient_sizes = sizes(&variables);
    // d(ray) + sum of d(shape) * gradient of the shape
    let mut total = gradient(combination, "ray", &gradient_sizes).ok()?;
    for (shape, gradient_name) in shapes.iter().zip(&names) {
        let slope = gradient(combination, shape, &gradient_sizes).ok()?;
        if constant(&slope).is_some_and(|values| values.iter().all(|v| *v == 0.0)) {
            continue;
        }
        total = Expr::Binary {
            op: BinOp::Add,
            lhs: Box::new(total),
            rhs: Box::new(Expr::Binary {
                op: BinOp::Mul,
                lhs: Box::new(slope),
                rhs: Box::new(Expr::Path(vec![gradient_name.clone()])),
            }),
        };
    }
    variables.extend(names.iter().map(|name| (name.as_str(), 3)));
    code(&total, &variables)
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

    #[test]
    fn gradient_of_a_sphere() {
        let body = distance_gradient_body(&parse("length(ray) - 1"))
            .unwrap()
            .body;
        assert!(body.contains("length(ray)"), "{body}");
        assert!(!body.contains("dot"), "{body}");
        assert!(distance_gradient_body(&parse("smoothstep(0, 1, ray.x)")).is_none());
    }

    #[test]
    fn jacobian_of_a_translation_is_the_identity() {
        let body = jacobian_body(&parse("ray - (1, 2, 3)")).unwrap().body;
        assert_eq!(
            body,
            "return mat3(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);"
        );
    }

    #[test]
    fn gradient_of_a_combination_uses_the_gradients_of_the_shapes() {
        // intersect
        let body = combination_gradient_body(&parse("max(a, b)"), &["a", "b"])
            .unwrap()
            .body;
        assert!(body.contains("g_a") && body.contains("g_b"), "{body}");
        // a shape that is not used has no part in it
        let body = combination_gradient_body(&parse("a * 2"), &["a", "b"])
            .unwrap()
            .body;
        assert!(body.contains("g_a") && !body.contains("g_b"), "{body}");
    }
}
