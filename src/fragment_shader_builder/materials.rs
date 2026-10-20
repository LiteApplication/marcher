use anyhow::Context;
use anyhow::Result;
use std::fmt::Debug;
use std::{collections::HashMap, rc::Rc};

use crate::language::{
    parser,
    values::{Evaluable, Vec3},
};

/// This trait represents some material that we will use inside the verted shader to
pub trait Material: Debug {
    /// Get the code to define the struct for this material
    fn get_struct(&self) -> String {
        let albedo = self.get_albedo().to_glsl();
        let metallic = self.get_metallic().to_glsl();
        let roughness = self.get_roughness().to_glsl();
        let ior = self.get_index_of_refraction().to_glsl();
        let emission = self.get_emission().to_glsl();
        let transmission = self.get_transmission().to_glsl();
        return format!(
            "Material({albedo}, {metallic}, {roughness}, {ior}, {emission}, {transmission})"
        );
    }

    /// Surface color (RGB)
    fn get_albedo(&self) -> Evaluable<Vec3>;
    /// How metallic it is (1 = metal, 0 = dielectric)
    fn get_metallic(&self) -> Evaluable<f32>;
    /// Microfacet roughness
    fn get_roughness(&self) -> Evaluable<f32>;
    /// How light bends going through the material
    fn get_index_of_refraction(&self) -> Evaluable<f32>;
    /// 0.0 is opaque, 1.0 is fully transparent (apart from the reflections)
    fn get_transmission(&self) -> Evaluable<f32>;
    /// Color of the light the surface emits itself
    fn get_emission(&self) -> Evaluable<Vec3>;
}

#[derive(Debug)]
pub struct MaterialList {
    materials: Vec<(String, Rc<dyn Material>)>,
}

impl MaterialList {
    pub fn new() -> Self {
        MaterialList {
            materials: Vec::new(),
        }
    }
    /// Add a reference-counted material to the shared material list
    pub fn add_shared_material(&mut self, name: String, material: Rc<dyn Material>) {
        self.materials.push((name, material));
    }
    /// Get the material corresponding to the same reference-counted pointer
    pub fn get_material_index(&self, material: &Rc<dyn Material>) -> Option<usize> {
        self.all_materials()
            .iter()
            .enumerate()
            .filter(|(_, mat)| Rc::ptr_eq(mat, material))
            .map(|(i, _)| i)
            .next()
    }

    /// How many materials are there
    pub fn size(&self) -> usize {
        self.materials.iter().count()
    }
    /// Get all the materials as reference counted
    pub fn all_materials(&self) -> Vec<Rc<dyn Material>> {
        self.materials.iter().map(|(_, mat)| mat.clone()).collect()
    }
}

#[derive(Debug)]
pub struct ArbitraryMaterial {
    albedo: Evaluable<Vec3>,
    metallic: Evaluable<f32>,
    // on transparent material, this acts like frosted glass
    roughness: Evaluable<f32>,
    ior: Evaluable<f32>,
    /// 0.0 is opaque, 1.0 lets all the light that is not reflected through (refracted according to the ior)
    transmission: Evaluable<f32>,
    emission: Evaluable<Vec3>,
}

impl Material for ArbitraryMaterial {
    fn get_albedo(&self) -> Evaluable<Vec3> {
        self.albedo.clone()
    }

    fn get_metallic(&self) -> Evaluable<f32> {
        self.metallic.clone()
    }

    fn get_emission(&self) -> Evaluable<Vec3> {
        self.emission.clone()
    }

    fn get_index_of_refraction(&self) -> Evaluable<f32> {
        self.ior.clone()
    }

    fn get_roughness(&self) -> Evaluable<f32> {
        self.roughness.clone()
    }

    fn get_transmission(&self) -> Evaluable<f32> {
        self.transmission.clone()
    }
}

impl ArbitraryMaterial {
    /// Parse a list of properties from to turn them into a material that can be usedto render.
    pub fn from_parsed_material(
        parsed_fields: Vec<(String, parser::Expr)>,
        expr_f32_evaluator: impl Fn(&parser::Expr) -> Result<Evaluable<f32>>,
        expr_vec3_evaluator: impl Fn(&parser::Expr) -> Result<Evaluable<Vec3>>,
    ) -> Result<Self> {
        let expressions: HashMap<String, parser::Expr> = parsed_fields.into_iter().collect();
        Ok(Self {
            albedo: expressions
                .get("albedo")
                .map(|v| expr_vec3_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(Vec3(0.0, 0.0, 0.0))))
                .context("unable to convert `albedo` to a vec3")?,
            metallic: expressions
                .get("metallic")
                .map(|v| expr_f32_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(0.0)))
                .context("unable to convert `metallic` to a float")?,
            emission: expressions
                .get("emission")
                .map(|v| expr_vec3_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(Vec3(0.0, 0.0, 0.0))))
                .context("unable to convert `emission` to a vec3")?,
            ior: expressions
                .get("ior")
                .map(|v| expr_f32_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(1.0)))
                .context("unable to convert `ior` to a float")?,
            roughness: expressions
                .get("roughness")
                .map(|v| expr_f32_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(0.0)))
                .context("unable to convert `roughness` to a float")?,
            transmission: expressions
                .get("transmission")
                .map(|v| expr_f32_evaluator(v))
                .unwrap_or(Ok(Evaluable::new(0.0)))
                .context("unable to convert `transmission` to a float")?,
        })
    }
}
