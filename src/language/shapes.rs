//! Evaluates the expressions that make shapes, objects and scenes.
//!
//! A shape is a set of glsl functions (see [`Shape`]), so calling a shape, combining shapes or
//! transforming one all just define a new function that calls the previous ones with the same `ray`:
//! this is how the ray is implicit for every shape used inside the definition of another.

use std::{collections::HashMap, rc::Rc};

use anyhow::{Context, Result, anyhow, bail};

use crate::{
    fragment_shader_builder::{
        materials::{ArbitraryMaterial, Material},
        object::{ArbitraryObject, Bound, Light, SceneItem, Shape, get_new_id},
        scene::Scene,
    },
    language::{
        definitions::{
            DefaultValue, Definition, DefinitionBody, Function, ParamType, Parameter,
            bind_arguments, evaluate_body, kind_name, param_value_glsl,
        },
        glsl_functions,
        parser::{Arg, DefKind, Expr},
        resolve::Namespace,
        values::{
            Evaluable, MAX_INLINE_DEPTH, Vec3, constant_floats, expand_arguments, expand_functions,
        },
    },
    precompute::{cost, normal, optimize},
};

/// What an expression of shapes and objects gives
#[derive(Debug)]
pub enum Value {
    Shape(Shape),
    /// A light that has no material yet, so no color
    Light(Light),
    /// An `object` definition can have several outputs
    Objects(Vec<SceneItem>),
}

/// Builds all the objects of a scene. Shapes need a material to be shown, so they are errors.
pub fn evaluate_scene(definition: &Definition, namespace: &Namespace) -> Result<Scene> {
    let context = || format!("in scene `{}`", definition.name);
    if definition.kind != DefKind::Scene {
        bail!(
            "`{}` is a {}, not a scene",
            definition.name,
            kind_name(definition.kind)
        );
    }
    let DefinitionBody::Expressions(body) = &definition.body else {
        bail!("a scene cannot be written in glsl");
    };
    let mut scene = Scene::new();
    for output in evaluate_body(body, HashMap::new()) {
        let value = evaluate(&output, namespace, 0).with_context(context)?;
        for item in into_objects(value, "a scene output").with_context(context)? {
            scene.add_item(item);
        }
    }
    Ok(scene)
}

/// The scene items of a value. A shape or a light without a material is an error: `what` says where it was found.
fn into_objects(value: Value, what: &str) -> Result<Vec<SceneItem>> {
    match value {
        Value::Objects(objects) => Ok(objects),
        Value::Light(_) => {
            bail!("{what} is a light without a material, apply one with `.material(...)`")
        }
        Value::Shape(_) => {
            bail!("{what} is a shape without a material, apply one with `.material(...)`")
        }
    }
}

/// An error once shapes and objects have called each other more than `MAX_INLINE_DEPTH` levels deep,
/// which stops infinite recursion.
fn check_depth(depth: usize) -> Result<()> {
    if depth > MAX_INLINE_DEPTH {
        bail!(
            "Recursion limit reached: shapes and objects cannot call each other more than {MAX_INLINE_DEPTH} levels deep"
        );
    }
    Ok(())
}

/// Evaluates an expression that is a shape or some objects
pub fn evaluate(expr: &Expr, namespace: &Namespace, depth: usize) -> Result<Value> {
    check_depth(depth)?;
    match expr {
        Expr::Call { path, args } if is_value_call(path, namespace)? => {
            float_shape(expr, namespace)
        }
        Expr::Call { path, args } => call(path, args, namespace, depth),
        Expr::ModifierCall {
            receiver,
            path,
            args,
        } => {
            let receiver = evaluate(receiver, namespace, depth)?;
            modify(receiver, path, args, namespace, depth)
        }
        Expr::Path(path) => bail!(
            "`{}` is not a shape or an object (is it a variable that was never defined?)",
            path.join("::")
        ),
        Expr::Int(_)
        | Expr::Float(_)
        | Expr::Tuple(_)
        | Expr::Binary { .. }
        | Expr::Swizzle { .. } => float_shape(expr, namespace),
    }
}

/// Whether a call is a function that returns a value (a user function or a glsl one), not a shape
fn is_value_call(path: &[String], namespace: &Namespace) -> Result<bool> {
    match namespace.resolve_in::<Definition>(path) {
        Ok(Some(_)) => Ok(false),
        Ok(None) => Ok(namespace.resolve_in::<Function>(path)?.is_some()
            || matches!(path, [name] if glsl_functions::lookup(name).is_some())),
        // the name exists but is not a shape or an object, maybe it is a function
        Err(error) => match namespace.resolve_in::<Function>(path) {
            Ok(Some(_)) => Ok(true),
            _ => Err(error),
        },
    }
}

