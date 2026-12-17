//! Turns the parsed `shape` / `object` / `transformer` / `scene` definitions ([`parser::Def`])
//! into [`Definition`]s: validated, typed and ready to be stored in a namespace.
//!
//! A definition is a *template*: it takes parameters, so it can only become an actual
//! scene object once it is called with arguments. Here we only check that the definition
//! itself is well-formed and convert everything that can be converted ahead of time
//! (parameter types and default values).

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, anyhow, bail};

use crate::language::{
    parser::{self, Arg, Body, DefBody, DefKind, Expr, FunctionDef},
    values::{IsElementaryType, Vec2, Vec3, Vec4},
};
use crate::{
    fragment_shader_builder::object::{Placement, RayTransformation, get_new_id},
    language::{
        resolve::Namespace,
        values::{Evaluable, constant_floats, expand_functions},
    },
    precompute::{cost, normal, optimize},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    Int,
    Float,
    Vec2,
    Vec3,
    Vec4,
    /// The point being evaluated, always a vec3 in glsl
    Ray,
    /// Only for transformers: a shape, seen as a float (its distance at the ray) in the body.
    /// The first one is the shape the transformer is applied to, the others are arguments.
    Shape,
}

impl ParamType {
    /// The type written in the language (`float`, `vec3`, `ray`...), an error if it is unknown.
    pub fn from_name(name: &str) -> Result<Self> {
        Ok(match name {
            "int" => Self::Int,
            "float" => Self::Float,
            "vec2" => Self::Vec2,
            "vec3" => Self::Vec3,
            "vec4" => Self::Vec4,
            "ray" => Self::Ray,
            "shape" => Self::Shape,
            _ => bail!("unknown type `{name}`"),
        })
    }

    /// The glsl type used for a parameter of this type: a `ray` is a `vec3` and a `shape` is a `float` (its distance).
    pub fn glsl_type(&self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Float | Self::Shape => "float",
            Self::Vec2 => "vec2",
            Self::Vec3 | Self::Ray => "vec3",
            Self::Vec4 => "vec4",
        }
    }
}

/// A default value, already converted to the type of its parameter
#[derive(Debug, Clone, Copy)]
pub enum DefaultValue {
    Int(i32),
    Float(f32),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
}

impl DefaultValue {
    /// Converts the default value written in a parameter to the type `ty`. It has to be a constant,
    /// and `ray` and `shape` parameters cannot have one.
    fn from_expr(ty: ParamType, expr: &Expr) -> Result<Self> {
        Ok(match ty {
            ParamType::Int => Self::Int(IsElementaryType::from_expr(expr)?),
            ParamType::Float => Self::Float(IsElementaryType::from_expr(expr)?),
            ParamType::Vec2 => Self::Vec2(IsElementaryType::from_expr(expr)?),
            ParamType::Vec3 => Self::Vec3(IsElementaryType::from_expr(expr)?),
            ParamType::Vec4 => Self::Vec4(IsElementaryType::from_expr(expr)?),
            ParamType::Ray => bail!("a `ray` cannot have a default value"),
            ParamType::Shape => bail!("a `shape` cannot have a default value"),
        })
    }

