use anyhow::{Result, anyhow, bail};

use crate::language::{
    definitions::Function,
    glsl_functions,
    parser::{Arg, BinOp, Expr},
    resolve::Namespace,
};

/// How many functions can be inlined into each other, to stop recursive functions
pub const MAX_INLINE_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy)]
pub struct Vec2(pub f32, pub f32);

#[derive(Debug, Clone, Copy)]
pub struct Vec3(pub f32, pub f32, pub f32);

#[derive(Debug, Clone, Copy)]
pub struct Vec4(pub f32, pub f32, pub f32, pub f32);

mod private {
    pub trait Sealed {}
    impl Sealed for i32 {}
    impl Sealed for f32 {}
    impl Sealed for super::Vec2 {}
    impl Sealed for super::Vec3 {}
    impl Sealed for super::Vec4 {}
}

pub trait IsElementaryType: private::Sealed {
    /// The glsl literal of the value (`1.0`, `vec3(1, 0, 0)`...). Floats always have a decimal point,
    /// since `1` would be an int in glsl.
    fn to_glsl_string(&self) -> String;
    /// The name of the type in glsl
    fn glsl_type() -> &'static str
    where
        Self: Sized;
    /// Reads a constant of this type from an expression: a number, or a tuple of numbers of the right size
    /// for vectors. A float is accepted where an int is expected, and the reverse (an int is truncated).
    fn from_expr(expr: &Expr) -> Result<Self>
    where
        Self: Sized;
}

impl IsElementaryType for i32 {
    fn glsl_type() -> &'static str {
        "int"
    }
    fn to_glsl_string(&self) -> String {
        self.to_string()
    }
    fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Int(v) => Ok(v.clone()),
            Expr::Float(v) => Ok(v.clone() as i32),
            _ => Err(anyhow!("Cannot convert {:#?} to integer", expr)),
        }
    }
}

impl IsElementaryType for f32 {
    fn glsl_type() -> &'static str {
        "float"
    }
    fn to_glsl_string(&self) -> String {
        let s = self.to_string();
        if s.contains('.') {
            s
        } else {
            format!("{}.0", s)
        }
    }
    fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Int(v) => Ok(v.clone() as f32),
            Expr::Float(v) => Ok(v.clone()),
            _ => Err(anyhow!("Cannot convert {:#?} to float", expr)),
        }
    }
}

impl IsElementaryType for Vec2 {
    fn glsl_type() -> &'static str {
        "vec2"
    }
    fn to_glsl_string(&self) -> String {
        format!("vec2({}, {})", self.0, self.1)
    }
    fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Tuple(vec) => {
                if vec.len() != 2 {
                    return Err(anyhow!("Expected a vec2, got a vec{}", vec.len()));
                }
                let x = vec[0].clone();
                let y = vec[1].clone();
                Ok(Vec2(
                    IsElementaryType::from_expr(&x)?,
                    IsElementaryType::from_expr(&y)?,
                ))
            }
            _ => Err(anyhow!("Cannot convert {:#?} to vec2", expr)),
        }
    }
}

impl IsElementaryType for Vec3 {
    fn glsl_type() -> &'static str {
        "vec3"
    }
    fn to_glsl_string(&self) -> String {
        format!("vec3({}, {}, {})", self.0, self.1, self.2)
    }
    fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Tuple(vec) => {
                if vec.len() != 3 {
                    return Err(anyhow!("Expected a vec3, got a vec{}", vec.len()));
                }
                let x = vec[0].clone();
                let y = vec[1].clone();
                let z = vec[2].clone();
                Ok(Vec3(
                    IsElementaryType::from_expr(&x)?,
                    IsElementaryType::from_expr(&y)?,
                    IsElementaryType::from_expr(&z)?,
                ))
            }
            _ => Err(anyhow!("Cannot convert {:#?} to vec3", expr)),
        }
    }
}