/// A float that depends on the `ray` is a shape: it is the distance to the surface, like
/// `length(ray) - 1`. Without the ray it would be the same distance everywhere.
fn float_shape(expr: &Expr, namespace: &Namespace) -> Result<Value> {
    let expanded = expand_functions(expr, namespace, 0)?;
    if !depends_on_ray(&expanded) {
        bail!("expected a shape or an object, found a value that does not depend on the ray");
    }
    // checks that it is a float
    Evaluable::<f32>::from_expr(expr, namespace)
        .context("a value can only be a shape if it is a float")?;
    let body = optimize::optimized_body(&expanded, &[("ray", 3)])?;
    let shape = Shape::from_function("value", Vec::new(), &body)
        .with_cost(Some(cost::body_cost(&expanded, &[("ray", 3)])));
    Ok(Value::Shape(
        match normal::distance_gradient_body(&expanded) {
            Some(gradient) => shape.with_gradient("value", &gradient.body, gradient.cost),
            None => shape,
        },
    ))
}

/// Whether the variable `ray` is used anywhere in an expression whose functions are already expanded.
fn depends_on_ray(expr: &Expr) -> bool {
    match expr {
        Expr::Path(path) => path.as_slice() == ["ray"],
        Expr::Tuple(items) => items.iter().any(depends_on_ray),
        Expr::Swizzle { base, .. } => depends_on_ray(base),
        Expr::Binary { lhs, rhs, .. } => depends_on_ray(lhs) || depends_on_ray(rhs),
        Expr::Call { args, .. } => args.iter().any(|a| depends_on_ray(&a.value)),
        Expr::Int(_) | Expr::Float(_) | Expr::ModifierCall { .. } => false,
    }
}

/// Evaluates the call of a shape or an object: a definition of the namespace, or one of the built-in
/// `union`, `PointLight` and `SphereLight`.
fn call(path: &[String], args: &[Arg], namespace: &Namespace, depth: usize) -> Result<Value> {
    if let Some((definition, definition_namespace)) = namespace.resolve_in::<Definition>(path)? {
        // `union_smooth(a, b, k)` is `a.union_smooth(b, k)`
        if definition_namespace.is_std() && definition.name == "union_smooth" {
            let [receiver, rest @ ..] = args else {
                bail!("in `union_smooth`: it takes 3 arguments (shape, shape, smoothness), got 0");
            };
            let receiver = evaluate(&receiver.value, namespace, depth + 1)?;
            return modify(receiver, path, rest, namespace, depth);
        }
        let args = expand_arguments(args, namespace, depth)?;
        return call_definition(definition, definition_namespace, &args, depth)
            .with_context(|| format!("in {} `{}`", kind_name(definition.kind), definition.name));
    }
    match path {
        [name] if name == "union" => {
            union(args, namespace, depth).with_context(|| format!("in `{name}`"))
        }
        [name] if name == "PointLight" || name == "SphereLight" => {
            let args = expand_arguments(args, namespace, depth)?;
            light(name, &args, namespace).with_context(|| format!("in `{name}`"))
        }
        _ => bail!("Unknown shape or object `{}`", path.join("::")),
    }
}

/// `args` have already been expanded, see [`expand_arguments`]. The body is understood in the
/// namespace the definition comes from.
fn call_definition(
    definition: &Definition,
    namespace: &Namespace,
    args: &[Arg],
    depth: usize,
) -> Result<Value> {
    let params: Vec<Parameter> = definition
        .params
        .iter()
        .filter(|p| p.ty != ParamType::Ray)
        .cloned()
        .collect();
    let mut scope = bind_arguments(&params, args)?;
    if let Some(ray) = definition.params.iter().find(|p| p.ty == ParamType::Ray) {
        scope.insert(ray.name.clone(), Expr::Path(vec!["ray".to_string()]));
    }

    match (definition.kind, &definition.body) {
        (DefKind::Shape, DefinitionBody::Glsl(code)) => Ok(Value::Shape(glsl_shape(
            definition, code, &scope, namespace,
        )?)),
        (DefKind::Shape, DefinitionBody::Expressions(body)) => {
            let bound = standard_bound(definition, &scope, namespace);
            let output = evaluate_body(body, scope).remove(0);
            match evaluate(&output, namespace, depth + 1)? {
                Value::Shape(shape) => Ok(Value::Shape(match bound {
                    Some(bound) => shape.with_bound(bound),
                    None => shape,
                })),
                Value::Objects(_) | Value::Light(_) => {
                    bail!("a shape cannot return an object, objects have a material")
                }
            }
        }
        (DefKind::Object, DefinitionBody::Expressions(body)) => {
            let mut objects = Vec::new();
            for output in evaluate_body(body, scope) {
                let value = evaluate(&output, namespace, depth + 1)?;
                objects.extend(into_objects(value, "an output of an object")?);
            }
            // The scene skips the whole object when it is far from the ray. The outermost object wins.
            let group = get_new_id();
            for object in &mut objects {
                object.set_group(group);
            }
            Ok(Value::Objects(objects))
        }
        (DefKind::Object, DefinitionBody::Glsl(_)) => bail!("an object cannot be written in glsl"),
        (DefKind::Transformer, _) => bail!(
            "a transformer is applied to a shape, write `shape.{}(...)`",
            definition.name
        ),
        (DefKind::Scene, _) => bail!("a scene cannot be called"),
    }
}

