#[derive(Copy, Clone)]
pub(crate) struct Vertex {
    pub position: [f32; 2],
}
implement_vertex!(Vertex, position);

pub fn normalize_vector(v: (f32, f32, f32)) -> Option<(f32, f32, f32)> {
    let length = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
    if length == 0.0 {
        None
    } else {
        Some((v.0 / length, v.1 / length, v.2 / length))
    }
}