    /// The glsl literal of the value, such as `vec3(1.0, 0.0, 0.0)`.
    pub fn to_glsl(&self) -> String {
        match self {
            Self::Int(v) => v.to_glsl_string(),
            Self::Float(v) => v.to_glsl_string(),
            Self::Vec2(v) => v.to_glsl_string(),
            Self::Vec3(v) => v.to_glsl_string(),
            Self::Vec4(v) => v.to_glsl_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub ty: ParamType,
    /// `None` means the caller has to provide the argument
    pub default: Option<DefaultValue>,
}

#[derive(Debug, Clone)]
pub enum DefinitionBody {
    /// Raw glsl, the code of a function that takes the parameters
    Glsl(String),
    /// Variables and outputs written in the language itself, resolved when the definition is called
    Expressions(Body),
}

#[derive(Debug, Clone)]
pub struct Definition {
    pub kind: DefKind,
    pub name: String,
    pub params: Vec<Parameter>,
    pub body: DefinitionBody,
    /// Written with `simple` instead of `glsl`: the objects that use it skip the bounding box test and
    /// have their normal estimated, see [`Shape::is_simple`](crate::fragment_shader_builder::object::Shape::is_simple)
    pub simple: bool,
}

impl Definition {
    /// Validates a parsed definition and converts it
    pub fn from_parsed(def: parser::Def) -> Result<Self> {
        let context = format!("in {} `{}`", kind_name(def.kind), def.name);
        Self::convert(def).context(context)
    }

    /// Does the checks of [`from_parsed`](Self::from_parsed): which kinds can take `shape` or `ray` parameters,
    /// how many `ray`s are expected (exactly one for glsl, at most one otherwise), and that scenes are not glsl.
    fn convert(def: parser::Def) -> Result<Self> {
        let params = convert_params(&def.params)?;
        let ray_count = params.iter().filter(|p| p.ty == ParamType::Ray).count();
        let shape_count = params.iter().filter(|p| p.ty == ParamType::Shape).count();
        if shape_count > 0 && def.kind != DefKind::Transformer {
            bail!("only transformers can take a `shape` parameter");
        }

        let body = match def.body {
            DefBody::Glsl(code) => {
                if matches!(def.kind, DefKind::Scene) {
                    bail!("a scene cannot be written in glsl");
                }
                DefinitionBody::Glsl(code)
            }
            DefBody::Body(body) => {
                check_body(def.kind, &params, &body)?;
                DefinitionBody::Expressions(body)
            }
        };

        let is_glsl = matches!(body, DefinitionBody::Glsl(_));
        match def.kind {
            // Raw glsl has to declare its `ray`. Expression bodies may omit it: when a shape only
            // combines existing shapes, the ray is implied for them. Even when declared, it does
            // not have to be passed to the shapes used in the body. A transformer that takes
            // shapes only gets their distances, so its glsl does not need the ray either.
            DefKind::Transformer if shape_count > 0 && is_glsl && ray_count > 1 => {
                bail!("expected at most one `ray` parameter, found {ray_count}")
            }
            DefKind::Transformer if shape_count > 0 => {}
            DefKind::Shape | DefKind::Transformer if is_glsl && ray_count != 1 => {
                bail!("glsl definitions need exactly one `ray` parameter, found {ray_count}")
            }
            DefKind::Shape | DefKind::Transformer if ray_count > 1 => {
                bail!("expected at most one `ray` parameter, found {ray_count}")
            }
            DefKind::Object | DefKind::Scene if ray_count != 0 => {
                bail!("only shapes and transformers can take a `ray` parameter")
            }
            _ => {}
        }

        Ok(Self {
            kind: def.kind,
            name: def.name,
            params,
            body,
            simple: def.simple,
        })
    }
}

/// The keyword of a kind of definition, used in the error messages.
pub fn kind_name(kind: DefKind) -> &'static str {
    match kind {
        DefKind::Shape => "shape",
        DefKind::Scene => "scene",
        DefKind::Object => "object",
        DefKind::Transformer => "transformer",
    }
}

/// Converts the parameters and their defaults. Names have to be unique, and a parameter without a default
/// cannot follow one that has a default.
fn convert_params(parsed: &[parser::Param]) -> Result<Vec<Parameter>> {
    let mut seen = HashSet::new();
    let mut params: Vec<Parameter> = Vec::new();
    for p in parsed {
        if !seen.insert(p.name.as_str()) {
            bail!("parameter `{}` is defined twice", p.name);
        }
        let ty = ParamType::from_name(&p.ty)?;
        let default = p
            .default
            .as_ref()
            .map(|expr| DefaultValue::from_expr(ty, expr))
            .transpose()
            .with_context(|| format!("invalid default value for parameter `{}`", p.name))?;
        if default.is_none() && params.last().is_some_and(|prev| prev.default.is_some()) {
            bail!(
                "parameter `{}` has no default value but follows one that has",
                p.name
            );
        }
        params.push(Parameter {
            name: p.name.clone(),
            ty,
            default,
        });
    }
    Ok(params)
}

/// Checks that variables don't reuse the name of a parameter or of another variable, and that shapes and
/// transformers have exactly one output.
fn check_body(kind: DefKind, params: &[Parameter], body: &Body) -> Result<()> {
    let mut names: HashSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
    for (name, _) in &body.variables {
        if !names.insert(name) {
            return Err(anyhow!("`{name}` is already defined"));
        }
    }
    // Only objects and scenes can produce several outputs
    if matches!(kind, DefKind::Shape | DefKind::Transformer) && body.outputs.len() != 1 {
        bail!(
            "expected exactly one output, found {} (only objects and scenes can have several)",
            body.outputs.len()
        );
    }
    Ok(())
}

// Functions

/// A function that returns a value. It is kept as an expression tree and inlined
/// at each call (see [`Function::inline`]), which keeps it easy to differentiate later.
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: ParamType,
    pub body: Body,
}

