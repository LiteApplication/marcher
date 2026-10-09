use anyhow::{Error, Result};
use fragment_shader_builder::TestFragmentBuilder;

use crate::fragment_shader_builder::{
    FragmentBuilder,
    materials::{MaterialList, MaterialPreset, PresetSurface},
    scene::{BoxObject, InfiniteYPlane, Scene, Sphere},
};

#[macro_use]
extern crate glium;

mod fragment_shader_builder;
mod graphical_types;
mod ui;

fn main() -> Result<()> {
    let event_loop = glium::winit::event_loop::EventLoop::builder()
        .build()
        .expect("event loop building");

    let mut materials = MaterialList::new();

    materials.add_material(
        "colored_thingy".to_string(),
        PresetSurface::from_preset(MaterialPreset::Gold)
            .with_roughness(0.0)
            .unwrap(),
    );
    materials.add_material(
        "colored_thingy2".to_string(),
        PresetSurface::from_preset(MaterialPreset::Gold)
            .with_albedo(1.0, 0.5, 0.7)
            .unwrap(),
    );

    materials.add_material(
        "floor".to_string(),
        PresetSurface::from_preset(MaterialPreset::PlasticWhite)
            .with_roughness(0.5)
            .unwrap(),
    );
    materials.add_material(
        "colored_thingy3".to_string(),
        PresetSurface::from_preset(MaterialPreset::Aluminum),
    );

    materials.add_material(
        "lamp".to_string(),
        PresetSurface::from_preset(MaterialPreset::EmissiveLight),
    );

    materials.add_material(
        "red_lamp".to_string(),
        PresetSurface::from_preset(MaterialPreset::EmissiveLight)
            .with_emission_albedo(10.0, 1.0, 1.0)
            .unwrap(),
    );
    materials.add_material(
        "blue_lamp".to_string(),
        PresetSurface::from_preset(MaterialPreset::EmissiveLight)
            .with_emission_albedo(1.0, 2.0, 10.0)?,
    );

    materials.add_material(
        "glass".to_string(),
        PresetSurface::from_preset(MaterialPreset::Glass).with_ior(1.2)?,
    );

    let mut scene = Scene::new();

    for (center, material) in [
        ([3.0, 2.0, 2.0], "red_lamp"),
        ([-1.0, 2.0, 4.0], "blue_lamp"),
        ([-2.0, 3.0, 1.0], "lamp"),
    ] {
        scene.add_object(
            Sphere::build(
                center,
                0.2,
                materials.get_material(&material.to_string()).unwrap(),
            )
            .unwrap(),
        );
    }

    scene.add_object(
        Sphere::build(
            [0.0, 0.0, 2.0],
            1.0,
            materials
                .get_material(&"colored_thingy".to_string())
                .unwrap(),
        )
        .unwrap(),
    );
    scene.add_object(
        Sphere::build(
            [1.0, 0.0, 5.0],
            2.0,
            materials
                .get_material(&"colored_thingy2".to_string())
                .unwrap(),
        )
        .unwrap(),
    );

    scene.add_object(InfiniteYPlane::new(
        -0.5,
        materials.get_material(&"floor".to_string()).unwrap(),
    ));

    scene.add_object(BoxObject::build(
        [0.0, 3.0, 0.0],
        [0.5, 0.5, 0.5],
        materials
            .get_material(&"colored_thingy3".to_string())
            .unwrap(),
    )?);

    scene.add_object(
        BoxObject::build(
            [1.0, 3.0, 2.0],
            [0.5, 1.0, 1.0],
            materials.get_material(&"glass".to_string()).unwrap(),
        )
        .unwrap(),
    );

    let fragment_builder = TestFragmentBuilder::new(materials, scene);

    fragment_builder.debug_print();

    let mut app =
        ui::Application::build(&event_loop, fragment_builder).expect("could not initialise app");
    event_loop
        .run_app(&mut app)
        .expect("Error while running the app");

    let _ = materials;
    Ok(())
}