/// Where the surface of the shapes of the standard library is, when their arguments are constants
fn standard_bound(
    definition: &Definition,
    scope: &HashMap<String, Expr>,
    namespace: &Namespace,
) -> Option<Bound> {
    if !namespace.is_std() {
        return None;
    }
    let floats = |name: &str, count: usize| -> Option<Vec<f32>> {
        let value = expand_functions(scope.get(name)?, namespace, 0).ok()?;
        constant_floats(&value, count).ok()
    };
    let sphere = |center: Vec<f32>, radius: f32| Bound::Sphere {
        center: [center[0], center[1], center[2]],
        radius,
    };
    Some(match definition.name.as_str() {
        "Sphere" => sphere(floats("position", 3)?, floats("radius", 1)?[0].abs()),
        "Box" => {
            let d = floats("dimensions", 3)?;
            let radius = 0.5 * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            sphere(floats("position", 3)?, radius)
        }
        "Cylinder" => {
            let (r, h) = (floats("radius", 1)?[0], floats("height", 1)?[0]);
            sphere(floats("position", 3)?, (r * r + h * h / 4.0).sqrt())
        }
        "InfinitePlane" => Bound::Floor,
        _ => return None,
    })
}

/// The glsl code of the shape becomes a function, which takes the parameters as arguments.
fn glsl_shape(
    definition: &Definition,
    code: &str,
    scope: &HashMap<String, Expr>,
    namespace: &Namespace,
) -> Result<Shape> {
    let helper = format!(
        "glsl_{}_{}",
        definition.name,
        crate::fragment_shader_builder::object::get_new_id()
    );
    let declaration = definition
        .params
        .iter()
        .map(|p| format!("{} {}", p.ty.glsl_type(), p.name))
        .collect::<Vec<_>>()
        .join(", ");
    let mut call_args = Vec::new();
    for param in &definition.params {
        call_args.push(match param.ty {
            ParamType::Ray => "ray".to_string(),
            ty => param_value_glsl(ty, &scope[&param.name], namespace)
                .with_context(|| format!("invalid value for parameter `{}`", param.name))?,
        });
    }
    let function = format!("float {helper}({declaration}) {{\n{code}\n}}");
    Ok(Shape::from_function(
        &definition.name,
        vec![(helper.clone(), function)],
        &format!("return {helper}({});", call_args.join(", ")),
    )
    .with_simple(definition.simple))
}

/// `union(a, b, ...)`. The smooth union is `union_smooth` in the standard library.
fn union(args: &[Arg], namespace: &Namespace, depth: usize) -> Result<Value> {
    if let Some(named) = args.iter().find_map(|a| a.name.as_ref()) {
        bail!("it does not take named arguments (`{named}:`)");
    }
    if args.len() < 2 {
        bail!("it takes at least 2 shapes, got {}", args.len());
    }
    let mut shapes = Vec::new();
    for arg in args {
        match evaluate(&arg.value, namespace, depth + 1)? {
            Value::Shape(shape) => shapes.push(shape),
            Value::Objects(_) | Value::Light(_) => bail!("it combines shapes, not objects"),
        }
    }
    let bound = shapes
        .iter()
        .map(Shape::bound)
        .reduce(Bound::merge)
        .unwrap_or(Bound::Unbounded);
    let shape = Shape::combine("union", &shapes, Vec::new(), |entries| {
        let nested = entries
            .iter()
            .map(|e| format!("{e}(ray)"))
            .reduce(|a, b| format!("min({a}, {b})"))
            .unwrap();
        format!("return {nested};")
    });
    // The gradient is the one of the closest shape
    let gradients: Option<Vec<&str>> = shapes.iter().map(Shape::gradient).collect();
    // Every distance is computed, but only the gradient of the closest shape
    let costs: Option<Vec<f32>> = shapes.iter().map(Shape::cost).collect();
    let shape = shape.with_cost(
        costs
            .as_ref()
            .map(|costs| costs.iter().sum::<f32>() + (shapes.len() - 1) as f32),
    );
    let shape = match (gradients, costs) {
        (Some(gradients), Some(costs)) => {
            let mut body = format!(
                "float closest = {}(ray);\n    vec3 g = {}(ray);\n",
                shapes[0].entry(),
                gradients[0]
            );
            for (shape, gradient) in shapes.iter().zip(&gradients).skip(1) {
                body += &format!(
                    "    {{ float d = {}(ray); if (d < closest) {{ closest = d; g = {gradient}(ray); }} }}\n",
                    shape.entry()
                );
            }
            body += "    return g;";
            let slowest = shapes
                .iter()
                .filter_map(Shape::gradient_cost)
                .fold(0.0, f32::max);
            let cost = costs.iter().sum::<f32>() + slowest;
            shape.with_gradient("union", &body, cost)
        }
        _ => shape,
    };
    Ok(Value::Shape(shape.with_bound(bound)))
}

