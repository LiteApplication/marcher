use crate::fragment_shader_builder::materials::Material;
use crate::precompute::cost;
use std::fmt::Debug;
use std::{rc::Rc, sync::Mutex};

static _FUNCTION_NAME_ID: Mutex<u32> = Mutex::new(0);
/// Generate a new globally unique id (for each run)
pub(crate) fn get_new_id() -> u32 {
    let mut function_id = _FUNCTION_NAME_ID
        .lock()
        .expect("function name id is poisoned");
    *function_id += 1;
    *function_id
}

/// Where the surface of a shape can be, used to skip the shapes that are far from the ray.
/// A bound that is not known is always safe: the shape is just never skipped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bound {
    Unbounded,
    /// The surface is inside this sphere
    Sphere {
        center: [f32; 3],
        radius: f32,
    },
    /// An infinite plane facing up, it is not skipped but it doesn't count as a scene object
    /// that can throw a shadow on the others
    Floor,
}

impl Bound {
    /// Where the bound ends up after a transformation, `None` is a transformation that is not known
    pub fn moved(self, placement: Option<Placement>) -> Self {
        match (self, placement) {
            (Self::Sphere { center, radius }, Some(p)) if !matches!(p, Placement::Shear { .. }) => {
                let (center, radius) = p.apply(center, radius);
                Self::Sphere { center, radius }
            }
            (Self::Floor, Some(Placement::Translate(_))) => Self::Floor,
            _ => Self::Unbounded,
        }
    }

    /// The smallest sphere (or close to it) that contains both, an unbounded one if one is not a sphere
    pub fn merge(self, other: Self) -> Self {
        let (
            Self::Sphere {
                center: a,
                radius: ra,
            },
            Self::Sphere {
                center: b,
                radius: rb,
            },
        ) = (self, other)
        else {
            return Self::Unbounded;
        };
        let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if distance + rb <= ra {
            return self;
        }
        if distance + ra <= rb {
            return other;
        }
        let radius = (distance + ra + rb) / 2.0;
        // the center is on the line between the two, at `radius - ra` from the first
        let t = (radius - ra) / distance;
        Self::Sphere {
            center: [
                a[0] + delta[0] * t,
                a[1] + delta[1] * t,
                a[2] + delta[2] * t,
            ],
            radius,
        }
    }

    /// The same bound with a bigger radius
    pub fn grown(self, amount: f32) -> Self {
        match self {
            Self::Sphere { center, radius } => Self::Sphere {
                center,
                radius: radius + amount,
            },
            other => other,
        }
    }

    /// Of two bounds that both contain what they are applied to, the one to keep when an
    /// intersection is made: the smallest sphere
    pub fn tightest(self, other: Self) -> Self {
        match (self, other) {
            (Self::Sphere { radius: a, .. }, Self::Sphere { radius: b, .. }) => {
                if a <= b {
                    self
                } else {
                    other
                }
            }
            (Self::Sphere { .. }, _) => self,
            (_, Self::Sphere { .. }) => other,
            _ => Self::Unbounded,
        }
    }
}

