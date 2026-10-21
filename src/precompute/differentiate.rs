//! Automatic differentiation of the expressions of the language, to compute the normal of a surface
//! (the gradient of its signed distance field) exactly instead of estimating it with finite differences.
//!
//! The derivative is symbolic: it is an [`Expr`] again, so it goes through the same optimizations
//! as any other expression (see [`fold`](super::optimize::fold) and [`optimized_body`](super::optimize::optimized_body)).
//! An expression is differentiated with respect to the components of one variable, usually the `ray`,
//! and the derivative of a vector is the vector of the derivatives of its components.

use anyhow::{Result, bail};

use crate::{
    language::parser::{Arg, BinOp, Expr},
    precompute::optimize::{components, constant, fold},
};

/// The number of components of each variable, as `(name, components)`. A name that isn't in it is a float.
pub type Sizes = [(String, usize)];

/// The derivative of `expr` with respect to the component `axis` of the variable `var`.
/// It has as many components as `expr`.
pub fn partial_derivative(expr: &Expr, var: &str, axis: usize, sizes: &Sizes) -> Result<Expr> {
    let size = size_of(var, sizes);
    if axis >= size {
        bail!("`{var}` has {size} component(s), there is no component {axis}");
    }
    let diff = Diff { var, axis, sizes };
    Ok(fold(&diff.d(expr)?))
}

/// The gradient of the float `expr` with respect to the variable `var`: a tuple of the partial
/// derivatives, or just the derivative when `var` is a float. `expr` has to be a float, to differentiate
/// a vector take its components first (`(expr).x`).
pub fn gradient(expr: &Expr, var: &str, sizes: &Sizes) -> Result<Expr> {
    let size = size_of(var, sizes);
    let partial = |axis| partial_derivative(expr, var, axis, sizes);
    Ok(match size {
        1 => partial(0)?,
        n => Expr::Tuple((0..n).map(partial).collect::<Result<_>>()?),
    })
}

fn size_of(name: &str, sizes: &Sizes) -> usize {
    sizes.iter().find(|(n, _)| n == name).map_or(1, |(_, s)| *s)
}

struct Diff<'a> {
    var: &'a str,
    axis: usize,
    sizes: &'a Sizes,
}

fn num(value: f32) -> Expr {
    Expr::Float(value)
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call {
        path: vec![name.to_string()],
        args: args
            .into_iter()
            .map(|value| Arg { name: None, value })
            .collect(),
    }
}

fn binary(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr::Binary {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    }
}

/// Whether `e` is known to be a zero (of any size)
fn is_zero(e: &Expr) -> bool {
    constant(e).is_some_and(|values| values.iter().all(|v| *v == 0.0))
}

/// Whether `e` is the float `1`
fn is_one(e: &Expr) -> bool {
    constant(e).is_some_and(|values| values == [1.0])
}

