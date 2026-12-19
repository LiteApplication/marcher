// Materials of the hall. Emissive materials on a sphere also act as lights (see the hall).

material Stone {
    albedo: (0.9, 0.88, 0.85),
    metallic: 0,
    roughness: 0.7,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material DarkStone {
    albedo: (0.7, 0.7, 0.73),
    metallic: 0,
    roughness: 0.5,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material MarbleFloor {
    albedo: (0.6, 0.62, 0.66),
    metallic: 0,
    roughness: 0.12,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material WhiteMarble {
    albedo: (0.92, 0.91, 0.88),
    metallic: 0,
    roughness: 0.15,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Carpet {
    albedo: (0.85, 0.85, 0.87),
    metallic: 0,
    roughness: 0.9,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Bronze {
    albedo: (0.55, 0.36, 0.17),
    metallic: 0.6,
    roughness: 0.3,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material FrameMetal {
    albedo: (0.03, 0.03, 0.035),
    metallic: 0.6,
    roughness: 0.35,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Gold {
    albedo: (1, 0.78, 0.35),
    metallic: 0.25,
    roughness: 0.3,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Chrome {
    albedo: (0.95, 0.95, 0.97),
    metallic: 0.6,
    roughness: 0.02,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Copper {
    albedo: (0.95, 0.45, 0.3),
    metallic: 0.6,
    roughness: 0.18,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Obsidian {
    albedo: (0.015, 0.015, 0.02),
    metallic: 0.2,
    roughness: 0.03,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Jade {
    albedo: (0.1, 0.9, 0.55),
    metallic: 0,
    roughness: 0.25,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Ruby {
    albedo: (0.75, 0.04, 0.08),
    metallic: 0,
    roughness: 0.12,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Pearl {
    albedo: (0.92, 0.88, 0.95),
    metallic: 0.3,
    roughness: 0.15,
    ior: 1.5,
    transmission: 0,
    emission: (0, 0, 0),
}

material Glass {
    albedo: (1, 1, 1),
    metallic: 0,
    roughness: 0.02,
    ior: 1.2,
    transmission: 1,
    emission: (0, 0, 0),
}

material TintedGlass {
    albedo: (0.75, 0.88, 1),
    metallic: 0,
    roughness: 0.02,
    ior: 1.2,
    transmission: 1,
    emission: (0, 0, 0),
}

material WarmLamp {
    albedo: (1, 0.8, 0.5),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (528.00, 264.00, 70.40),
}

material CyanLamp {
    albedo: (0.2, 0.8, 1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (0, 45, 80),
}

material MagentaLamp {
    albedo: (1, 0.2, 0.7),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (80, 0, 50),
}

material VioletLamp {
    albedo: (0.5, 0.3, 1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (32, 5, 90),
}

material AmberLamp {
    albedo: (1, 0.5, 0.1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (80, 26, 0),
}

material GreenLamp {
    albedo: (0.3, 1, 0.5),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (0, 80, 22),
}

material GlowCyan {
    albedo: (0.2, 0.8, 1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (0.00, 11.52, 19.20),
}

material GlowMagenta {
    albedo: (1, 0.2, 0.7),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (19.20, 0.00, 12.48),
}

material GlowAmber {
    albedo: (1, 0.5, 0.1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (19.20, 6.72, 0.00),
}

material GlowViolet {
    albedo: (0.5, 0.3, 1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (8.64, 0.96, 21.12),
}

// Small bright lights, placed next to the camera for the close-up renders

material KeyCyan {
    albedo: (0.2, 0.8, 1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (0, 90, 150),
}

material KeyMagenta {
    albedo: (1, 0.2, 0.7),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (150, 0, 90),
}

material KeyAmber {
    albedo: (1, 0.5, 0.1),
    metallic: 0,
    roughness: 1,
    ior: 1,
    transmission: 0,
    emission: (160, 60, 0),
}