impl IsElementaryType for Vec4 {
    fn glsl_type() -> &'static str {
        "vec4"
    }
    fn to_glsl_string(&self) -> String {
        format!("vec4({}, {}, {}, {})", self.0, self.1, self.2, self.3)
    }
    fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Tuple(vec) => {
                if vec.len() != 4 {
                    return Err(anyhow!("Expected a vec4, got a vec{}", vec.len()));
                }
                let x = vec[0].clone();
                let y = vec[1].clone();
                let z = vec[2].clone();
                let w = vec[3].clone();
                Ok(Vec4(
                    IsElementaryType::from_expr(&x)?,
                    IsElementaryType::from_expr(&y)?,
                    IsElementaryType::from_expr(&z)?,
                    IsElementaryType::from_expr(&w)?,
                ))
            }
            _ => Err(anyhow!("Cannot convert {:#?} to vec4", expr)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Evaluable<T: IsElementaryType> {
    Literal(T),
    /// A reference to a variable, only its name is known
    Variable(String),
    // TODO: Stronger types
    RawExpression(String),
}

impl<T: IsElementaryType> Evaluable<T> {
    /// The glsl code that gives the value: the literal, the name of the variable, or the expression.
    pub fn to_glsl(&self) -> String {
        match self {
            Self::Literal(value) => value.to_glsl_string(),
            Self::Variable(name) => name.clone(),
            Self::RawExpression(value) => value.clone(),
        }
    }

    /// A constant value.
    pub fn new(literal: T) -> Self {
        Self::Literal(literal)
    }

    /// Converts an expression, using the `namespace` to find the functions it calls.
    /// Parameters and variables are replaced by their value before this, so the only name
    /// that can be left is the `ray`.
    pub fn from_expr(expr: &Expr, namespace: &Namespace) -> Result<Self> {
        Self::from_expr_with(expr, namespace, &["ray"])
    }

    /// Same as [`Evaluable::from_expr`], with the names of the variables that exist
    pub fn from_expr_with(expr: &Expr, namespace: &Namespace, variables: &[&str]) -> Result<Self> {
        if let Expr::Call { path, .. } = expr {
            if let Some((function, _)) = namespace.resolve_in::<Function>(path)? {
                let returned = function.return_type.glsl_type();
                // an int can be used where a float is expected
                if returned != T::glsl_type() && !(returned == "int" && T::glsl_type() == "float") {
                    bail!(
                        "`{}` returns a {returned}, expected a {}",
                        function.name,
                        T::glsl_type()
                    );
                }
            }
        }
        let expr = expand_functions(expr, namespace, 0)?;
        check_variables(&expr, variables)?;
        // In a float, `1 / 2` must not be an integer division
        let ints_as_floats = T::glsl_type() == "float";
        Ok(match &expr {
            Expr::Int(_) | Expr::Float(_) => Self::Literal(IsElementaryType::from_expr(&expr)?),
            Expr::Tuple(items) if items.iter().all(is_number) => {
                Self::Literal(IsElementaryType::from_expr(&expr)?)
            }
            Expr::Tuple(items) => {
                let ty = format!("vec{}", items.len());
                if ty != T::glsl_type() {
                    bail!("Expected a {}, got a {ty}", T::glsl_type());
                }
                Self::RawExpression(expr_to_glsl(&expr, ints_as_floats)?)
            }
            Expr::Path(path) => match path.as_slice() {
                [name] => Self::Variable(name.clone()),
                // `mat::Gold`, `shapes::translate`...: things that live in a namespace, not values
                _ => bail!("`{}` is not a value", path.join("::")),
            },
            Expr::Call { .. } | Expr::Binary { .. } => {
                Self::RawExpression(expr_to_glsl(&expr, ints_as_floats)?)
            }
            Expr::Swizzle { components, .. } => {
                let ty = match components.len() {
                    1 => "float".to_string(),
                    n => format!("vec{n}"),
                };
                if ty != T::glsl_type() {
                    bail!("`.{components}` is a {ty}, expected a {}", T::glsl_type());
                }
                Self::RawExpression(expr_to_glsl(&expr, ints_as_floats)?)
            }
            Expr::ModifierCall { path, .. } => {
                bail!("`.{}(...)` is not a value", path.join("::"))
            }
        })
    }
}

/// Replaces the calls to user functions by their body. Each function is expanded in the namespace
/// it is defined in, the arguments in the namespace of the caller. What is left are only values,
/// operators and calls to glsl functions.
pub fn expand_functions(expr: &Expr, namespace: &Namespace, depth: usize) -> Result<Expr> {
    check_depth(depth)?;
    Ok(match expr {
        Expr::Int(_) | Expr::Float(_) | Expr::Path(_) | Expr::ModifierCall { .. } => expr.clone(),
        Expr::Tuple(items) => Expr::Tuple(
            items
                .iter()
                .map(|e| expand_functions(e, namespace, depth))
                .collect::<Result<_>>()?,
        ),
        Expr::Swizzle { base, components } => Expr::Swizzle {
            base: Box::new(expand_functions(base, namespace, depth)?),
            components: components.clone(),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(expand_functions(lhs, namespace, depth)?),
            rhs: Box::new(expand_functions(rhs, namespace, depth)?),
        },
        Expr::Call { path, args } => {
            let args = expand_arguments(args, namespace, depth)?;
            // Shapes and objects are not functions, they are expanded later on
            if namespace
                .resolve_in::<crate::language::definitions::Definition>(path)
                .is_ok_and(|d| d.is_some())
            {
                return Ok(Expr::Call {
                    path: path.clone(),
                    args,
                });
            }
            match namespace.resolve_in::<Function>(path)? {
                Some((function, function_namespace)) => {
                    expand_functions(&function.inline(&args)?, function_namespace, depth + 1)?
                }
                None => Expr::Call {
                    path: path.clone(),
                    args,
                },
            }
        }
    })
}

/// The value of an expression made only of numbers and operators, like `(1, 2 * 3, 0.5)`.
/// `count` is the number of floats expected: 1 for a float, 3 for a vec3. The functions have to
/// be expanded already, see [`expand_functions`].
pub fn constant_floats(expr: &Expr, count: usize) -> Result<Vec<f32>> {
    /// Computes a number made of literals, `+ - * /` and swizzles of constant tuples.
    fn number(expr: &Expr) -> Result<f32> {
        Ok(match expr {
            Expr::Int(v) => *v as f32,
            Expr::Float(v) => *v,
            Expr::Binary { op, lhs, rhs } => {
                let (a, b) = (number(lhs)?, number(rhs)?);
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                }
            }
            Expr::Swizzle { .. } => match constant_swizzle(expr) {
                Some(picked @ (Expr::Int(_) | Expr::Float(_))) => number(&picked)?,
                _ => bail!("expected a constant number, like `(1, 2).x`"),
            },
            _ => bail!("expected a constant number, this is not known before the shader runs"),
        })
    }
    // `(1, 2, 3).zy` is the constant `(3, 2)`
    let folded;
    let expr = match constant_swizzle(expr) {
        Some(e) => {
            folded = e;
            &folded
        }
        None => expr,
    };
    match expr {
        Expr::Tuple(items) if count > 1 => {
            if items.len() != count {
                bail!("expected {count} numbers, got {}", items.len());
            }
            items.iter().map(number).collect()
        }
        _ if count == 1 => Ok(vec![number(expr)?]),
        _ => bail!("expected {count} numbers, like `(0, 1, 0)`"),
    }
}

