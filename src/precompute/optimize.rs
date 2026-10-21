//! Makes the glsl of a shape cheaper: constants are computed here instead of by the GPU, and a
//! sub-expression that appears several times (like the `q` of a box, which is substituted
//! everywhere it is used) is computed once in a local variable.

use anyhow::Result;

use crate::language::{
    glsl_functions,
    parser::{Arg, BinOp, Expr},
    values::{constant_swizzle, expr_to_glsl},
};

/// An expression split into local variables and what is left of it (see [`hoist`])
pub struct Hoisted {
    /// `(name, value)`, a value can use the other locals
    pub locals: Vec<(String, Expr)>,
    pub root: Expr,
    /// The number of components of every variable and local
    pub sizes: Vec<(String, usize)>,
}

/// The statements of a function that returns `expr`, which has to be a float whose functions
/// are already expanded. `variables` are the names that `expr` can use, with their number of components.
pub fn optimized_body(expr: &Expr, variables: &[(&str, usize)]) -> Result<String> {
    emit_body(&hoist(expr, variables))
}

/// Folds the constants of `expr`, and moves the sub-expressions that appear several times into locals.
pub fn hoist(expr: &Expr, variables: &[(&str, usize)]) -> Hoisted {
    let mut folded = fold(expr);
    // removing a `* 1.0` can let a constant fold, and the other way around
    loop {
        let simplified = fold(&simplify(&folded, variables));
        if simplified == folded {
            break;
        }
        folded = simplified;
    }
    let mut locals: Vec<(String, Expr)> = Vec::new();
    let mut root = folded;
    let mut sizes: Vec<(String, usize)> =
        variables.iter().map(|(n, s)| (n.to_string(), *s)).collect();

    // Hoist the biggest repeated expression until nothing is repeated anymore
    loop {
        let mut counted: Vec<(Expr, usize)> = Vec::new();
        count(&root, &mut counted);
        for (_, e) in &locals {
            count(e, &mut counted);
        }
        let best = counted
            .into_iter()
            .filter(|(e, n)| *n > 1 && hoistable(e))
            .max_by_key(|(e, _)| size(e));
        let Some((target, _)) = best else { break };
        let name = format!("_t{}", locals.len());
        root = replace(&root, &target, &name);
        for (_, e) in &mut locals {
            *e = replace(e, &target, &name);
        }
        locals.push((name, target));
    }

    // A local can use the ones that were hoisted after it, so its size is known once theirs are
    let mut unknown: Vec<&(String, Expr)> = locals.iter().collect();
    while !unknown.is_empty() {
        let before = unknown.len();
        unknown.retain(|(name, e)| {
            let mut used = Vec::new();
            paths(e, &mut used);
            let ready = used
                .iter()
                .all(|u| sizes.iter().any(|(n, _)| n == u) || !locals.iter().any(|(n, _)| n == u));
            if ready {
                let components = components(e, &sizes);
                sizes.push((name.clone(), components));
            }
            !ready
        });
        // a cycle cannot happen, a local only uses the ones that were hoisted out of it
        assert!(unknown.len() < before, "locals depend on each other");
    }

    Hoisted {
        locals,
        root,
        sizes,
    }
}

/// The statements that declare the locals (in dependency order) then return the root
pub fn emit_body(hoisted: &Hoisted) -> Result<String> {
    let Hoisted {
        locals,
        root,
        sizes,
    } = hoisted;
    let mut emitted: Vec<String> = Vec::new();
    let mut code = String::new();
    /// Writes into `code` the declaration of every local that `e` uses, the ones they depend on first.
    fn emit(
        e: &Expr,
        locals: &[(String, Expr)],
        sizes: &[(String, usize)],
        emitted: &mut Vec<String>,
        code: &mut String,
    ) -> Result<()> {
        let mut used = Vec::new();
        paths(e, &mut used);
        for name in used {
            if emitted.contains(&name) {
                continue;
            }
            if let Some((_, def)) = locals.iter().find(|(n, _)| *n == name) {
                emit(def, locals, sizes, emitted, code)?;
                let n = sizes
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map_or(1, |(_, s)| *s);
                code.push_str(&format!(
                    "{} {name} = {};\n    ",
                    type_name(n),
                    expr_to_glsl(def, true)?
                ));
                emitted.push(name);
            }
        }
        Ok(())
    }
    emit(root, locals, sizes, &mut emitted, &mut code)?;
    code.push_str(&format!("return {};", expr_to_glsl(root, true)?));
    Ok(code)
}