// The operations below drop the zeros and ones that differentiating creates, so the result stays
// readable. A zero has the size of the expression it is the derivative of, which they keep.
impl Diff<'_> {
    fn width(&self, e: &Expr) -> usize {
        components(e, self.sizes)
    }

    fn zero(&self, width: usize) -> Expr {
        match width {
            1 => num(0.0),
            n => Expr::Tuple(vec![num(0.0); n]),
        }
    }

    fn add(&self, a: Expr, b: Expr) -> Expr {
        if is_zero(&a) && self.width(&b) >= self.width(&a) {
            b
        } else if is_zero(&b) && self.width(&a) >= self.width(&b) {
            a
        } else {
            binary(BinOp::Add, a, b)
        }
    }

    fn sub(&self, a: Expr, b: Expr) -> Expr {
        if is_zero(&b) && self.width(&a) >= self.width(&b) {
            a
        } else if is_zero(&a) && self.width(&b) >= self.width(&a) {
            self.neg(b)
        } else {
            binary(BinOp::Sub, a, b)
        }
    }

    fn neg(&self, a: Expr) -> Expr {
        self.mul(num(-1.0), a)
    }

    fn mul(&self, a: Expr, b: Expr) -> Expr {
        if is_zero(&a) || is_zero(&b) {
            self.zero(self.width(&a).max(self.width(&b)))
        } else if is_one(&a) {
            b
        } else if is_one(&b) {
            a
        } else {
            binary(BinOp::Mul, a, b)
        }
    }

    fn div(&self, a: Expr, b: Expr) -> Expr {
        if is_zero(&a) {
            self.zero(self.width(&a).max(self.width(&b)))
        } else if is_one(&b) {
            a
        } else {
            binary(BinOp::Div, a, b)
        }
    }

    /// The dot product, written out when one of the vectors is a constant (like the derivative of the
    /// `ray`, which is `(1, 0, 0)`) so that the zeros disappear
    fn dot(&self, a: Expr, b: Expr) -> Expr {
        if is_zero(&a) || is_zero(&b) {
            return num(0.0);
        }
        let (vector, constants) = match (constant(&a), constant(&b)) {
            (_, Some(c)) if c.len() > 1 => (a, c),
            (Some(c), _) if c.len() > 1 => (b, c),
            _ => return call("dot", vec![a, b]),
        };
        let mut sum = num(0.0);
        for (value, component) in constants.into_iter().zip(["x", "y", "z", "w"]) {
            if value == 0.0 {
                continue;
            }
            let picked = Expr::Swizzle {
                base: Box::new(vector.clone()),
                components: component.to_string(),
            };
            sum = self.add(sum, self.mul(picked, num(value)));
        }
        fold(&sum)
    }

    /// The derivative of `e`, with as many components as `e`
    fn d(&self, e: &Expr) -> Result<Expr> {
        Ok(match e {
            Expr::Int(_) | Expr::Float(_) => num(0.0),
            Expr::Path(path) => match path.as_slice() {
                [name] if name == self.var => self.unit(),
                [name] => self.zero(size_of(name, self.sizes)),
                _ => bail!("`{}` is not a value", path.join("::")),
            },
            Expr::Tuple(items) => {
                Expr::Tuple(items.iter().map(|i| self.d(i)).collect::<Result<_>>()?)
            }
            Expr::Swizzle { base, components } => {
                let base = self.d(base)?;
                // folded now, so that a constant component is seen as a zero or a one by the caller
                fold(&Expr::Swizzle {
                    base: Box::new(base),
                    components: components.clone(),
                })
            }
            Expr::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs)?,
            Expr::Call { path, args } => {
                let [name] = path.as_slice() else {
                    bail!("cannot differentiate `{}`", path.join("::"));
                };
                if let Some(named) = args.iter().find_map(|a| a.name.as_ref()) {
                    bail!("`{name}` does not take named arguments (`{named}:`)");
                }
                let args: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
                self.function(name, &args)?
            }
            Expr::ModifierCall { path, .. } => bail!("`.{}(...)` is not a value", path.join("::")),
        })
    }

    /// The derivative of the variable itself: 1 for the component we differentiate by, 0 for the others
    fn unit(&self) -> Expr {
        match size_of(self.var, self.sizes) {
            1 => num(1.0),
            n => Expr::Tuple((0..n).map(|i| num((i == self.axis) as u8 as f32)).collect()),
        }
    }

    fn binary(&self, op: BinOp, a: &Expr, b: &Expr) -> Result<Expr> {
        let (da, db) = (self.d(a)?, self.d(b)?);
        Ok(match op {
            BinOp::Add => self.add(da, db),
            BinOp::Sub => self.sub(da, db),
            // (ab)' = a'b + ab'
            BinOp::Mul => {
                let left = self.mul(da, b.clone());
                let right = self.mul(a.clone(), db);
                self.add(left, right)
            }
            // (a/b)' = (a'b - ab') / b²
            BinOp::Div if is_zero(&db) => self.div(da, b.clone()),
            BinOp::Div => {
                let left = self.mul(da, b.clone());
                let right = self.mul(a.clone(), db);
                let numerator = self.sub(left, right);
                self.div(numerator, self.mul(b.clone(), b.clone()))
            }
        })
    }

    /// The derivative of a call to a glsl function. Functions that are a combination of others are
    /// rewritten with them, the others are known by their derivative.
    fn function(&self, name: &str, args: &[&Expr]) -> Result<Expr> {
        let chain =
            |outer: Expr, inner: &Expr| -> Result<Expr> { Ok(self.mul(outer, self.d(inner)?)) };
        let u = |i: usize| args[i].clone();
        Ok(match (name, args) {
            ("sin", [x]) => chain(call("cos", vec![u(0)]), x)?,
            ("cos", [x]) => chain(self.neg(call("sin", vec![u(0)])), x)?,
            ("tan", [x]) => {
                let cos = call("cos", vec![u(0)]);
                chain(self.div(num(1.0), self.mul(cos.clone(), cos)), x)?
            }
            ("asin", [x]) => {
                let root = call("sqrt", vec![self.sub(num(1.0), self.mul(u(0), u(0)))]);
                chain(self.div(num(1.0), root), x)?
            }
            ("acos", [x]) => {
                let root = call("sqrt", vec![self.sub(num(1.0), self.mul(u(0), u(0)))]);
                chain(self.div(num(-1.0), root), x)?
            }
            ("atan", [x]) => {
                let denominator = self.add(num(1.0), self.mul(u(0), u(0)));
                chain(self.div(num(1.0), denominator), x)?
            }
            // atan(y, x)
            ("atan", [y, x]) => {
                let (dy, dx) = (self.d(y)?, self.d(x)?);
                let numerator = self.sub(self.mul(dy, (*x).clone()), self.mul((*y).clone(), dx));
                let denominator = self.add(
                    self.mul((*x).clone(), (*x).clone()),
                    self.mul((*y).clone(), (*y).clone()),
                );
                self.div(numerator, denominator)
            }
            ("sinh", [x]) => chain(call("cosh", vec![u(0)]), x)?,
            ("cosh", [x]) => chain(call("sinh", vec![u(0)]), x)?,
            ("tanh", [x]) => {
                let tanh = call("tanh", vec![u(0)]);
                chain(self.sub(num(1.0), self.mul(tanh.clone(), tanh)), x)?
            }
            ("exp", [x]) => chain(call("exp", vec![u(0)]), x)?,
            ("log", [x]) => chain(self.div(num(1.0), u(0)), x)?,
            ("exp2", [x]) => chain(
                self.mul(call("exp2", vec![u(0)]), num(std::f32::consts::LN_2)),
                x,
            )?,
            ("log2", [x]) => {
                let slope = self.mul(u(0), num(std::f32::consts::LN_2));
                chain(self.div(num(1.0), slope), x)?
            }
            ("sqrt", [x]) => {
                let slope = self.mul(num(2.0), call("sqrt", vec![u(0)]));
                chain(self.div(num(1.0), slope), x)?
            }
            ("inversesqrt", [x]) => {
                let root = call("sqrt", vec![u(0)]);
                let slope = self.mul(num(-0.5), self.div(num(1.0), self.mul(u(0), root)));
                chain(slope, x)?
            }
            ("radians", [x]) => chain(num(std::f32::consts::PI / 180.0), x)?,
            ("degrees", [x]) => chain(num(180.0 / std::f32::consts::PI), x)?,
            ("abs", [x]) => chain(call("sign", vec![u(0)]), x)?,
            // piecewise constant
            ("sign" | "floor" | "ceil", [x]) => self.zero(self.width(x)),
            ("fract", [x]) => self.d(x)?,
            ("pow", [x, y]) => {
                // (x^y)' = y x^(y-1) x' + x^y ln(x) y'
                let (dx, dy) = (self.d(x)?, self.d(y)?);
                let power = self.mul(
                    (*y).clone(),
                    call("pow", vec![u(0), self.sub(u(1), num(1.0))]),
                );
                let by_base = self.mul(power, dx);
                if is_zero(&dy) {
                    by_base
                } else {
                    let slope = self.mul(call("pow", vec![u(0), u(1)]), call("log", vec![u(0)]));
                    self.add(by_base, self.mul(slope, dy))
                }
            }
            // mod(x, y) = x - y floor(x / y)
            ("mod", [_, _]) => {
                let floor = call("floor", vec![binary(BinOp::Div, u(0), u(1))]);
                self.d(&binary(BinOp::Sub, u(0), binary(BinOp::Mul, u(1), floor)))?
            }
            // which one is picked does not depend on the variable, only the derivative of the picked one counts
            ("min" | "max", [a, b]) => {
                let (da, db) = (self.d(a)?, self.d(b)?);
                // 1 where `a` is the biggest. step(float, genType) is valid whichever of the two is a float
                let a_is_bigger = call("step", vec![num(0.0), self.sub(u(0), u(1))]);
                let (for_a, for_b) = if name == "max" {
                    (a_is_bigger.clone(), self.sub(num(1.0), a_is_bigger))
                } else {
                    (self.sub(num(1.0), a_is_bigger.clone()), a_is_bigger)
                };
                self.add(self.mul(da, for_a), self.mul(db, for_b))
            }
            ("clamp", [x, low, high]) => {
                let max = call("max", vec![(*x).clone(), (*low).clone()]);
                self.d(&call("min", vec![max, (*high).clone()]))?
            }
            ("mix", [a, b, t]) => {
                let blend = self.add(
                    self.mul((*a).clone(), self.sub(num(1.0), (*t).clone())),
                    self.mul((*b).clone(), (*t).clone()),
                );
                self.d(&blend)?
            }
            ("length", [x]) if self.width(x) == 1 => chain(call("sign", vec![u(0)]), x)?,
            ("length", [x]) => {
                // |x|' = x . x' / |x|
                let along = self.dot(u(0), self.d(x)?);
                self.div(along, call("length", vec![u(0)]))
            }
            ("distance", [_, _]) => {
                self.d(&call("length", vec![binary(BinOp::Sub, u(0), u(1))]))?
            }
            ("normalize", [_]) => self.d(&binary(BinOp::Div, u(0), call("length", vec![u(0)])))?,
            ("dot", [a, b]) => {
                let (da, db) = (self.d(a)?, self.d(b)?);
                let left = self.dot(da, u(1));
                let right = self.dot(u(0), db);
                self.add(left, right)
            }
            _ => bail!(
                "cannot differentiate `{name}` with {} argument(s)",
                args.len()
            ),
        })
    }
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

    /// Evaluates the expression with `ray` (and `k`, a float) like the shader would
    fn eval(e: &Expr, ray: [f32; 3], k: f32) -> Vec<f32> {
        let zip = |a: Vec<f32>, b: Vec<f32>, f: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
            let n = a.len().max(b.len());
            (0..n)
                .map(|i| f(a[i.min(a.len() - 1)], b[i.min(b.len() - 1)]))
                .collect()
        };
        let ev = |e: &Expr| eval(e, ray, k);
        match e {
            Expr::Int(v) => vec![*v as f32],
            Expr::Float(v) => vec![*v],
            Expr::Path(p) if p == &["ray"] => ray.to_vec(),
            Expr::Path(p) if p == &["k"] => vec![k],
            Expr::Path(p) => panic!("unknown {p:?}"),
            Expr::Tuple(items) => items.iter().flat_map(ev).collect(),
            Expr::Swizzle { base, components } => {
                let base = ev(base);
                components
                    .chars()
                    .map(|c| {
                        base[["x", "y", "z", "w"]
                            .iter()
                            .position(|x| x.starts_with(c))
                            .unwrap()]
                    })
                    .collect()
            }
            Expr::Binary { op, lhs, rhs } => zip(ev(lhs), ev(rhs), &|a, b| match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => a / b,
            }),
            Expr::Call { path, args } => {
                let a: Vec<Vec<f32>> = args.iter().map(|a| ev(&a.value)).collect();
                let map = |f: fn(f32) -> f32| a[0].iter().map(|v| f(*v)).collect::<Vec<_>>();
                match path[0].as_str() {
                    "sin" => map(f32::sin),
                    "cos" => map(f32::cos),
                    "tan" => map(f32::tan),
                    "sqrt" => map(f32::sqrt),
                    "exp" => map(f32::exp),
                    "log" => map(f32::ln),
                    "abs" => map(f32::abs),
                    "sign" => map(f32::signum),
                    "tanh" => map(f32::tanh),
                    "atan" if a.len() == 1 => map(f32::atan),
                    "atan" => zip(a[0].clone(), a[1].clone(), &f32::atan2),
                    "pow" => zip(a[0].clone(), a[1].clone(), &f32::powf),
                    "min" => zip(a[0].clone(), a[1].clone(), &f32::min),
                    "max" => zip(a[0].clone(), a[1].clone(), &f32::max),
                    "step" => zip(a[0].clone(), a[1].clone(), &|e, x| (x >= e) as u8 as f32),
                    "clamp" => zip(
                        zip(a[0].clone(), a[1].clone(), &f32::max),
                        a[2].clone(),
                        &f32::min,
                    ),
                    "mix" => {
                        let kept = zip(a[0].clone(), a[2].clone(), &|x, t| x * (1.0 - t));
                        let taken = zip(a[1].clone(), a[2].clone(), &|y, t| y * t);
                        zip(kept, taken, &|x, y| x + y)
                    }
                    "normalize" => {
                        let n = a[0].iter().map(|v| v * v).sum::<f32>().sqrt();
                        a[0].iter().map(|v| v / n).collect()
                    }
                    "distance" => vec![
                        a[0].iter()
                            .zip(&a[1])
                            .map(|(x, y)| (x - y) * (x - y))
                            .sum::<f32>()
                            .sqrt(),
                    ],
                    "length" => vec![a[0].iter().map(|v| v * v).sum::<f32>().sqrt()],
                    "dot" => vec![a[0].iter().zip(&a[1]).map(|(x, y)| x * y).sum()],
                    other => panic!("not evaluated: {other}"),
                }
            }
            Expr::ModifierCall { .. } => panic!(),
        }
    }

    /// Compares the gradient of `src` with central differences, at a few points
    fn check(src: &str) {
        let expr = parse(src);
        let sizes = vec![("ray".to_string(), 3)];
        let grad = gradient(&expr, "ray", &sizes).unwrap_or_else(|e| panic!("{src}: {e}"));
        let h = 1e-3;
        for point in [[0.3, -0.7, 1.1], [1.4, 0.2, -0.6], [-0.8, 0.9, 0.5]] {
            let exact = eval(&grad, point, 0.7);
            assert_eq!(exact.len(), 3, "{src}");
            for axis in 0..3 {
                let (mut hi, mut lo) = (point, point);
                hi[axis] += h;
                lo[axis] -= h;
                let estimate = (eval(&expr, hi, 0.7)[0] - eval(&expr, lo, 0.7)[0]) / (2.0 * h);
                assert!(
                    (exact[axis] - estimate).abs() < 2e-2 * (1.0 + estimate.abs()),
                    "{src} at {point:?}, axis {axis}: {} but finite differences say {estimate}",
                    exact[axis]
                );
            }
        }
    }

    #[test]
    fn arithmetic() {
        check("ray.x * ray.y + ray.z");
        check("ray.x / (1 + ray.y * ray.y) - 3 * ray.z");
        check("(ray * 2 - (1, 0, k)).y * ray.x");
    }

    #[test]
    fn functions() {
        check("sin(ray.x) * cos(ray.y) + tan(ray.z * 0.3)");
        check("sqrt(1 + ray.x * ray.x) + exp(ray.y) + log(2 + ray.z * ray.z)");
        check("pow(2 + ray.x, ray.y) + pow(ray.z + 3, 2.5)");
        check("atan(ray.x, 2 + ray.y) + tanh(ray.z)");
        check("abs(ray.x) + abs(ray.y - 0.1) * ray.z");
    }

    #[test]
    fn distance_fields() {
        check("length(ray) - 1");
        check("length(ray - (0.5, 0.1, 0.2)) - k");
        check("length(ray.xz) - 0.5");
        // the Box of the standard library
        check(
            "length(max(abs(ray) - (0.4, 0.5, 0.6), 0.0)) + min(max(abs(ray).x - 0.4, max(abs(ray).y - 0.5, abs(ray).z - 0.6)), 0.0)",
        );
        check("normalize(ray).x + dot(ray, (1, 2, 3)) + distance(ray, (1, 1, 1))");
        check("dot(ray * ray.x, (1, 0, 2)) + length(ray - (0.5, 0.1, 0.2)) * length(ray.yz)");
    }

    #[test]
    fn rewritten_functions() {
        check("mix(ray.x, ray.y * ray.y, 0.3 + ray.z * 0.1)");
        check("clamp(ray.x * 2, -0.5, 0.8) + max(ray.y, ray.z)");
        check("max(ray, 0.25).y * min(ray, (0.1, 0.2, 0.3)).z");
    }

    #[test]
    fn constants_are_gone() {
        let sizes = vec![("ray".to_string(), 3)];
        assert_eq!(
            gradient(&parse("ray.x * 2 + k * ray.y"), "ray", &sizes).unwrap(),
            Expr::Tuple(vec![parse("2"), parse("k"), num(0.0)])
        );
        // a variable that doesn't change is a constant
        assert_eq!(
            gradient(&parse("sin(k)"), "ray", &sizes).unwrap(),
            Expr::Tuple(vec![num(0.0), num(0.0), num(0.0)])
        );
        // a float variable has a float derivative
        let sizes = vec![("ray".to_string(), 3), ("a".to_string(), 1)];
        assert_eq!(
            gradient(&parse("a * a"), "a", &sizes).unwrap(),
            parse("a + a")
        );
    }

    #[test]
    fn errors() {
        let sizes = vec![("ray".to_string(), 3)];
        assert!(gradient(&parse("smoothstep(0, 1, ray.x)"), "ray", &sizes).is_err());
        assert!(gradient(&parse("unknown(ray.x)"), "ray", &sizes).is_err());
        assert!(partial_derivative(&parse("ray.x"), "ray", 3, &sizes).is_err());
    }
}