/// The swizzle of a tuple, as the tuple (or the single value) it picks
pub(crate) fn constant_swizzle(expr: &Expr) -> Option<Expr> {
    let Expr::Swizzle { base, components } = expr else {
        return None;
    };
    let base = constant_swizzle(base).unwrap_or_else(|| (**base).clone());
    let Expr::Tuple(items) = base else {
        return None;
    };
    let mut picked = Vec::new();
    for c in components.chars() {
        let index = "xyzw"
            .find(c)
            .or_else(|| "rgba".find(c))
            .or_else(|| "stpq".find(c))?;
        picked.push(items.get(index)?.clone());
    }
    Some(if picked.len() == 1 {
        picked.remove(0)
    } else {
        Expr::Tuple(picked)
    })
}

/// An error if the expression uses a single-name path that is not in `variables`.
/// Longer paths (`mat::Gold`) are namespaced things and are not checked here.
fn check_variables(expr: &Expr, variables: &[&str]) -> Result<()> {
    match expr {
        Expr::Int(_) | Expr::Float(_) => Ok(()),
        Expr::Path(path) => match path.as_slice() {
            [name] if !variables.contains(&name.as_str()) => {
                bail!("Unknown variable `{name}`")
            }
            _ => Ok(()),
        },
        Expr::Tuple(items) => items.iter().try_for_each(|e| check_variables(e, variables)),
        Expr::Swizzle { base, .. } => check_variables(base, variables),
        Expr::Binary { lhs, rhs, .. } => {
            check_variables(lhs, variables)?;
            check_variables(rhs, variables)
        }
        Expr::Call { args, .. } => args
            .iter()
            .try_for_each(|a| check_variables(&a.value, variables)),
        Expr::ModifierCall { .. } => Ok(()),
    }
}