impl Function {
    /// Validates a parsed function and converts it, adding its name to the errors.
    pub fn from_parsed(def: FunctionDef) -> Result<Self> {
        let context = format!("in function `{}`", def.name);
        Self::convert(def).context(context)
    }

    /// Does the checks of [`from_parsed`](Self::from_parsed): a function cannot take or return a `ray` or a
    /// `shape` (use a `vec3` or a `float`), and its body must have exactly one output.
    fn convert(def: FunctionDef) -> Result<Self> {
        let params = convert_params(&def.params)?;
        // A ray can be passed as an argument (it is a vec3), but a function cannot declare one
        if let Some(p) = params.iter().find(|p| p.ty == ParamType::Ray) {
            bail!(
                "parameter `{}`: functions cannot take a `ray`, use a vec3",
                p.name
            );
        }
        if let Some(p) = params.iter().find(|p| p.ty == ParamType::Shape) {
            bail!("parameter `{}`: functions cannot take a `shape`", p.name);
        }
        let return_type = ParamType::from_name(&def.return_type)?;
        if return_type == ParamType::Ray {
            bail!("functions cannot return a `ray`, use a vec3");
        }
        if return_type == ParamType::Shape {
            bail!("functions cannot return a `shape`, use a float");
        }
        check_body(DefKind::Shape, &params, &def.body)?;
        Ok(Self {
            name: def.name,
            params,
            return_type,
            body: def.body,
        })
    }

    /// Replaces the call with the body of the function, the parameters being replaced by the arguments.
    /// Recursion is allowed, it is up to the caller to limit how many times it inlines.
    pub fn inline(&self, args: &[Arg]) -> Result<Expr> {
        let scope = bind_arguments(&self.params, args)
            .with_context(|| format!("in call to `{}`", self.name))?;
        Ok(evaluate_body(&self.body, scope).remove(0))
    }
}

/// Replaces the parameters (and then the variables, in order) by their value in the outputs of a body
pub(crate) fn evaluate_body(body: &Body, mut scope: HashMap<String, Expr>) -> Vec<Expr> {
    for (name, value) in &body.variables {
        let value = substitute(value, &scope);
        scope.insert(name.clone(), value);
    }
    body.outputs.iter().map(|e| substitute(e, &scope)).collect()
}

impl Definition {
    /// The parameters that are shapes, in order. A transformer that has some does not change the
    /// ray: it combines shapes into a new one (see `shapes::shape_modifier`).
    pub fn shape_params(&self) -> Vec<&Parameter> {
        self.params
            .iter()
            .filter(|p| p.ty == ParamType::Shape)
            .collect()
    }