/// The glsl function `vec3 name(vec3 ray)` that estimates the normal of the SDF `sdf`
/// (`float sdf(vec3 ray)`) with finite differences.
pub fn finite_difference_normal(name: &str, sdf: &str) -> String {
    // Tetrahedron technique: 4 evaluations instead of 6
    format!(
        "vec3 {name}(vec3 ray) {{
    return normalize(vec3(1.0, -1.0, -1.0) * {sdf}(ray + vec3(1.0, -1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, -1.0, 1.0) * {sdf}(ray + vec3(-1.0, -1.0, 1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(-1.0, 1.0, -1.0) * {sdf}(ray + vec3(-1.0, 1.0, -1.0) * NORMAL_CALCULATION_VECTOR.x)
        + vec3(1.0) * {sdf}(ray + vec3(1.0) * NORMAL_CALCULATION_VECTOR.x));
}}"
    )
}

/// This is implemented by objects we want represented inside the signed distance field
pub trait SceneObject: Debug {
    /// Where the surface is, if known, see [`Bound`]
    fn get_bound(&self) -> Bound {
        Bound::Unbounded
    }
    /// Objects that come from the same `object` of the language share a group,
    /// the scene skips a whole group when it is far from the ray
    fn get_group(&self) -> Option<u32> {
        None
    }
    /// Should return the formula for the SDF at a point called "ray".
    /// I recommend putting the formula in parenthesis to avoid problems with the operation order when combining shapes.
    /// You should always define either [get_sdf] or [get_sdf_function], or the shader will not compile due to recursive function use
    fn get_sdf(&self) -> String {
        format!("{}(ray)", self.get_function_name())
    }
    /// The material of the surface, which gives its color, reflections and refraction.
    fn get_material(&self) -> &Rc<dyn Material>;
    /// How the material is called in the language, with its namespace (`mat::Gold`)
    fn get_material_name(&self) -> Option<String> {
        None
    }
    /// The glsl expression of the normal (a unit vector) of the surface at `ray`: a call to the
    /// function defined by [`get_normal_function`](Self::get_normal_function).
    fn get_normal(&self) -> String {
        format!("{}(ray)", self.get_normal_function_name())
    }

    /// Name of the glsl function `vec3 name(vec3 ray)` that gives the normal of this object.
    fn get_normal_function_name(&self) -> String {
        format!("normal_{}", self.get_function_name())
    }

    /// Defines [`get_normal_function_name`](Self::get_normal_function_name). By default the normal is
    /// estimated from the SDF with finite differences, an object that knows its gradient should
    /// override this (it is cheaper and exact).
    fn get_normal_function(&self) -> String {
        finite_difference_normal(&self.get_normal_function_name(), &self.get_function_name())
    }

    /// If the SDF function is too complicated to fit into one line, you can define this
    /// in your object and call that function in [get_sdf]
    fn get_sdf_function(&self) -> String {
        format!(
            "float {}(vec3 ray) {{
    return {};
}}
        ",
            self.get_function_name(),
            self.get_sdf()
        )
    }
    /// How expensive the SDF is, in the units of [`cost`], if it is known
    fn get_cost(&self) -> Option<f32> {
        None
    }
    /// Written with the `simple` keyword: the scene doesn't test its bounding box, and its normal is
    /// always estimated from the distance.
    fn is_simple(&self) -> bool {
        false
    }
    /// Name of the glsl function that computes the SDF of this object, it has to be unique in the shader
    /// (see [`get_new_id`]).
    fn get_function_name(&self) -> String;

    /// Functions (name, code) that [get_sdf_function] relies on. A function with the same name
    /// is only defined once in the shader, even if several objects ask for it.
    fn get_helper_functions(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Spherical objects return their (center, radius). If their material is emissive,
    /// the shaders that support it treat them as a light.
    fn get_sphere(&self) -> Option<([f32; 3], f32)> {
        None
    }
}

/// A change made to the ray before an object computes its distance, which moves or deforms the object.
/// The expression is written in glsl, and uses `ray` for the ray as it was before the transformation.
#[derive(Debug, Clone)]
pub struct RayTransformation {
    expression: String,
    /// (name, code) of the functions that the expression calls
    functions: Vec<(String, String)>,
    /// Name of the glsl function `mat3 name(vec3 ray)` whose columns are the gradients of the
    /// components of the expression, known when the expression could be differentiated, and its cost.
    /// It is what lets the normal of an object be computed exactly, see [`Shape::gradient`].
    jacobian: Option<(String, f32)>,
    /// How expensive the expression is, see [`cost`](crate::precompute::cost). Unknown for glsl.
    cost: Option<f32>,
    /// How the transformation moves a point, known for some standard transformers only
    placement: Option<Placement>,
    /// The name of the transformer, for the messages
    name: String,
    /// Written with `simple`, see [`Shape::is_simple`]
    simple: bool,
}

/// What a transformation does to a point (and to a size), inverted from the change it makes to the
/// ray. Lights use it to find where they end up, see [`Light`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    Translate([f32; 3]),
    /// Uniform scale
    Scale(f32),
    /// Euler angles in radians, around x then y then z
    Rotate([f32; 3]),
    /// `x` is how much of y and z is added to x, and so on
    Shear {
        x: [f32; 2],
        y: [f32; 2],
        z: [f32; 2],
    },
}