/// The glsl type with that many components: `float`, `vec2`, `vec3`...
fn type_name(components: usize) -> String {
    match components {
        1 => "float".to_string(),
        n => format!("vec{n}"),
    }
}

/// Whether computing this once and reusing it is worth a local variable
fn hoistable(e: &Expr) -> bool {
    match e {
        Expr::Binary { .. } | Expr::Call { .. } => true,
        Expr::Swizzle { base, .. } => hoistable(base),
        _ => false,
    }
}

/// The number of nodes of the expression, used to hoist the biggest repeated expression first.
fn size(e: &Expr) -> usize {
    1 + match e {
        Expr::Tuple(items) => items.iter().map(size).sum(),
        Expr::Call { args, .. } => args.iter().map(|a| size(&a.value)).sum(),
        Expr::Swizzle { base, .. } => size(base),
        Expr::Binary { lhs, rhs, .. } => size(lhs) + size(rhs),
        _ => 0,
    }
}

/// The sub-expressions directly inside this one (empty for numbers and names).
fn children(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Tuple(items) => items.iter().collect(),
        Expr::Call { args, .. } => args.iter().map(|a| &a.value).collect(),
        Expr::Swizzle { base, .. } => vec![base],
        Expr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        _ => Vec::new(),
    }
}

/// Counts in `counted` how many times each hoistable sub-expression appears in `e`, itself included.
fn count(e: &Expr, counted: &mut Vec<(Expr, usize)>) {
    if hoistable(e) {
        match counted.iter_mut().find(|(c, _)| c == e) {
            Some((_, n)) => *n += 1,
            None => counted.push((e.clone(), 1)),
        }
    }
    for child in children(e) {
        count(child, counted);
    }
}

/// A copy of `e` where every sub-expression equal to `target` is replaced by the variable `name`.
fn replace(e: &Expr, target: &Expr, name: &str) -> Expr {
    if e == target {
        return Expr::Path(vec![name.to_string()]);
    }
    let r = |e: &Expr| replace(e, target, name);
    match e {
        Expr::Tuple(items) => Expr::Tuple(items.iter().map(r).collect()),
        Expr::Call { path, args } => Expr::Call {
            path: path.clone(),
            args: args
                .iter()
                .map(|a| Arg {
                    name: a.name.clone(),
                    value: r(&a.value),
                })
                .collect(),
        },
        Expr::Swizzle { base, components } => Expr::Swizzle {
            base: Box::new(r(base)),
            components: components.clone(),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(r(lhs)),
            rhs: Box::new(r(rhs)),
        },
        other => other.clone(),
    }
}

/// Pushes into `out` the names of the variables used by `e` (once per use, in order of appearance).
fn paths(e: &Expr, out: &mut Vec<String>) {
    if let Expr::Path(p) = e {
        if let [name] = p.as_slice() {
            out.push(name.clone());
        }
    }
    for child in children(e) {
        paths(child, out);
    }
}

/// Number of components of the value of an expression (1 for a float)
pub(crate) fn components(e: &Expr, sizes: &[(String, usize)]) -> usize {
    match e {
        Expr::Int(_) | Expr::Float(_) => 1,
        Expr::Tuple(items) => items.len(),
        Expr::Path(p) => match p.as_slice() {
            [name] => sizes.iter().find(|(n, _)| n == name).map_or(1, |(_, s)| *s),
            _ => 1,
        },
        Expr::Swizzle { components, .. } => components.len(),
        Expr::Binary { lhs, rhs, .. } => components(lhs, sizes).max(components(rhs, sizes)),
        Expr::Call { path, args } => {
            let widest = args
                .iter()
                .map(|a| components(&a.value, sizes))
                .max()
                .unwrap_or(1);
            match path.as_slice() {
                [name] => match glsl_functions::lookup(name).and_then(|f| f.returns) {
                    Some("float") => 1,
                    Some("vec3") => 3,
                    _ => widest,
                },
                _ => widest,
            }
        }
        Expr::ModifierCall { .. } => 1,
    }
}