    /// For the standard transformers `translate`, `scale`, `rotate` and `shear`: where they move a
    /// point, so that lights can follow them. `None` for any other transformer.
    /// The arguments have to be constants.
    pub fn placement(&self, args: &[Arg], namespace: &Namespace) -> Result<Option<Placement>> {
        if !namespace.is_std() || self.kind != DefKind::Transformer {
            return Ok(None);
        }
        let params: Vec<Parameter> = self
            .params
            .iter()
            .filter(|p| p.ty != ParamType::Ray)
            .cloned()
            .collect();
        let scope = bind_arguments(&params, args)?;
        let floats = |name: &str, count: usize| -> Result<Vec<f32>> {
            let value = expand_functions(&scope[name], namespace, 0)?;
            constant_floats(&value, count)
                .with_context(|| format!("invalid value for parameter `{name}`"))
        };
        let vec3 = |name: &str| -> Result<[f32; 3]> {
            let v = floats(name, 3)?;
            Ok([v[0], v[1], v[2]])
        };
        let vec2 = |name: &str| -> Result<[f32; 2]> {
            let v = floats(name, 2)?;
            Ok([v[0], v[1]])
        };
        Ok(Some(match self.name.as_str() {
            "translate" => Placement::Translate(vec3("translation")?),
            "scale" => Placement::Scale(floats("factor", 1)?[0]),
            "rotate" => Placement::Rotate(vec3("angles")?),
            "shear" => Placement::Shear {
                x: vec2("x_shear")?,
                y: vec2("y_shear")?,
                z: vec2("z_shear")?,
            },
            _ => return Ok(None),
        }))
    }