impl Placement {
    /// The new (position, radius) of something that is at `position` and has this `radius`
    pub fn apply(&self, position: [f32; 3], radius: f32) -> ([f32; 3], f32) {
        let [x, y, z] = position;
        match *self {
            Self::Translate([a, b, c]) => ([x + a, y + b, z + c], radius),
            Self::Scale(f) => ([x * f, y * f, z * f], radius * f.abs()),
            Self::Rotate([ax, ay, az]) => {
                let (s, c) = ax.sin_cos();
                let (y, z) = (c * y - s * z, s * y + c * z);
                let (s, c) = ay.sin_cos();
                let (x, z) = (c * x + s * z, -s * x + c * z);
                let (s, c) = az.sin_cos();
                let (x, y) = (c * x - s * y, s * x + c * y);
                ([x, y, z], radius)
            }
            Self::Shear {
                x: sx,
                y: sy,
                z: sz,
            } => (
                [
                    x + sx[0] * y + sx[1] * z,
                    sy[0] * x + y + sy[1] * z,
                    sz[0] * x + sz[1] * y + z,
                ],
                radius,
            ),
        }
    }
}

impl RayTransformation {
    /// A transformation that calls no other function and has no known [`Placement`].
    pub fn new(expression: String) -> Self {
        Self::with_functions(expression, Vec::new())
    }

    /// Same as [`new`](Self::new), for an expression that calls the glsl `functions` (name, code).
    pub fn with_functions(expression: String, functions: Vec<(String, String)>) -> Self {
        Self {
            expression,
            functions,
            jacobian: None,
            cost: None,
            placement: None,
            name: String::new(),
            simple: false,
        }
    }

    /// Gives the glsl function `mat3 name(vec3 ray)` (its `code`) whose columns are the gradients of the
    /// x, y and z of the expression with respect to `ray`.
    /// `cost` is how expensive that function is.
    pub fn with_jacobian(mut self, name: String, code: String, cost: f32) -> Self {
        self.functions.push((name.clone(), code));
        self.jacobian = Some((name, cost));
        self
    }

    /// Sets how expensive the expression is, see [`cost`](crate::precompute::cost).
    pub fn with_cost(mut self, cost: f32) -> Self {
        self.cost = Some(cost);
        self
    }

    /// Marks the transformation as written with `simple`, see [`Shape::is_simple`].
    pub fn with_simple(mut self, simple: bool) -> Self {
        self.simple = simple;
        self
    }

    /// Sets the `name` of the transformer (used in warnings) and, when it is known, its [`Placement`],
    /// which is what lets a [`Light`] follow the transformation.
    pub fn with_placement(mut self, name: &str, placement: Option<Placement>) -> Self {
        self.name = name.to_string();
        self.placement = placement;
        self
    }

    /// The glsl functions (name, code) that the expression calls, to be defined in the shader.
    pub fn functions(&self) -> &[(String, String)] {
        &self.functions
    }

    /// The glsl expression of the transformation, only needed by the tests.
    #[cfg(test)]
    pub fn expression(&self) -> &str {
        &self.expression
    }
}

/// A signed distance function that has no material yet. It is made of glsl functions,
/// the last one (`entry`) being the one to call: `float entry(vec3 ray)`.
#[derive(Debug, Clone)]
pub struct Shape {
    /// (name, code), in the order they have to be defined in
    functions: Vec<(String, String)>,
    entry: String,
    bound: Bound,
    /// Name of the function `vec3 name(vec3 ray)` (one of `functions`) that gives the gradient of the
    /// entry, which is the direction of the normal, and how expensive it is. Known when the shape was
    /// built from expressions.
    gradient: Option<(String, f32)>,
    /// How expensive the entry is, see [`cost`](crate::precompute::cost). Known when the shape was
    /// built from expressions, always when it has a gradient.
    cost: Option<f32>,
    /// Written with the `simple` keyword: cheap to compute, so the objects made with it skip the bounding
    /// box test (see [`SceneObject::is_simple`]) and always have their normal estimated from the distance.
    /// A shape made of other shapes is simple when one of them is.
    simple: bool,
}