//  constant folding

/// The components of `e` if it is a number or a tuple of numbers, `None` if it depends on anything else.
pub(crate) fn constant(e: &Expr) -> Option<Vec<f32>> {
    match e {
        Expr::Int(v) => Some(vec![*v as f32]),
        Expr::Float(v) => Some(vec![*v]),
        Expr::Tuple(items) => items
            .iter()
            .map(|i| match i {
                Expr::Int(v) => Some(*v as f32),
                Expr::Float(v) => Some(*v),
                _ => None,
            })
            .collect(),

        _ => None,
    }
}

/// The reverse of [`constant`]: one value is a float, several are a tuple. `None` for `NaN` or infinity,
/// which can't be written as a literal.
fn from_constant(values: Vec<f32>) -> Option<Expr> {
    if values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(match values.as_slice() {
        [v] => Expr::Float(*v),
        _ => Expr::Tuple(values.into_iter().map(Expr::Float).collect()),
    })
}

/// Applies `f` to every component, a single value being repeated to match the other operand
fn zip(a: &[f32], b: &[f32], f: impl Fn(f32, f32) -> f32) -> Option<Vec<f32>> {
    let len = match (a.len(), b.len()) {
        (x, y) if x == y => x,
        (1, y) => y,
        (x, 1) => x,
        _ => return None,
    };
    Some(
        (0..len)
            .map(|i| f(a[i.min(a.len() - 1)], b[i.min(b.len() - 1)]))
            .collect(),
    )
}

/// Whether every variable of `e` has a known size, so that [`components`] can be trusted
fn sized(e: &Expr, variables: &[(&str, usize)]) -> bool {
    let mut used = Vec::new();
    paths(e, &mut used);
    used.iter().all(|u| variables.iter().any(|(n, _)| n == u))
}

/// Removes the operations that change nothing: `x + 0`, `x - 0`, `0 + x`, `x * 1`, `1 * x`, `x / 1`,
/// and replaces `x * 0`, `0 * x`, `0 / x` by zero. Zero can be `-0.0` or a vector of zeros, one a vector of ones.
/// An operation is only removed if the result keeps the number of components, which needs `variables` to know them.
fn simplify(e: &Expr, variables: &[(&str, usize)]) -> Expr {
    let sizes: Vec<(String, usize)> = variables.iter().map(|(n, s)| (n.to_string(), *s)).collect();
    let all = |e: &Expr, value: f32| constant(e).is_some_and(|v| v.iter().all(|x| *x == value));
    match e {
        Expr::Tuple(items) => Expr::Tuple(items.iter().map(|i| simplify(i, variables)).collect()),
        Expr::Call { path, args } => Expr::Call {
            path: path.clone(),
            args: args
                .iter()
                .map(|a| Arg {
                    name: a.name.clone(),
                    value: simplify(&a.value, variables),
                })
                .collect(),
        },
        Expr::Swizzle { base, components } => Expr::Swizzle {
            base: Box::new(simplify(base, variables)),
            components: components.clone(),
        },
        Expr::Binary { op, lhs, rhs } => {
            let (l, r) = (simplify(lhs, variables), simplify(rhs, variables));
            let (wl, wr) = (components(&l, &sizes), components(&r, &sizes));
            // keeps `kept` if it is at least as wide as the removed operand
            let keep = |kept: &Expr, w_kept: usize, w_removed: usize| {
                (w_kept >= w_removed).then(|| kept.clone())
            };
            let zero = |width: usize| {
                if width == 1 {
                    Expr::Float(0.0)
                } else {
                    Expr::Tuple(vec![Expr::Float(0.0); width])
                }
            };
            let simplified = match op {
                BinOp::Add if all(&r, 0.0) => keep(&l, wl, wr),
                BinOp::Add if all(&l, 0.0) => keep(&r, wr, wl),
                BinOp::Sub if all(&r, 0.0) => keep(&l, wl, wr),
                BinOp::Mul if all(&r, 1.0) => keep(&l, wl, wr),
                BinOp::Mul if all(&l, 1.0) => keep(&r, wr, wl),
                BinOp::Div if all(&r, 1.0) => keep(&l, wl, wr),
                BinOp::Mul if all(&r, 0.0) && sized(&l, variables) => Some(zero(wl.max(wr))),
                BinOp::Mul if all(&l, 0.0) && sized(&r, variables) => Some(zero(wl.max(wr))),
                BinOp::Div if all(&l, 0.0) && sized(&r, variables) => Some(zero(wl.max(wr))),
                _ => None,
            };
            simplified.unwrap_or(Expr::Binary {
                op: *op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            })
        }
        other => other.clone(),
    }
}