    /// The change a transformer makes to the ray of the shape it is applied to.
    /// The `ray` parameter is implicit, `args` are only the other parameters.
    pub fn ray_transformation(
        &self,
        args: &[Arg],
        namespace: &Namespace,
    ) -> Result<RayTransformation> {
        let context = || format!("in call to transformer `{}`", self.name);
        if self.kind != DefKind::Transformer {
            bail!(
                "`{}` is a {}, not a transformer",
                self.name,
                kind_name(self.kind)
            );
        }
        if !self.shape_params().is_empty() {
            bail!(
                "`{}` takes shapes, it does not transform the ray",
                self.name
            );
        }
        let params: Vec<Parameter> = self
            .params
            .iter()
            .filter(|p| p.ty != ParamType::Ray)
            .cloned()
            .collect();
        let mut scope = bind_arguments(&params, args).with_context(context)?;
        let ray = self.params.iter().find(|p| p.ty == ParamType::Ray);

        match &self.body {
            DefinitionBody::Expressions(body) => {
                if let Some(ray) = ray {
                    scope.insert(ray.name.clone(), Expr::Path(vec!["ray".to_string()]));
                }
                let output = evaluate_body(body, scope).remove(0);
                // checks that the output is a valid vec3
                Evaluable::<Vec3>::from_expr(&output, namespace).with_context(context)?;
                // A sub-expression used several times (like `around_z` of `rotate`) is computed once,
                // in a function of its own since a transformation is an expression
                let expanded = expand_functions(&output, namespace, 0).with_context(context)?;
                let body = optimize::optimized_body(&expanded, &[("ray", 3)])?;
                let cost = cost::body_cost(&expanded, &[("ray", 3)]);
                let transformation = if let Some(inline) = body
                    .strip_prefix("return ")
                    .and_then(|b| b.strip_suffix(';'))
                {
                    RayTransformation::new(inline.to_string())
                } else {
                    let name = format!("transform_{}_{}", self.name, get_new_id());
                    let function = format!("vec3 {name}(vec3 ray) {{\n    {body}\n}}");
                    RayTransformation::with_functions(
                        format!("{name}(ray)"),
                        vec![(name, function)],
                    )
                };
                // the gradient of the objects it transforms needs its derivative
                Ok(match normal::jacobian_body(&expanded) {
                    Some(jacobian) => {
                        let name = format!("jacobian_{}_{}", self.name, get_new_id());
                        let function =
                            format!("mat3 {name}(vec3 ray) {{\n    {}\n}}", jacobian.body);
                        transformation.with_jacobian(name, function, jacobian.cost)
                    }
                    None => transformation,
                }
                .with_cost(cost))
            }
            DefinitionBody::Glsl(code) => {
                let mut values = HashMap::new();
                for param in &params {
                    let value = &scope[&param.name];
                    values.insert(
                        param.name.clone(),
                        param_value_glsl(param.ty, value, namespace)?,
                    );
                }
                match single_expression(code) {
                    // `p - translation` or `return p - translation;`: the parameters are replaced by
                    // their value, and the ray by the ray of the object
                    Some(expression) => {
                        if let Some(ray) = ray {
                            values.insert(ray.name.clone(), "ray".to_string());
                        }
                        return Ok(RayTransformation::new(replace_identifiers(
                            &expression,
                            &values,
                        ))
                        .with_simple(self.simple));
                    }
                    // Anything longer becomes a function that takes the parameters as arguments
                    None => {
                        if code.trim().is_empty() {
                            return Err(anyhow!("the glsl transformer is empty"))
                                .with_context(context);
                        }
                        let name = format!("glsl_{}_{}", self.name, get_new_id());
                        let declaration = self
                            .params
                            .iter()
                            .map(|p| format!("{} {}", p.ty.glsl_type(), p.name))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let call_args = self
                            .params
                            .iter()
                            .map(|p| match p.ty {
                                ParamType::Ray => "ray".to_string(),
                                _ => values[&p.name].clone(),
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        let function = format!("vec3 {name}({declaration}) {{\n{code}\n}}");
                        return Ok(RayTransformation::with_functions(
                            format!("{name}({call_args})"),
                            vec![(name, function)],
                        )
                        .with_simple(self.simple));
                    }
                }
            }
        }
    }
}

/// The glsl expression of an argument given to a parameter of type `ty`. It can use `ray` and other
/// glsl-side values, since it is converted with [`Evaluable`]. A `shape` is not a value.
pub(crate) fn param_value_glsl(
    ty: ParamType,
    expr: &Expr,
    namespace: &Namespace,
) -> Result<String> {
    Ok(match ty {
        ParamType::Int => Evaluable::<i32>::from_expr(expr, namespace)?.to_glsl(),
        ParamType::Float => Evaluable::<f32>::from_expr(expr, namespace)?.to_glsl(),
        ParamType::Vec2 => Evaluable::<Vec2>::from_expr(expr, namespace)?.to_glsl(),
        ParamType::Vec3 | ParamType::Ray => {
            Evaluable::<Vec3>::from_expr(expr, namespace)?.to_glsl()
        }
        ParamType::Vec4 => Evaluable::<Vec4>::from_expr(expr, namespace)?.to_glsl(),
        ParamType::Shape => bail!("a shape is not a value"),
    })
}

/// A glsl body without `return` is already an expression (`p - translation`). One with a `return`
/// is accepted when it is the only statement. `None` for anything longer.
fn single_expression(code: &str) -> Option<String> {
    let code = code.trim();
    let code = code.strip_suffix(';').unwrap_or(code).trim();
    let expression = match code.strip_prefix("return") {
        Some(rest) if rest.starts_with(char::is_whitespace) || rest.starts_with('(') => rest.trim(),
        _ => code,
    };
    if expression.is_empty() || expression.contains(';') || expression.contains("return") {
        return None;
    }
    Some(format!("({expression})"))
}

/// Replaces whole identifiers only, `p` is not replaced inside `pos` or `p2`
fn replace_identifiers(code: &str, replacements: &HashMap<String, String>) -> String {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut result = String::with_capacity(code.len());
    let mut chars = code.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !is_ident(c) {
            result.push(c);
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(i, next)) = chars.peek() {
            if !is_ident(next) {
                break;
            }
            end = i + next.len_utf8();
            chars.next();
        }
        let word = &code[start..end];
        // a number like `1e5` or `2.0f` is not an identifier
        match replacements.get(word) {
            Some(value) if !c.is_ascii_digit() => result.push_str(value),
            _ => result.push_str(word),
        }
    }
    result
}

/// Matches positional and named arguments with the parameters, filling in the defaults
pub fn bind_arguments(params: &[Parameter], args: &[Arg]) -> Result<HashMap<String, Expr>> {
    let mut bound: HashMap<String, Expr> = HashMap::new();
    let mut positional = params.iter();
    let mut seen_named = false;
    for arg in args {
        let param = match &arg.name {
            None => {
                if seen_named {
                    bail!("positional arguments cannot follow named arguments");
                }
                positional.next().ok_or_else(|| {
                    anyhow!("too many arguments, expected at most {}", params.len())
                })?
            }
            Some(name) => {
                seen_named = true;
                params
                    .iter()
                    .find(|p| &p.name == name)
                    .ok_or_else(|| anyhow!("no parameter named `{name}`"))?
            }
        };
        if bound
            .insert(param.name.clone(), arg.value.clone())
            .is_some()
        {
            bail!("parameter `{}` is given twice", param.name);
        }
    }
    for param in params {
        if !bound.contains_key(&param.name) {
            let default = param
                .default
                .as_ref()
                .ok_or_else(|| anyhow!("missing argument `{}`", param.name))?;
            bound.insert(param.name.clone(), default.to_expr());
        }
    }
    Ok(bound)
}

/// Replaces the single-name paths found in `scope` by their value
fn substitute(expr: &Expr, scope: &HashMap<String, Expr>) -> Expr {
    let args = |args: &[Arg]| {
        args.iter()
            .map(|a| Arg {
                name: a.name.clone(),
                value: substitute(&a.value, scope),
            })
            .collect()
    };
    match expr {
        Expr::Int(_) | Expr::Float(_) => expr.clone(),
        Expr::Path(path) => match path.as_slice() {
            [name] => scope.get(name).cloned().unwrap_or_else(|| expr.clone()),
            _ => expr.clone(),
        },
        Expr::Tuple(items) => Expr::Tuple(items.iter().map(|e| substitute(e, scope)).collect()),
        Expr::Call { path, args: a } => Expr::Call {
            path: path.clone(),
            args: args(a),
        },
        Expr::ModifierCall {
            receiver,
            path,
            args: a,
        } => Expr::ModifierCall {
            receiver: Box::new(substitute(receiver, scope)),
            path: path.clone(),
            args: args(a),
        },
        Expr::Swizzle { base, components } => Expr::Swizzle {
            base: Box::new(substitute(base, scope)),
            components: components.clone(),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(substitute(lhs, scope)),
            rhs: Box::new(substitute(rhs, scope)),
        },
    }
}

impl DefaultValue {
    /// The value as an expression of the language (a number, or a tuple of numbers), so that it can be bound
    /// like an argument when the caller doesn't give one.
    pub fn to_expr(&self) -> Expr {
        let f = |v: f32| Expr::Float(v);
        match *self {
            Self::Int(v) => Expr::Int(v),
            Self::Float(v) => f(v),
            Self::Vec2(Vec2(x, y)) => Expr::Tuple(vec![f(x), f(y)]),
            Self::Vec3(Vec3(x, y, z)) => Expr::Tuple(vec![f(x), f(y), f(z)]),
            Self::Vec4(Vec4(x, y, z, w)) => Expr::Tuple(vec![f(x), f(y), f(z), f(w)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{parser, resolve::Namespace, values::Evaluable};

    fn function(src: &str) -> Result<Function> {
        let file = parser::parse(src)?;
        let parser::Item::Function(def) = file.items.into_iter().next().unwrap() else {
            panic!("not a function")
        };
        Function::from_parsed(def)
    }

    fn call(src: &str) -> parser::Expr {
        let file = parser::parse(&format!("material M {{ a: {src} }}")).unwrap();
        let parser::Item::Material { mut fields, .. } = file.items.into_iter().next().unwrap()
        else {
            panic!()
        };
        fields.remove(0).1
    }

    fn call_args(src: &str) -> Vec<Arg> {
        let Expr::Call { args, .. } = call(src) else {
            panic!()
        };
        args
    }

    #[test]
    fn inlines_with_variables_defaults_and_named_args() {
        let f = function(
            "function area(float w, float h = 2) float { let half = w / 2 output: half * h }",
        )
        .unwrap();
        let Expr::Call { args, .. } = call("area(ray + 1)") else {
            panic!()
        };
        let glsl = Evaluable::<f32>::from_expr(&f.inline(&args).unwrap(), &Namespace::new())
            .unwrap()
            .to_glsl();
        assert_eq!(glsl, "(((ray + 1.0) / 2.0) * 2.0)");

        let Expr::Call { args, .. } = call("area(h: ray, w: 3)") else {
            panic!()
        };
        let glsl = Evaluable::<f32>::from_expr(&f.inline(&args).unwrap(), &Namespace::new())
            .unwrap()
            .to_glsl();
        assert_eq!(glsl, "(1.5 * ray)");
    }

    #[test]
    fn transformer_becomes_ray_transformation() {
        let file = parser::parse(
            "transformer translate(ray p, vec3 translation) { output: p - translation }",
        )
        .unwrap();
        let parser::Item::Def(def) = file.items.into_iter().next().unwrap() else {
            panic!()
        };
        let transformer = Definition::from_parsed(def).unwrap();
        let Expr::Call { args, .. } = call("translate((1.0, -0.5, 0))") else {
            panic!()
        };
        let t = transformer
            .ray_transformation(&args, &Namespace::new())
            .unwrap();
        assert_eq!(t.expression(), "(ray - vec3(1.0, -0.5, 0.0))");
        assert!(
            transformer
                .ray_transformation(&[], &Namespace::new())
                .is_err()
        );
    }

    #[test]
    fn glsl_transformer_renames_ray_and_binds_parameters() {
        let file = parser::parse(
            "transformer shift(ray p, vec3 by, float k = 2) glsl { p * k - by + p2 }",
        )
        .unwrap();
        let parser::Item::Def(def) = file.items.into_iter().next().unwrap() else {
            panic!()
        };
        let transformer = Definition::from_parsed(def).unwrap();
        let Expr::Call { args, .. } = call("shift((1.0, 0, 0))") else {
            panic!()
        };
        let t = transformer
            .ray_transformation(&args, &Namespace::new())
            .unwrap();
        // `p2` is another identifier, it is left alone
        assert_eq!(t.expression(), "(ray * 2.0 - vec3(1, 0, 0) + p2)");

        let returning = parser::parse("transformer id(ray p) glsl { return p; }").unwrap();
        let parser::Item::Def(def) = returning.items.into_iter().next().unwrap() else {
            panic!()
        };
        let t = Definition::from_parsed(def)
            .unwrap()
            .ray_transformation(&[], &Namespace::new())
            .unwrap();
        assert_eq!(t.expression(), "(ray)");

        // several statements: a function that takes the parameters as arguments
        let long =
            parser::parse("transformer bad(ray p, float k) glsl { vec3 q = p * k; return q; }")
                .unwrap();
        let parser::Item::Def(def) = long.items.into_iter().next().unwrap() else {
            panic!()
        };
        let t = Definition::from_parsed(def)
            .unwrap()
            .ray_transformation(&call_args("bad(3)"), &Namespace::new())
            .unwrap();
        assert!(
            t.expression().starts_with("glsl_bad_") && t.expression().ends_with("(ray, 3.0)"),
            "{t:?}"
        );
        let (name, code) = &t.functions()[0];
        assert!(t.expression().starts_with(name.as_str()));
        assert!(
            code.starts_with(&format!("vec3 {name}(vec3 p, float k) {{")),
            "{code}"
        );
        assert!(code.contains("vec3 q = p * k;"));
    }

    #[test]
    fn rejects_bad_functions() {
        assert!(function("function f(ray p) float { output: 1 }").is_err());
        assert!(function("function f(float x) ray { output: 1 }").is_err());
        assert!(function("function f(float x) float { output: 1 output: 2 }").is_err());
    }
}