/// Adds to `into` the functions of `from` whose name is not already in it, keeping their order.
/// Two functions with the same name are assumed to have the same code, so the first one wins.
fn merge_functions(into: &mut Vec<(String, String)>, from: &[(String, String)]) {
    for function in from {
        if !into.iter().any(|(name, _)| *name == function.0) {
            into.push(function.clone());
        }
    }
}

impl Shape {
    /// Defines a new shape with the `body` of its function (statements, ending with a return).
    /// `functions` are the functions that this body needs.
    pub fn from_function(prefix: &str, functions: Vec<(String, String)>, body: &str) -> Self {
        let name = format!("sdf_{prefix}_{}", get_new_id());
        let code = format!("float {name}(vec3 ray) {{\n    {body}\n}}");
        let mut functions = functions;
        functions.push((name.clone(), code));
        Self {
            functions,
            entry: name,
            bound: Bound::Unbounded,
            gradient: None,
            cost: None,
            simple: false,
        }
    }

    /// Marks the shape as simple (it can't be undone), see [`is_simple`](Self::is_simple).
    pub fn with_simple(mut self, simple: bool) -> Self {
        self.simple |= simple;
        self
    }

    /// Whether the shape was written with the `simple` keyword, or is made of a shape that was.
    pub fn is_simple(&self) -> bool {
        self.simple
    }

    /// Sets how expensive the entry is, see [`cost`](crate::precompute::cost).
    pub fn with_cost(mut self, cost: Option<f32>) -> Self {
        self.cost = cost;
        self
    }

    /// How expensive the entry is, if it is known.
    pub fn cost(&self) -> Option<f32> {
        self.cost
    }

    /// Gives the shape its gradient: `body` (statements ending with a return, using `ray`) is the body of
    /// a function that returns the gradient of the entry. It can call the functions of the shape.
    /// `cost` is how expensive that function is.
    pub fn with_gradient(mut self, prefix: &str, body: &str, cost: f32) -> Self {
        let name = format!("grad_{prefix}_{}", get_new_id());
        let code = format!("vec3 {name}(vec3 ray) {{\n    {body}\n}}");
        self.functions.push((name.clone(), code));
        self.gradient = Some((name, cost));
        self
    }

    /// The name of the glsl function `float entry(vec3 ray)` that gives the distance to the shape.
    pub fn entry(&self) -> &str {
        &self.entry
    }

    /// The name of the glsl function that gives the gradient of the shape, if it is known.
    pub fn gradient(&self) -> Option<&str> {
        self.gradient.as_ref().map(|(name, _)| name.as_str())
    }

    /// How expensive the function of [`gradient`](Self::gradient) is.
    pub fn gradient_cost(&self) -> Option<f32> {
        self.gradient.as_ref().map(|(_, cost)| *cost)
    }

    /// Sets the [`Bound`] of the shape, which is [`Bound::Unbounded`] until then.
    pub fn with_bound(mut self, bound: Bound) -> Self {
        self.bound = bound;
        self
    }

    /// The [`Bound`] of the shape.
    pub fn bound(&self) -> Bound {
        self.bound
    }

    /// Makes a shape out of several others. `body` receives the names of their functions
    /// (the same order as `shapes`) and returns the body of the new function.
    pub fn combine(
        prefix: &str,
        shapes: &[Shape],
        extra_functions: Vec<(String, String)>,
        body: impl FnOnce(&[&str]) -> String,
    ) -> Self {
        let mut functions = extra_functions;
        for shape in shapes {
            merge_functions(&mut functions, &shape.functions);
        }
        let entries: Vec<&str> = shapes.iter().map(|s| s.entry.as_str()).collect();
        Self::from_function(prefix, functions, &body(&entries))
            .with_simple(shapes.iter().any(Shape::is_simple))
    }

