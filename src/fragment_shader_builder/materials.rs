mod pbr;

use std::rc::Rc;

pub use pbr::{MaterialPreset, PresetSurface};

/// This trait represents some material that we will use inside the verted shader to
pub trait Material {
    /// Get the code to define the struct for this material
    fn get_struct(&self) -> String {
        let (r, g, b) = self.get_albedo();
        let metallic = self.get_metallic();
        let roughness = self.get_roughness();
        let ior = self.get_index_of_refraction();
        let (e_r, e_g, e_b) = self.get_emission();
        let transmission = self.get_transmission();
        return format!(
            "Material(vec3({r}, {g}, {b}), {metallic}, {roughness}, {ior}, vec3({e_r}, {e_g}, {e_b}), {transmission})"
        );
    }

    fn get_albedo(&self) -> (f32, f32, f32);
    fn get_metallic(&self) -> f32;
    fn get_roughness(&self) -> f32;
    fn get_index_of_refraction(&self) -> f32;
    /// 0.0 is opaque, 1.0 is fully transparent (apart from the reflections)
    fn get_transmission(&self) -> f32;
    fn get_emission(&self) -> (f32, f32, f32);
}

pub struct MaterialList {
    materials: Vec<(String, Rc<dyn Material>)>,
}

impl MaterialList {
    pub fn new() -> Self {
        MaterialList {
            materials: Vec::new(),
        }
    }
    pub fn get_material(&self, name: &String) -> Option<Rc<dyn Material>> {
        self.materials
            .iter()
            .find(|(n, _)| name == n)
            .map(|(_, mat)| mat.clone())
    }
    pub fn add_material(&mut self, name: String, material: impl Material + 'static) {
        self.materials.push((name, Rc::new(material)));
    }
    pub fn get_material_index(&self, material: &Rc<dyn Material>) -> Option<usize> {
        self.all_materials()
            .iter()
            .enumerate()
            .filter(|(_, mat)| Rc::ptr_eq(mat, material))
            .map(|(i, _)| i)
            .next()
    }

    pub fn size(&self) -> usize {
        self.materials.iter().count()
    }

    pub fn all_materials(&self) -> Vec<Rc<dyn Material>> {
        self.materials.iter().map(|(_, mat)| mat.clone()).collect()
    }
}
