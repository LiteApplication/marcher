//! Here we process all things related to namespaces, name resolution, importing and file loading
//!

use std::{collections::HashMap, fs, path, rc::Rc};

use anyhow::{Context, Result, anyhow};

use crate::{
    fragment_shader_builder::{materials::ArbitraryMaterial, scene::Scene},
    language::{
        definitions::{Definition, Function, kind_name},
        parser::{self, File},
        shapes,
        values::Evaluable,
    },
};

/// Something that can be looked up by name in a [`Namespace`], see [`Namespace::resolve`]
pub trait NamespaceItem: Sized {
    /// Shown in error messages
    const KIND: &'static str;
    /// The table of the namespace that holds this kind of item.
    fn table(namespace: &Namespace) -> &HashMap<String, Self>;
}

impl NamespaceItem for Function {
    const KIND: &'static str = "function";
    fn table(namespace: &Namespace) -> &HashMap<String, Self> {
        &namespace.functions
    }
}

/// shapes, objects, transformers and scenes: check `kind` if you need a specific one
impl NamespaceItem for Definition {
    const KIND: &'static str = "definition";
    fn table(namespace: &Namespace) -> &HashMap<String, Self> {
        &namespace.definitions
    }
}

/// Materials are shared, so that the objects using the same one use the same entry in the material list
impl NamespaceItem for Rc<ArbitraryMaterial> {
    const KIND: &'static str = "material";
    fn table(namespace: &Namespace) -> &HashMap<String, Self> {
        &namespace.materials
    }
}

#[derive(Debug)]
pub struct Namespace {
    namespaces: HashMap<String, Box<Namespace>>,
    // shapes, objects, transformers and scenes. They take parameters, so they only
    // become scene objects once they are called.
    definitions: HashMap<String, Definition>,
    functions: HashMap<String, Function>,
    materials: HashMap<String, Rc<ArbitraryMaterial>>,
    /// The standard library does not fall back on itself
    is_std: bool,
}

impl Namespace {
    /// An empty namespace. It is not the standard library, so unknown names fall back on it.
    pub fn new() -> Self {
        Self {
            namespaces: HashMap::new(),
            definitions: HashMap::new(),
            functions: HashMap::new(),
            materials: HashMap::new(),
            is_std: false,
        }
    }

    /// What kind of thing `name` is in this namespace (not looking into the other namespaces)
    fn describe(&self, name: &str) -> Option<&'static str> {
        if self.namespaces.contains_key(name) {
            Some("namespace")
        } else if self.materials.contains_key(name) {
            Some("material")
        } else if self.functions.contains_key(name) {
            Some("function")
        } else {
            self.definitions.get(name).map(|d| kind_name(d.kind))
        }
    }

    /// Whether this is the standard library
    pub fn is_std(&self) -> bool {
        self.is_std
    }

    /// Finds a `T` from its path (`a::b::name`), and the namespace it was found in (the one
    /// that has to be used to understand it). `Ok(None)` if nothing has that name, an error if the
    /// namespace does not exist or if the name is something else than a `T`.
    /// A name without a namespace that is not found falls back on the standard library.
    pub fn resolve_in<T: NamespaceItem>(
        &self,
        path: &[String],
    ) -> Result<Option<(&T, &Namespace)>> {
        let (name, parents) = path.split_last().ok_or_else(|| anyhow!("Empty path"))?;
        let mut namespace = self;
        for (i, parent) in parents.iter().enumerate() {
            namespace = namespace
                .namespaces
                .get(parent)
                .ok_or_else(|| anyhow!("Unknown namespace `{}`", path[..=i].join("::")))?;
        }
        if let Some(item) = T::table(namespace).get(name) {
            return Ok(Some((item, namespace)));
        }
        if let Some(found) = namespace.describe(name) {
            return Err(anyhow!(
                "`{}` is a {found}, expected a {}",
                path.join("::"),
                T::KIND
            ));
        }
        if parents.is_empty() && !self.is_std {
            let std = std_namespace();
            if let Some(item) = T::table(std).get(name) {
                return Ok(Some((item, std)));
            }
        }
        Ok(None)
    }

    /// Same as [`Namespace::resolve_in`], without the namespace the item was found in.
    pub fn resolve_opt<T: NamespaceItem>(&self, path: &[String]) -> Result<Option<&T>> {
        Ok(self.resolve_in(path)?.map(|(item, _)| item))
    }

    /// Same as [`Namespace::resolve_opt`], but it is an error if nothing has that name
    pub fn resolve<T: NamespaceItem>(&self, path: &[String]) -> Result<&T> {
        self.resolve_opt(path)?
            .ok_or_else(|| anyhow!("Unknown {} `{}`", T::KIND, path.join("::")))
    }

    /// Builds the scene called `name`
    pub fn scene(&self, name: &str) -> Result<Scene> {
        let definition = self.resolve::<Definition>(&[name.to_string()])?;
        shapes::evaluate_scene(definition, self)
    }

    /// Adds an imported file under `name` (`import "file" as name`). An error if the name is already used by a namespace.
    pub fn add_namespace(&mut self, name: String, namespace: Namespace) -> Result<()> {
        if self.namespaces.contains_key(&name) {
            return Err(anyhow!(
                "Unable to import namespace {name}, another namespace with that name already exists",
            ));
        }
        self.namespaces.insert(name, Box::new(namespace));
        Ok(())
    }

    /// Merges everything of an imported file directly into this namespace (`import "file"` without an alias).
    /// It doesn't check for name collisions yet: an item with the same name is silently replaced.
    pub fn append_namespace(&mut self, namespace: Namespace) -> Result<()> {
        // TODO : Name collision check
        self.namespaces.extend(namespace.namespaces);
        self.definitions.extend(namespace.definitions);
        self.functions.extend(namespace.functions);
        self.materials.extend(namespace.materials);
        Ok(())
    }

    /// Adds a shape, object, transformer or scene. An error if a definition has the same name.
    pub fn add_definition(&mut self, definition: Definition) -> Result<()> {
        if self.definitions.contains_key(&definition.name) {
            return Err(anyhow!(
                "Unable to define {}, another definition with that name already exists",
                definition.name
            ));
        }
        self.definitions.insert(definition.name.clone(), definition);
        Ok(())
    }

    /// Adds a function. An error if a function has the same name.
    pub fn add_function(&mut self, function: Function) -> Result<()> {
        if self.functions.contains_key(&function.name) {
            return Err(anyhow!(
                "Unable to define function {}, another function with that name already exists",
                function.name
            ));
        }
        self.functions.insert(function.name.clone(), function);
        Ok(())
    }

    /// Adds a material under `name`, behind an `Rc` so that the objects using it share it. An error if the name is taken.
    pub fn add_material(&mut self, name: String, material: ArbitraryMaterial) -> Result<()> {
        if self.materials.contains_key(&name) {
            return Err(anyhow!(
                "Unable to import material {name}, another material with that name already exists",
            ));
        }
        self.materials.insert(name, Rc::new(material));
        Ok(())
    }
}