    /// The same shape, with its ray changed before computing the distance
    pub fn transformed(&self, transformation: &RayTransformation) -> Self {
        let mut functions = self.functions.clone();
        merge_functions(&mut functions, transformation.functions());
        let cost = self.cost.zip(transformation.cost).map(|(a, b)| a + b);
        let shape = Self::from_function(
            "transformed",
            functions,
            &format!(
                "ray = {};\n    return {}(ray);",
                transformation.expression, self.entry
            ),
        )
        .with_cost(cost)
        .with_simple(self.simple || transformation.simple);
        // chain rule: the gradient of f(T(ray)) is J * gradient(f)(T(ray)), J having the gradients of T as columns
        match (&self.gradient, &transformation.jacobian, transformation.cost) {
            (Some((gradient, gradient_cost)), Some((jacobian, jacobian_cost)), Some(applied)) => {
                shape.with_gradient(
                    "transformed",
                    &format!(
                        "mat3 jacobian = {jacobian}(ray);\n    ray = {};\n    return jacobian * {gradient}(ray);",
                        transformation.expression
                    ),
                    gradient_cost + jacobian_cost + applied + cost::MAT3_TIMES_VEC3,
                )
            }
            _ => shape,
        }
        .with_bound(self.bound.moved(transformation.placement))
    }
}

/// A light that has no material yet, or a light with the material that gives it its color
#[derive(Debug, Clone)]
pub struct Light {
    /// Where the light is before it is transformed
    position: [f32; 3],
    /// 0 for a point light
    radius: f32,
    transformations: Vec<RayTransformation>,
    material: Option<Rc<dyn Material>>,
    material_name: Option<String>,
}

impl Light {
    /// A light that is a single point, which is a sphere light with a radius of 0.
    pub fn point(position: [f32; 3]) -> Self {
        Self::sphere(position, 0.0)
    }

    /// A spherical light, with no transformation and no material yet.
    pub fn sphere(center: [f32; 3], radius: f32) -> Self {
        Self {
            position: center,
            radius,
            transformations: Vec::new(),
            material: None,
            material_name: None,
        }
    }

    /// Transformations that are not known by [`Placement`] cannot move a light, they are ignored.
    pub fn add_ray_transformation(&mut self, transformation: RayTransformation) {
        if transformation.placement.is_none() && cfg!(debug_assertions) {
            eprintln!(
                "warning: the transformer `{}` is not supported by lights yet, it is ignored",
                transformation.name
            );
        }
        self.transformations.push(transformation);
    }

    /// Gives the light the `material` that decides its color, and the `name` it has in the language.
    pub fn with_material(mut self, material: Rc<dyn Material>, name: String) -> Self {
        self.material = Some(material);
        self.material_name = Some(name);
        self
    }

    /// The material of the light, `None` until [`with_material`](Self::with_material) is called.
    pub fn get_material(&self) -> Option<&Rc<dyn Material>> {
        self.material.as_ref()
    }

    /// The (position, radius) once the transformations are applied. The ray of an object goes
    /// through the last transformation first, so the light goes through the first one first.
    pub fn placed(&self) -> ([f32; 3], f32) {
        self.transformations
            .iter()
            .filter_map(|t| t.placement)
            .fold(
                (self.position, self.radius),
                |(position, radius), placement| placement.apply(position, radius),
            )
    }
}

/// What an `object` can give to a scene
#[derive(Debug, Clone)]
pub enum SceneItem {
    Object(ArbitraryObject),
    Light(Light),
}

impl SceneItem {
    /// Puts an object in `group`. A light is never skipped by distance, so it has no group and this does nothing.
    pub fn set_group(&mut self, group: u32) {
        if let Self::Object(object) = self {
            object.set_group(group);
        }
    }