/// `PointLight(position)` and `SphereLight(center, radius)`. Their values have to be constants,
/// since the final position of the light is computed here, not in the shader.
fn light(name: &str, args: &[Arg], namespace: &Namespace) -> Result<Value> {
    let parameter = |name: &str, ty, default| Parameter {
        name: name.to_string(),
        ty,
        default: Some(default),
    };
    let origin = DefaultValue::Vec3(Vec3(0.0, 0.0, 0.0));
    let mut params = vec![parameter(
        if name == "PointLight" {
            "position"
        } else {
            "center"
        },
        ParamType::Vec3,
        origin,
    )];
    if name == "SphereLight" {
        params.push(parameter(
            "radius",
            ParamType::Float,
            DefaultValue::Float(1.0),
        ));
    }
    let scope = bind_arguments(&params, args)?;
    let floats = |param: &str, count| -> Result<Vec<f32>> {
        let value = expand_functions(&scope[param], namespace, 0)?;
        constant_floats(&value, count).with_context(|| format!("invalid `{param}`"))
    };
    Ok(Value::Light(if name == "PointLight" {
        let p = floats("position", 3)?;
        Light::point([p[0], p[1], p[2]])
    } else {
        let c = floats("center", 3)?;
        let radius = floats("radius", 1)?[0];
        if radius < 0.0 {
            bail!("the radius of a light cannot be negative");
        }
        Light::sphere([c[0], c[1], c[2]], radius)
    }))
}

/// `receiver.name(args)`: `.material(path)` or a transformer
fn modify(
    receiver: Value,
    path: &[String],
    args: &[Arg],
    namespace: &Namespace,
    depth: usize,
) -> Result<Value> {
    if path == ["material"] {
        return apply_material(receiver, args, namespace);
    }
    let (transformer, transformer_namespace) = namespace
        .resolve_in::<Definition>(path)?
        .ok_or_else(|| anyhow!("Unknown transformer `{}`", path.join("::")))?;
    let args = expand_arguments(args, namespace, depth)?;
    let context = || format!("in transformer `{}`", transformer.name);
    if !transformer.shape_params().is_empty() {
        return shape_modifier(
            receiver,
            transformer,
            transformer_namespace,
            &args,
            namespace,
            depth,
        )
        .with_context(context);
    }
    let transformation = transformer
        .ray_transformation(&args, transformer_namespace)
        .with_context(context)?;
    // lights need to know where the transformation moves them, and shapes where their bound goes
    let placement = transformer
        .placement(&args, transformer_namespace)
        // a transformer that cannot be known (not constant) is ignored by lights
        .unwrap_or(None);
    let transformation = transformation.with_placement(&transformer.name, placement);
    Ok(match receiver {
        Value::Shape(shape) => Value::Shape(shape.transformed(&transformation)),
        Value::Light(mut light) => {
            light.add_ray_transformation(transformation);
            Value::Light(light)
        }
        Value::Objects(mut objects) => {
            for object in &mut objects {
                object.add_ray_transformation(transformation.clone());
            }
            Value::Objects(objects)
        }
    })
}