/// Runs [`expand_functions`] on the value of each argument, keeping their names.
pub fn expand_arguments(args: &[Arg], namespace: &Namespace, depth: usize) -> Result<Vec<Arg>> {
    args.iter()
        .map(|arg| {
            Ok(Arg {
                name: arg.name.clone(),
                value: expand_functions(&arg.value, namespace, depth)?,
            })
        })
        .collect()
}

/// An error once functions have been inlined into each other more than `MAX_INLINE_DEPTH` levels deep
/// (a function that calls itself forever).
fn check_depth(depth: usize) -> Result<()> {
    if depth > MAX_INLINE_DEPTH {
        bail!(
            "Recursion limit reached: functions cannot call each other more than {MAX_INLINE_DEPTH} levels deep"
        );
    }
    Ok(())
}

/// Whether the expression is a plain int or float literal.
fn is_number(expr: &Expr) -> bool {
    matches!(expr, Expr::Int(_) | Expr::Float(_))
}

/// Converts an expression into a glsl expression. Binary operations are always parenthesized.
/// The functions have to be expanded already, see [`expand_functions`].
pub(crate) fn expr_to_glsl(expr: &Expr, ints_as_floats: bool) -> Result<String> {
    let recurse = |e: &Expr| expr_to_glsl(e, ints_as_floats);
    Ok(match expr {
        Expr::Int(v) if ints_as_floats => (*v as f32).to_glsl_string(),
        Expr::Int(v) => v.to_glsl_string(),
        Expr::Float(v) => v.to_glsl_string(),
        Expr::Tuple(items) => format!("vec{}({})", items.len(), join_glsl(items.iter(), &recurse)?),
        Expr::Path(path) => match path.as_slice() {
            [name] => name.clone(),
            _ => bail!("`{}` is not a value", path.join("::")),
        },
        Expr::Swizzle { base, components } => format!("{}.{components}", recurse(base)?),
        Expr::Binary { op, lhs, rhs } => {
            let op = match op {
                BinOp::Add => '+',
                BinOp::Sub => '-',
                BinOp::Mul => '*',
                BinOp::Div => '/',
            };
            format!("({} {op} {})", recurse(lhs)?, recurse(rhs)?)
        }
        Expr::Call { path, args } => {
            let [name] = path.as_slice() else {
                bail!(
                    "`{}` is not a function that returns a value",
                    path.join("::")
                );
            };
            let function =
                glsl_functions::lookup(name).ok_or_else(|| anyhow!("Unknown function `{name}`"))?;
            if !(function.min_args..=function.max_args).contains(&args.len()) {
                bail!(
                    "`{name}` takes {} argument(s), got {}",
                    if function.min_args == function.max_args {
                        function.min_args.to_string()
                    } else {
                        format!("{} to {}", function.min_args, function.max_args)
                    },
                    args.len()
                );
            }
            if let Some(named) = args.iter().find_map(|a| a.name.as_ref()) {
                bail!("`{name}` is a glsl function, it does not take named arguments (`{named}:`)");
            }
            format!(
                "{name}({})",
                join_glsl(args.iter().map(|a| &a.value), &recurse)?
            )
        }
        Expr::ModifierCall { path, .. } => bail!("`.{}(...)` is not a value", path.join("::")),
    })
}