/// The standard library, loaded once per thread
fn std_namespace() -> &'static Namespace {
    thread_local! {
        static STD: &'static Namespace = Box::leak(Box::new({
            let source = include_str!("stdlib.mc");
            let file = parser::parse_named("<stdlib>", source).expect("the stdlib does not parse");
            let mut namespace =
                process_file(file, path::Path::new("")).expect("the stdlib is invalid");
            namespace.is_std = true;
            namespace
        }));
    }
    STD.with(|std| *std)
}

/// Builds the namespace of a parsed file, item by item and in order, so an item can only use what is above it.
/// Imports are loaded relative to `relative_folder`, and materials are evaluated with what is defined so far.
pub fn process_file(file: File, relative_folder: &path::Path) -> Result<Namespace> {
    let mut namespace = Namespace::new();
    for item in file.items {
        match item {
            super::parser::Item::Import { path, alias } => {
                let imported_ns = import_file(relative_folder.join(&path).as_path())
                    .context(format!("Unable to import {}", path))?;
                match alias {
                    None => namespace.append_namespace(imported_ns)?,
                    Some(alias) => namespace.add_namespace(alias, imported_ns)?,
                }
            }

            super::parser::Item::Material { name, fields } => {
                let material = ArbitraryMaterial::from_parsed_material(
                    fields,
                    |expr| Evaluable::from_expr(expr, &namespace),
                    |expr| Evaluable::from_expr(expr, &namespace),
                )?;

                namespace.add_material(name, material)?;
            }

            parser::Item::Function(def) => namespace.add_function(Function::from_parsed(def)?)?,

            parser::Item::Def(def) => namespace.add_definition(Definition::from_parsed(def)?)?,
        }
    }
    Ok(namespace)
}

/// Reads and parses the file at `path`, and turns it into a namespace (see [`process_file`]).
/// Its own imports are relative to the folder of the file.
pub fn import_file(path: &path::Path) -> Result<Namespace> {
    let file_content = fs::read_to_string(path)?;
    let file_parsed = parser::parse_named(
        &path
            .to_str()
            .expect("The import path is not valid unicode."),
        &file_content.as_str(),
    )?;
    let parent_folder = path.parent();
    // we were able to read the file earlier meaning it cannot be empty or "/"
    let namespace = process_file(file_parsed, parent_folder.unwrap());
    namespace
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns(src: &str) -> Namespace {
        process_file(parser::parse(src).unwrap(), path::Path::new(".")).unwrap()
    }

    #[test]
    fn resolves_by_type() {
        let mut root = ns("function f(float x) float { output: x }
                           material Gold { metallic: 1.0 }");
        root.add_namespace("sub".into(), ns("shape S(vec3 a) { output: a }"))
            .unwrap();
        let path = |p: &str| p.split("::").map(String::from).collect::<Vec<_>>();

        assert!(root.resolve::<Function>(&path("f")).is_ok());
        assert!(root.resolve::<Rc<ArbitraryMaterial>>(&path("Gold")).is_ok());
        assert!(root.resolve::<Definition>(&path("sub::S")).is_ok());
        // wrong type, missing item, missing namespace
        let err = root.resolve::<Function>(&path("Gold")).unwrap_err();
        assert_eq!(err.to_string(), "`Gold` is a material, expected a function");
        // the standard library is available everywhere, unless shadowed
        assert!(root.resolve::<Definition>(&path("Box")).is_ok());
        assert!(root.resolve::<Definition>(&path("sub::Box")).is_err());
        assert!(root.resolve::<Function>(&path("nope")).is_err());
        assert!(
            root.resolve_opt::<Function>(&path("nope"))
                .unwrap()
                .is_none()
        );
        assert!(root.resolve::<Definition>(&path("other::S")).is_err());
        assert!(root.resolve::<Function>(&path("sub::S")).is_err());
    }
}