/// A transformer that takes shapes, like `transformer intersect(shape a, shape b) { output: max(a, b) }`.
/// The shape it is applied to is its first `shape` parameter, the other ones are arguments. In the
/// body they are floats: the distance of the shape at the ray, so the result is a new shape.
/// `args` have already been expanded, see [`expand_arguments`].
fn shape_modifier(
    receiver: Value,
    definition: &Definition,
    definition_namespace: &Namespace,
    args: &[Arg],
    caller_namespace: &Namespace,
    depth: usize,
) -> Result<Value> {
    let Value::Shape(receiver) = receiver else {
        bail!("it combines shapes, apply it before `.material(...)` and not to a light");
    };
    let shape_params = definition.shape_params();
    if let Some(p) = shape_params.iter().find(|p| p.name == "ray") {
        bail!("a shape parameter cannot be named `{}`", p.name);
    }
    let receiver_name = &shape_params[0].name;
    let params: Vec<Parameter> = definition
        .params
        .iter()
        .filter(|p| p.ty != ParamType::Ray && &p.name != receiver_name)
        .cloned()
        .collect();
    let mut scope = bind_arguments(&params, args)?;
    if let Some(ray) = definition.params.iter().find(|p| p.ty == ParamType::Ray) {
        scope.insert(ray.name.clone(), Expr::Path(vec!["ray".to_string()]));
    }
    // The shapes are evaluated where the transformer is called, in the same order as the parameters
    let mut shapes = vec![receiver];
    for param in &shape_params[1..] {
        let value = evaluate(&scope[&param.name], caller_namespace, depth + 1)
            .with_context(|| format!("invalid value for parameter `{}`", param.name))?;
        match value {
            Value::Shape(shape) => shapes.push(shape),
            Value::Objects(_) | Value::Light(_) => bail!(
                "parameter `{}` has to be a shape, not an object or a light",
                param.name
            ),
        }
    }
    // Inside the body, a shape is the local float that holds its distance
    let names: Vec<String> = shape_params.iter().map(|p| p.name.clone()).collect();
    for name in &names {
        scope.insert(name.clone(), Expr::Path(vec![name.clone()]));
    }
    let locals = |entries: &[&str]| -> String {
        names
            .iter()
            .zip(entries)
            .map(|(name, entry)| format!("float {name} = {entry}(ray);\n    "))
            .collect()
    };

    // The standard `subtract` and `intersect` stay inside of their first shape (`intersect` also of the others)
    let bound = if definition_namespace.is_std() {
        match definition.name.as_str() {
            "subtract" => shapes[0].bound(),
            "intersect" => shapes
                .iter()
                .map(Shape::bound)
                .reduce(Bound::tightest)
                .unwrap(),
            // the smooth union bulges by less than the smoothness
            "union_smooth" => {
                let merged = shapes
                    .iter()
                    .map(Shape::bound)
                    .reduce(Bound::merge)
                    .unwrap();
                match expand_functions(&scope["smoothness"], caller_namespace, 0)
                    .ok()
                    .and_then(|k| constant_floats(&k, 1).ok())
                {
                    Some(k) => merged.grown(k[0].abs()),
                    None => Bound::Unbounded,
                }
            }
            _ => Bound::Unbounded,
        }
    } else {
        Bound::Unbounded
    };
    match &definition.body {
        DefinitionBody::Expressions(body) => {
            let output = evaluate_body(body, scope).remove(0);
            let mut variables = vec!["ray"];
            variables.extend(names.iter().map(String::as_str));
            Evaluable::<f32>::from_expr_with(&output, definition_namespace, &variables)?;
            let expanded = expand_functions(&output, definition_namespace, 0)?;
            let mut sizes = vec![("ray", 3)];
            sizes.extend(names.iter().map(|n| (n.as_str(), 1)));
            let body = optimize::optimized_body(&expanded, &sizes)?;
            // Every shape is computed once, then the body combines them
            let costs: Option<Vec<f32>> = shapes.iter().map(Shape::cost).collect();
            let combined = Shape::combine("modified", &shapes, Vec::new(), |e| {
                format!("{}{body}", locals(e))
            })
            .with_cost(
                costs
                    .as_ref()
                    .map(|costs| costs.iter().sum::<f32>() + cost::body_cost(&expanded, &sizes)),
            );
            // The gradient of the result needs the one of every shape
            let gradients: Option<Vec<&str>> = shapes.iter().map(Shape::gradient).collect();
            let gradient = gradients.zip(costs).and_then(|(gradients, costs)| {
                let code = normal::combination_gradient_body(
                    &expanded,
                    &names.iter().map(String::as_str).collect::<Vec<_>>(),
                )?;
                // every shape is asked for its distance and its gradient
                let gradient_cost = code.cost
                    + costs.iter().sum::<f32>()
                    + shapes.iter().filter_map(Shape::gradient_cost).sum::<f32>();
                let body = code.body;
                let gradient_locals: String = names
                    .iter()
                    .zip(&gradients)
                    .map(|(name, gradient)| format!("vec3 g_{name} = {gradient}(ray);\n    "))
                    .collect();
                Some((
                    format!(
                        "{}{gradient_locals}{body}",
                        locals(&shapes.iter().map(Shape::entry).collect::<Vec<_>>())
                    ),
                    gradient_cost,
                ))
            });
            Ok(Value::Shape(
                match gradient {
                    Some((gradient, cost)) => combined.with_gradient("modified", &gradient, cost),
                    None => combined,
                }
                .with_bound(bound),
            ))
        }
        DefinitionBody::Glsl(code) => {
            let helper = format!("glsl_{}_{}", definition.name, get_new_id());
            let declaration = definition
                .params
                .iter()
                .map(|p| format!("{} {}", p.ty.glsl_type(), p.name))
                .collect::<Vec<_>>()
                .join(", ");
            let mut call_args = Vec::new();
            for param in &definition.params {
                call_args.push(match param.ty {
                    ParamType::Ray => "ray".to_string(),
                    ParamType::Shape => param.name.clone(),
                    ty => param_value_glsl(ty, &scope[&param.name], definition_namespace)
                        .with_context(|| format!("invalid value for parameter `{}`", param.name))?,
                });
            }
            let function = format!("float {helper}({declaration}) {{\n{code}\n}}");
            Ok(Value::Shape(Shape::combine(
                "modified",
                &shapes,
                vec![(helper.clone(), function)],
                |e| format!("{}return {helper}({});", locals(e), call_args.join(", ")),
            )
            .with_simple(definition.simple)))
        }
    }
}