/// Converts each expression with `convert` and joins them with `, `, for the items of a vector or the arguments of a call.
fn join_glsl<'a>(
    exprs: impl Iterator<Item = &'a Expr>,
    convert: &dyn Fn(&Expr) -> Result<String>,
) -> Result<String> {
    Ok(exprs.map(convert).collect::<Result<Vec<_>>>()?.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{parser, resolve};

    fn field(src: &str) -> Expr {
        let file = parser::parse(&format!("material M {{ a: {src} }}")).unwrap();
        let parser::Item::Material { mut fields, .. } = file.items.into_iter().next().unwrap()
        else {
            panic!()
        };
        fields.remove(0).1
    }

    fn glsl<T: IsElementaryType>(src: &str) -> String {
        Evaluable::<T>::from_expr_with(&field(src), &Namespace::new(), &["a", "size"])
            .unwrap()
            .to_glsl()
    }

    fn namespace(src: &str) -> Namespace {
        resolve::process_file(parser::parse(src).unwrap(), std::path::Path::new(".")).unwrap()
    }

    #[test]
    fn literals_variables_and_binary() {
        assert!(matches!(
            Evaluable::<f32>::from_expr(&field("1.5"), &Namespace::new()).unwrap(),
            Evaluable::Literal(_)
        ));
        assert_eq!(glsl::<f32>("size"), "size");
        assert_eq!(glsl::<f32>("1 + 2 * size"), "(1.0 + (2.0 * size))");
        assert_eq!(glsl::<f32>("(1 + 2) * 3"), "((1.0 + 2.0) * 3.0)");
    }

    #[test]
    fn tuples_and_calls() {
        assert_eq!(glsl::<Vec3>("(a, 1, 2.5)"), "vec3(a, 1, 2.5)");
        assert_eq!(
            glsl::<f32>("max(length((a, 1)), 2.0)"),
            "max(length(vec2(a, 1.0)), 2.0)"
        );
        assert!(matches!(
            Evaluable::<Vec3>::from_expr(&field("(1, 2, 3)"), &Namespace::new()).unwrap(),
            Evaluable::Literal(_)
        ));
    }

    #[test]
    fn calls_user_functions() {
        let ns = namespace(
            "function double(float x) float { output: x * 2 }
             function quad(float x) float { output: double(double(x)) }
             function vec(float x) vec3 { output: (x, x, x) }",
        );
        let eval = |src: &str| Evaluable::<f32>::from_expr_with(&field(src), &ns, &["a"]);
        assert_eq!(eval("quad(a)").unwrap().to_glsl(), "((a * 2.0) * 2.0)");
        // inlining a function of only literals still goes through a raw expression
        assert_eq!(
            eval("max(double(1), 3)").unwrap().to_glsl(),
            "max((1.0 * 2.0), 3.0)"
        );
        // the return type is checked
        assert!(eval("vec(1)").is_err());
        assert!(Evaluable::<Vec3>::from_expr(&field("vec(1)"), &ns).is_ok());
    }

    #[test]
    fn swizzles() {
        assert_eq!(glsl::<f32>("a.x"), "a.x");
        assert_eq!(glsl::<Vec2>("size.zx"), "size.zx");
        assert_eq!(glsl::<Vec3>("(a, 1, 2).zyx"), "vec3(a, 1, 2).zyx");
        assert_eq!(
            glsl::<f32>("length((a, 1, 2).xy.yx) + a.r"),
            "(length(vec3(a, 1.0, 2.0).xy.yx) + a.r)"
        );
        let e =
            |src: &str| Evaluable::<Vec3>::from_expr_with(&field(src), &Namespace::new(), &["a"]);
        // wrong size, mixed sets
        assert!(e("a.xy").is_err());
        assert!(parser::parse("material M { a: ray.xg }").is_err());
        assert!(parser::parse("material M { a: ray.xyzwx }").is_err());
        assert_eq!(
            constant_floats(&field("(1, 2, 3).zy"), 2).unwrap(),
            vec![3.0, 2.0]
        );
        assert_eq!(
            constant_floats(&field("(1, 2, 3).y * 2"), 1).unwrap(),
            vec![4.0]
        );
    }

    #[test]
    fn recursion_is_limited() {
        let ns = namespace(
            "function f(float x) float { output: g(x) }
             function g(float x) float { output: f(x) }",
        );
        let err = Evaluable::<f32>::from_expr(&field("f(1)"), &ns).unwrap_err();
        assert!(err.to_string().contains("Recursion limit"));
    }

    #[test]
    fn errors() {
        let err = |src: &str| Evaluable::<f32>::from_expr(&field(src), &Namespace::new()).is_err();
        assert!(err("mat::Gold"));
        assert!(err("nope(1)"));
        assert!(err("max(1)"));
        assert!(err("max(a: 1, 2)"));
        assert!(Evaluable::<Vec3>::from_expr(&field("(ray, 1)"), &Namespace::new()).is_err());
        // names that are not defined
        let err = Evaluable::<f32>::from_expr(&field("1 + nope"), &Namespace::new()).unwrap_err();
        assert_eq!(err.to_string(), "Unknown variable `nope`");
        assert!(Evaluable::<f32>::from_expr(&field("ray"), &Namespace::new()).is_ok());
    }
}