    /// Forwards the transformation to the object or to the light, whichever this item is.
    pub fn add_ray_transformation(&mut self, transformation: RayTransformation) {
        match self {
            Self::Object(object) => object.add_ray_transformation(transformation),
            Self::Light(light) => light.add_ray_transformation(transformation),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArbitraryObject {
    raw_function_body: String,
    helper_functions: Vec<(String, String)>,
    material: Rc<dyn Material>,
    material_name: Option<String>,
    /// In the order they were added
    ray_transformations: Vec<RayTransformation>,
    id: u32,
    bound: Bound,
    group: Option<u32>,
    /// The gradient of the shape (see [`Shape::gradient`]) and its cost, before the transformations of the object
    gradient: Option<(String, f32)>,
    /// How expensive the SDF is, with the transformations, if it is known
    sdf_cost: Option<f32>,
    /// See [`Shape::is_simple`]
    simple: bool,
}

impl ArbitraryObject {
    /// An object whose SDF is `raw_function_body` (statements ending with a return, using `ray`).
    /// It takes a new id, so its function name is unique, and starts unbounded and without a group.
    pub fn new(raw_function_body: String, material: Rc<dyn Material>) -> Self {
        Self {
            raw_function_body,
            helper_functions: Vec::new(),
            material,
            material_name: None,
            ray_transformations: Vec::new(),
            id: get_new_id(),
            bound: Bound::Unbounded,
            group: None,
            gradient: None,
            sdf_cost: None,
            simple: false,
        }
    }

    /// Gives a [`Shape`] its material: the body calls the entry of the shape, and the functions
    /// and the bound of the shape are taken over by the object.
    pub fn from_shape(shape: Shape, material: Rc<dyn Material>) -> Self {
        let mut object = Self::new(format!("return {}(ray);", shape.entry), material);
        object.helper_functions = shape.functions;
        object.bound = shape.bound;
        object.gradient = shape.gradient;
        object.sdf_cost = shape.cost;
        object.simple = shape.simple;
        object
    }

    /// Puts the object in `group`, see [`SceneObject::get_group`].
    pub fn set_group(&mut self, group: u32) {
        self.group = Some(group);
    }

    /// Transforms the object: `object.translate(a).rotate(b)` is a translated object that is then rotated,
    /// so the ray goes through the last transformation added first.
    pub fn add_ray_transformation(&mut self, transformation: RayTransformation) {
        merge_functions(&mut self.helper_functions, transformation.functions());
        self.bound = self.bound.moved(transformation.placement);
        self.simple |= transformation.simple;
        self.sdf_cost = self.sdf_cost.zip(transformation.cost).map(|(a, b)| a + b);
        self.ray_transformations.push(transformation);
    }

    /// Sets the name that the material has in the language, see [`SceneObject::get_material_name`].
    pub fn with_material_name(mut self, name: String) -> Self {
        self.material_name = Some(name);
        self
    }

    /// Builder version of [`add_ray_transformation`](Self::add_ray_transformation), only needed by the tests.
    #[cfg(test)]
    pub fn with_ray_transformation(mut self, transformation: RayTransformation) -> Self {
        self.add_ray_transformation(transformation);
        self
    }
}

impl SceneObject for ArbitraryObject {
    /// The material given when the object was built.
    fn get_material(&self) -> &Rc<dyn Material> {
        &self.material
    }

    /// `sdf_{id}`, unique because the id comes from [`get_new_id`].
    fn get_function_name(&self) -> String {
        format!("sdf_{}", self.id)
    }

    /// The bound of the shape, moved by each transformation added since.
    fn get_bound(&self) -> Bound {
        self.bound
    }

    fn get_cost(&self) -> Option<f32> {
        self.sdf_cost
    }

    fn is_simple(&self) -> bool {
        self.simple
    }

    /// The group set with [`set_group`](ArbitraryObject::set_group), if any.
    fn get_group(&self) -> Option<u32> {
        self.group
    }

    /// The functions of the shape and of the transformations, without duplicates.
    fn get_helper_functions(&self) -> Vec<(String, String)> {
        self.helper_functions.clone()
    }

    /// The name of the material in the language, if it was set.
    fn get_material_name(&self) -> Option<String> {
        self.material_name.clone()
    }

    /// The exact normal when the gradient of the shape and the jacobian of every transformation are known,
    /// otherwise the estimation of the default implementation.
    fn get_normal_function(&self) -> String {
        let estimated = || {
            finite_difference_normal(&self.get_normal_function_name(), &self.get_function_name())
        };
        let jacobians: Option<Vec<&(String, f32)>> = self
            .ray_transformations
            .iter()
            .map(|t| t.jacobian.as_ref())
            .collect();
        let (Some((gradient, gradient_cost)), Some(jacobians), Some(sdf_cost), false) =
            (&self.gradient, jacobians, self.sdf_cost, self.simple)
        else {
            return estimated();
        };
        // The exact normal runs the gradient, and every transformation with its jacobian. Estimating it
        // runs the whole distance several times, it is better when the gradient is more complicated than that.
        let exact_cost = gradient_cost
            + self
                .ray_transformations
                .iter()
                .zip(&jacobians)
                .map(|(t, (_, jacobian_cost))| {
                    t.cost.unwrap_or(0.0) + jacobian_cost + cost::MAT3_TIMES_VEC3
                })
                .sum::<f32>();
        if !cost::exact_normal_is_cheaper(exact_cost, sdf_cost) {
            return estimated();
        }
        // Same order as the SDF: the last transformation added is applied first. J1 J2 ... Jn gradient(rayn)
        let steps: String = self
            .ray_transformations
            .iter()
            .zip(&jacobians)
            .rev()
            .map(|(t, (jacobian, _))| {
                format!(
                    "    jacobian = jacobian * {jacobian}(ray);\n    ray = {};\n",
                    t.expression
                )
            })
            .collect();
        // The gradient of some shapes is 0 inside of them (a box is the distance to its outside), so a point just
        // below the surface, where the rays that leave a transparent material end, falls back on the estimation
        let name = self.get_normal_function_name();
        let estimated_name = format!("{name}_estimated");
        format!(
            "{estimation}
vec3 {name}(vec3 ray) {{
    vec3 start = ray;
    mat3 jacobian = mat3(1.0);
{steps}    vec3 g = jacobian * {gradient}(ray);
    float l = length(g);
    return l > 1e-12 ? g / l : {estimated_name}(start);
}}",
            estimation = finite_difference_normal(&estimated_name, &self.get_function_name())
        )
    }

    /// Writes `float sdf_{id}(vec3 ray)`: first one `ray = <expression>;` per transformation, the last
    /// one added coming first (so the object is transformed in the order they were added), then the body.
    fn get_sdf_function(&self) -> String {
        let transformations: String = self
            .ray_transformations
            .iter()
            .rev()
            .map(|t| format!("    ray = {};\n", t.expression))
            .collect();
        format!(
            "float {function_name}(vec3 ray) {{
{transformations}    {body}
}}",
            function_name = self.get_function_name(),
            body = self.raw_function_body
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fragment_shader_builder::materials::ArbitraryMaterial;

    /// Checks `Light::placed` for each kind of `Placement`, and that they are applied in the order they were added.
    #[test]
    fn lights_are_placed_by_their_transformations_in_order() {
        let light = |t: Vec<Placement>| {
            let mut light = Light::sphere([1.0, 0.0, 0.0], 0.5);
            for p in t {
                light.add_ray_transformation(
                    RayTransformation::new("ray".into()).with_placement("t", Some(p)),
                );
            }
            light.placed()
        };
        assert_eq!(
            light(vec![Placement::Translate([0.0, 2.0, 0.0])]),
            ([1.0, 2.0, 0.0], 0.5)
        );
        let (position, radius) = light(vec![
            Placement::Scale(2.0),
            Placement::Translate([0.0, 1.0, 0.0]),
        ]);
        assert_eq!((position, radius), ([2.0, 1.0, 0.0], 1.0));
        let (position, _) = light(vec![Placement::Rotate([
            0.0,
            0.0,
            std::f32::consts::FRAC_PI_2,
        ])]);
        assert!(
            position[0].abs() < 1e-6 && (position[1] - 1.0).abs() < 1e-6,
            "{position:?}"
        );
        let (position, _) = light(vec![Placement::Shear {
            x: [0.0; 2],
            y: [3.0, 0.0],
            z: [0.0; 2],
        }]);
        assert_eq!(position, [1.0, 3.0, 0.0]);
    }

    /// Checks that the generated function changes the ray with the last transformation first, before the body.
    #[test]
    fn ray_transformations_apply_last_one_first() {
        let material = Rc::new(
            ArbitraryMaterial::from_parsed_material(vec![], |_| unreachable!(), |_| unreachable!())
                .unwrap(),
        );
        let object = ArbitraryObject::new("return length(ray) - 1.0;".into(), material)
            .with_ray_transformation(RayTransformation::new("(ray - vec3(1, 0, 0))".into()))
            .with_ray_transformation(RayTransformation::new("(ray * 2.0)".into()));
        let function = object.get_sdf_function();
        let first = function.find("ray * 2.0").unwrap();
        let second = function.find("ray - vec3(1, 0, 0)").unwrap();
        let body = function.find("return length").unwrap();
        assert!(first < second && second < body, "{function}");
        assert!(function.contains("(vec3 ray)"));
    }
}