/// Constant folding: computes the operations and swizzles whose operands are constants, and the calls to
/// `sin`, `cos`, `abs`, `sqrt`, `floor`, `min` and `max` with constant arguments. The rest is kept as it is.
pub fn fold(e: &Expr) -> Expr {
    let folded = match e {
        Expr::Tuple(items) => Expr::Tuple(items.iter().map(fold).collect()),
        Expr::Call { path, args } => Expr::Call {
            path: path.clone(),
            args: args
                .iter()
                .map(|a| Arg {
                    name: a.name.clone(),
                    value: fold(&a.value),
                })
                .collect(),
        },
        Expr::Swizzle { base, components } => {
            let base = fold(base);
            let swizzle = Expr::Swizzle {
                base: Box::new(base),
                components: components.clone(),
            };
            return match constant_swizzle(&swizzle) {
                Some(picked) => fold(&picked),
                None => swizzle,
            };
        }
        Expr::Binary { op, lhs, rhs } => {
            let (lhs, rhs) = (fold(lhs), fold(rhs));
            if let (Some(a), Some(b)) = (constant(&lhs), constant(&rhs)) {
                let result = zip(&a, &b, |x, y| match op {
                    BinOp::Add => x + y,
                    BinOp::Sub => x - y,
                    BinOp::Mul => x * y,
                    BinOp::Div => x / y,
                });
                if let Some(folded) = result.and_then(from_constant) {
                    return folded;
                }
            }
            Expr::Binary {
                op: *op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            }
        }
        other => other.clone(),
    };
    if let Expr::Call { path, args } = &folded {
        if let [name] = path.as_slice() {
            // `cos((a, b, c))` is `(cos(a), cos(b), cos(c))`, which lets the swizzles and constants simplify
            if let ([arg], "sin" | "cos" | "abs" | "sqrt" | "floor") =
                (args.as_slice(), name.as_str())
            {
                if let (Expr::Tuple(items), None) = (&arg.value, &arg.name) {
                    return fold(&Expr::Tuple(
                        items
                            .iter()
                            .map(|item| Expr::Call {
                                path: path.clone(),
                                args: vec![Arg {
                                    name: None,
                                    value: item.clone(),
                                }],
                            })
                            .collect(),
                    ));
                }
            }
            // a call of only constants
            // named arguments are an error for glsl functions, which is reported when converting to glsl
            let values: Option<Vec<Vec<f32>>> = args
                .iter()
                .map(|a| {
                    if a.name.is_some() {
                        None
                    } else {
                        constant(&a.value)
                    }
                })
                .collect();
            if let Some(values) = values {
                let unary = |f: fn(f32) -> f32| {
                    (values.len() == 1).then(|| values[0].iter().map(|v| f(*v)).collect::<Vec<_>>())
                };
                let result = match name.as_str() {
                    "sin" => unary(f32::sin),
                    "cos" => unary(f32::cos),
                    "abs" => unary(f32::abs),
                    "sqrt" => unary(f32::sqrt),
                    "floor" => unary(f32::floor),
                    "min" if values.len() == 2 => zip(&values[0], &values[1], f32::min),
                    "max" if values.len() == 2 => zip(&values[0], &values[1], f32::max),
                    _ => None,
                };
                if let Some(folded) = result.and_then(from_constant) {
                    return folded;
                }
            }
        }
    }
    folded
}