/// `.material(path)`: gives the material to a shape (making an object) or to a light. The material is shared and
/// remembers its name in the language. A light needs a constant emission, and an object that already has a material is an error.
fn apply_material(receiver: Value, args: &[Arg], namespace: &Namespace) -> Result<Value> {
    let [
        Arg {
            name: None,
            value: Expr::Path(path),
        },
    ] = args
    else {
        bail!("`.material(...)` takes the path of one material, like `.material(mat::Gold)`");
    };
    let material: Rc<ArbitraryMaterial> = namespace.resolve::<Rc<ArbitraryMaterial>>(path)?.clone();
    let material: Rc<dyn Material> = material;
    match receiver {
        Value::Shape(shape) => Ok(Value::Objects(vec![SceneItem::Object(
            ArbitraryObject::from_shape(shape, material).with_material_name(path.join("::")),
        )])),
        Value::Light(light) => {
            if !matches!(material.get_emission(), Evaluable::Literal(_)) {
                bail!("the emission of the material of a light has to be a constant");
            }
            Ok(Value::Objects(vec![SceneItem::Light(
                light.with_material(material, path.join("::")),
            )]))
        }
        Value::Objects(_) => bail!("this already has a material"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::resolve::import_file;
    use std::path::Path;

    fn namespace(src: &str) -> Namespace {
        crate::language::resolve::process_file(
            crate::language::parser::parse(src).unwrap(),
            Path::new("."),
        )
        .unwrap()
    }

    #[test]
    fn builds_the_example_scene() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/cube_and_sphere.mc");
        let scene = import_file(Path::new(path))
            .unwrap()
            .scene("World")
            .unwrap();
        let objects = scene.all_object();
        assert_eq!(objects.len(), 9);
        let code = objects[0].get_sdf_function();
        // the translation by (1, -0.5, 0), applied on the ray before the shape is evaluated
        assert!(code.contains("ray = (ray - vec3(1.0, -0.5, 0.0));"), "{code}");
        let helpers: String = objects[0]
            .get_helper_functions()
            .into_iter()
            .map(|h| h.1)
            .collect();
        assert!(helpers.contains("float sdf_modified_"), "{helpers}");
        // the diameter (1) became a radius (1 / 2), computed here
        assert!(helpers.contains("- 0.5)"), "{helpers}");
        // the Sphere of the stdlib is a float that depends on the ray
        assert!(helpers.contains("float sdf_value_"), "{helpers}");
        // Box is a regular shape now, `q` was inlined
        assert!(helpers.contains("min(max("), "{helpers}");
    }

    #[test]
    fn example_scene_gives_a_shader_with_named_materials() {
        use crate::fragment_shader_builder::{FragmentBuilder, TestFragmentBuilder};
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/cube_and_sphere.mc");
        let scene = import_file(Path::new(path))
            .unwrap()
            .scene("World")
            .unwrap();
        let materials = scene.material_list();
        assert_eq!(materials.size(), 9);
        for (name, shader) in TestFragmentBuilder::new(materials, scene).export_all() {
            assert!(shader.contains("float sdf_"), "{name}");
            assert!(shader.contains("float sdf_value_"), "{name}");
        }
    }

    #[test]
    fn undefined_names_are_errors() {
        let ns = namespace("scene A { output: Sphere(radius: nope).material(M) }");
        let err = format!("{:#}", ns.scene("A").unwrap_err());
        assert!(err.contains("Unknown variable `nope`"), "{err}");
    }

    #[test]
    fn shapes_without_material_and_unknown_things_are_errors() {
        let ns = namespace("scene A { output: Sphere() }");
        let err = format!("{:#}", ns.scene("A").unwrap_err());
        assert!(err.contains("without a material"), "{err}");

        let ns = namespace("scene A { output: Nope().material(M) }");
        assert!(ns.scene("A").is_err());
    }

    #[test]
    fn shapes_defined_in_the_language_use_the_ray() {
        let ns = namespace(
            "material M { metallic: 1.0 }
             transformer shift(ray p, float x) { output: p + (x, 0, 0) }
             shape Moved(ray p) { output: Sphere(position: p * 2).shift(1) }
             scene A { output: union(Moved(), Box()).material(M) }",
        );
        let scene = ns.scene("A").unwrap();
        let objects = scene.all_object();
        let helpers: String = objects[0]
            .get_helper_functions()
            .into_iter()
            .map(|h| h.1)
            .collect();
        assert!(helpers.contains("float sdf_value_"), "{helpers}");
        assert!(helpers.contains("ray = (ray + vec3(1.0, 0.0, 0.0))"), "{helpers}");
        // the ray given to the sphere is the ray of the shape
        assert!(helpers.contains("(ray * 2.0)"), "{helpers}");
    }

    #[test]
    fn floats_depending_on_the_ray_are_shapes() {
        let ns = namespace(
            "material M { metallic: 1.0 }
             function double(float x) float { output: x * 2 }
             shape Ball() { output: length(ray) - 1 }
             scene A { output: union(Ball(), double(length(ray))).material(M) }",
        );
        let scene = ns.scene("A").unwrap();
        let objects = scene.all_object();
        let helpers: String = objects[0]
            .get_helper_functions()
            .into_iter()
            .map(|h| h.1)
            .collect();
        assert!(helpers.contains("return (length(ray) - 1.0);"), "{helpers}");
        assert!(helpers.contains("return (length(ray) * 2.0);"), "{helpers}");
    }

    #[test]
    fn floats_not_depending_on_the_ray_are_errors() {
        let ns = namespace("scene A { output: 1 + 2 }");
        assert!(ns.scene("A").is_err());
    }

    #[test]
    fn lights_follow_the_standard_transformers() {
        let ns = namespace(
            "material Lamp { emission: (1, 1, 1) }
             scene A {
                 output: PointLight((1, 0, 0)).translate((0, 2, 0)).material(Lamp)
                 output: SphereLight(radius: 0.5).scale(2).translate((0, 0, 1)).material(Lamp)
                 output: Sphere().material(Lamp)
             }",
        );
        let scene = ns.scene("A").unwrap();
        assert_eq!(scene.lights().len(), 2);
        assert_eq!(scene.lights()[0].placed(), ([1.0, 2.0, 0.0], 0.0));
        assert_eq!(scene.lights()[1].placed(), ([0.0, 0.0, 1.0], 1.0));
        let definition = scene.lights_definition();
        assert!(definition.contains("#define NUM_LIGHTS 2"), "{definition}");
        assert!(definition.contains("vec3(1.0,2.0,0.0)"), "{definition}");
    }

    #[test]
    fn lights_need_a_material_and_constants() {
        let ns = namespace("scene A { output: PointLight() }");
        let err = format!("{:#}", ns.scene("A").unwrap_err());
        assert!(err.contains("without a material"), "{err}");
        let ns = namespace("scene A { output: PointLight((ray, 0, 0)).material(M) }");
        assert!(ns.scene("A").is_err());
    }

    #[test]
    fn transformers_can_take_shapes() {
        let ns = namespace(
            "material M { metallic: 1.0 }
             transformer intersect(shape a, shape b) { output: max(a, b) }
             transformer carve(ray p, shape a, shape b, float k = 1) { output: max(a, (0 - b) * k) }
             transformer glsl_min(shape a, shape b) glsl { return min(a, b); }
             scene A {
                 output: Box().intersect(Sphere()).material(M)
                 output: Box().carve(Sphere().translate((1, 0, 0)), 2).material(M)
                 output: Box().glsl_min(Sphere()).material(M)
             }",
        );
        let scene = ns.scene("A").unwrap();
        let objects = scene.all_object();
        let helpers = |i: usize| -> String {
            objects[i]
                .get_helper_functions()
                .into_iter()
                .map(|h| h.1)
                .collect()
        };
        let first = helpers(0);
        assert!(first.contains("float a = sdf_"), "{first}");
        assert!(first.contains("float b = sdf_"), "{first}");
        assert!(first.contains("return max(a, b);"), "{first}");
        let second = helpers(1);
        assert!(
            second.contains("return max(a, ((0.0 - b) * 2.0));"),
            "{second}"
        );
        assert!(second.contains("ray = (ray - vec3(1"), "{second}");
        let third = helpers(2);
        assert!(third.contains("return glsl_glsl_min_"), "{third}");
    }

    #[test]
    fn stdlib_rotate_is_written_in_the_language() {
        let ns = namespace(
            "material M {} scene A { output: Box().rotate((0.1, 0.2, 0.3)).material(M) }",
        );
        let scene = ns.scene("A").unwrap();
        let code: String = scene.all_object()[0]
            .get_helper_functions()
            .into_iter()
            .map(|h| h.1)
            .collect();
        println!("{} chars\n{code}", code.len());
        assert!(code.contains("-0.29552022 * ray.y"), "{code}");
    }

    #[test]
    fn stdlib_intersect_and_subtract() {
        let ns = namespace(
            "material M { metallic: 1.0 }
             scene A { output: Box().subtract(Sphere()).intersect(Box()).material(M) }",
        );
        let scene = ns.scene("A").unwrap();
        let helpers: String = scene.all_object()[0]
            .get_helper_functions()
            .into_iter()
            .map(|h| h.1)
            .collect();
        assert!(
            helpers.contains("return max(a, (0.0 - cutter));"),
            "{helpers}"
        );
        assert!(helpers.contains("return max(a, b);"), "{helpers}");
    }

    #[test]
    fn shape_modifier_errors() {
        for src in [
            "scene A { output: Box().intersect().material(M) }",
            "scene A { output: Box().intersect(1 + 2).material(M) }",
            "scene A { output: Box().material(M).intersect(Sphere()) }",
            "scene A { output: PointLight().intersect(Sphere()).material(M) }",
        ] {
            let ns = namespace(&format!(
                "transformer intersect(shape a, shape b) {{ output: max(a, b) }} {src}"
            ));
            assert!(ns.scene("A").is_err(), "{src}");
        }
        let file = crate::language::parser::parse("shape S(shape a) { output: a }").unwrap();
        let crate::language::parser::Item::Def(def) = file.items.into_iter().next().unwrap() else {
            panic!()
        };
        assert!(Definition::from_parsed(def).is_err());
    }

    #[test]
    fn recursion_is_limited() {
        let ns = namespace("shape S() { output: S() } scene A { output: S().material(M) }");
        let err = format!("{:#}", ns.scene("A").unwrap_err());
        assert!(err.contains("Recursion limit"), "{err}");
    }

    /// The text of the glsl function that gives the normal of the only object of a scene
    fn normal_code(shape_source: &str) -> String {
        let ns = namespace(&format!(
            "material M {{}} scene A {{ output: {shape_source}.material(M) }}"
        ));
        let scene = ns.scene("A").unwrap();
        scene.all_object()[0].get_normal_function()
    }

    #[test]
    fn normals_of_shapes_made_of_expressions_are_exact() {
        // a shape, a transformer that has a derivative, and a combination of shapes
        for source in [
            "Sphere()",
            "Box().translate((1, 2, 3))",
            "Box().rotate((0.1, 0.2, 0.3)).scale(2)",
            "Sphere().subtract(Sphere().translate((1, 0, 0)))",
            "union(Box(), Sphere().translate((1, 0, 0)))",
            "Box().union_smooth(Sphere(), 0.3).rotate((0, 1, 0))",
        ] {
            let code = normal_code(source);
            assert!(code.contains("grad_"), "{source}: {code}");
            // the estimation is only there for the points where the gradient is 0 (inside of a shape)
            assert!(
                code.contains("? g / l : ") && code.contains("_estimated(start)"),
                "{source}: {code}"
            );
        }
    }

    #[test]
    fn rotation_is_applied_in_the_order_of_the_transformations() {
        // transformations of an object, which are added after the material
        let ns = namespace(
            "material M {}
             scene A { output: Box().material(M).translate((1, 0, 0)).rotate((0, 1, 0)) }",
        );
        let scene = ns.scene("A").unwrap();
        let code = scene.all_object()[0].get_normal_function();
        // the rotation was added last, so it is the first one applied to the ray
        let rotate = code.find("jacobian_rotate").unwrap();
        let translate = code.find("jacobian_translate").unwrap();
        assert!(rotate < translate, "{code}");
    }

    #[test]
    fn normals_of_glsl_shapes_are_estimated() {
        let ns = namespace(
            "material M {}
             shape G(ray p) glsl { return length(p) - 1.0; }
             scene A { output: union(G(), Box()).material(M) }",
        );
        let scene = ns.scene("A").unwrap();
        let code = scene.all_object()[0].get_normal_function();
        assert!(code.contains("NORMAL_CALCULATION_VECTOR"), "{code}");
    }

    #[test]
    fn simple_shapes_skip_the_bounding_box_and_have_estimated_normals() {
        use crate::precompute::bounds::Aabb;
        let ns = namespace(
            "material M {}
             shape G(ray p) glsl { return length(p) - 1.0 + 0.0 * sin(p.x); }
             shape S(ray p) simple { return length(p) - 1.0 + 0.0 * sin(p.x); }
             transformer T(ray p) simple { p * 1.0 }
             scene A {
                 output: G().material(M)
                 output: S().material(M)
                 output: union(Sphere(), S().translate((1, 0, 0))).material(M)
                 output: Sphere().T().material(M)
             }",
        );
        let mut scene = ns.scene("A").unwrap();
        let simple: Vec<bool> = scene.all_object().iter().map(|o| o.is_simple()).collect();
        // the shape, a combination with it, and a shape with a simple transformer
        assert_eq!(simple, [false, true, true, true]);
        let aabb = Aabb {
            min: [-1.0; 3],
            max: [1.0; 3],
        };
        scene.set_object_bounds(vec![Some(aabb); 4]);
        let functions = scene.bounded_functions();
        assert_eq!(functions.matches("float bounded_").count(), 1, "{functions}");
        assert!(scene.all_object()[1].get_normal_function().contains("NORMAL_CALCULATION_VECTOR"));
    }

    #[test]
    fn the_estimation_is_used_when_the_gradient_is_more_expensive() {
        // the gradient of every part is computed, which costs more than computing the distance 4 times
        let code =
            normal_code("Box().union_smooth(Sphere(), 0.3).subtract(Cylinder()).intersect(Box())");
        assert!(code.contains("NORMAL_CALCULATION_VECTOR"), "{code}");
        assert!(!code.contains("grad_"), "{code}");
        // while a simple shape keeps the exact one
        assert!(normal_code("Sphere()").contains("grad_"));
    }
}
