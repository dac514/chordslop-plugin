//! Keeps the triangles of the parts of the window that seldom change, so egui does not make them
//! again on every frame. The same helper is in the Control Tower plugin.

use egui::epaint::{Mesh, Primitive};
use egui::{Id, LayerId, Order, Painter, Rect, Shape, Ui};
use std::hash::Hash;
use std::sync::Arc;

/// The triangles of one part, and the key of the state they were made for.
#[derive(Clone)]
struct Kept {
    key: u64,
    meshes: Arc<[Arc<Mesh>]>,
}

/// A rectangle as a part of a [`cached`] key.
pub fn rect_key(rect: Rect) -> [u32; 4] {
    [rect.min.x, rect.min.y, rect.max.x, rect.max.y].map(f32::to_bits)
}

/// Draw a part of the window that changes only when `key` changes. The first time, and after
/// each change of `key`, `draw` makes the shapes and egui turns them into triangles. Every other
/// frame only copies those triangles. `slot` names the part.
///
/// `key` must hold everything that `draw` reads: values, colours, the hover state and the place.
/// `draw` must not draw text or a filled circle with a radius below 10 points, because their
/// triangles point into a font image that egui may rebuild.
pub fn cached(
    ui: &Ui,
    slot: impl Hash + std::fmt::Debug,
    key: impl Hash,
    draw: impl FnOnce(&Painter),
) {
    let ctx = ui.ctx();
    let scale = ctx.pixels_per_point();
    let id = Id::unique(("kept", slot));
    let key = egui::util::hash((key, scale.to_bits()));
    let kept = ctx.data(|d| d.get_temp::<Kept>(id)).filter(|kept| kept.key == key);
    let kept = kept.unwrap_or_else(|| {
        // Draw on a layer of its own, take the shapes back out, and turn them into triangles.
        let layer = LayerId::new(Order::Background, Id::unique("kept-scratch"));
        draw(&ctx.layer_painter(layer));
        let shapes = ctx.graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            let shapes = list.all_entries().cloned().collect();
            *list = Default::default();
            shapes
        });
        let meshes = ctx
            .tessellate(shapes, scale)
            .into_iter()
            .filter_map(|clipped| match clipped.primitive {
                Primitive::Mesh(mesh) => Some(Arc::new(mesh)),
                Primitive::Callback(_) => None,
            })
            .collect();
        let kept = Kept { key, meshes };
        ctx.data_mut(|d| d.insert_temp(id, kept.clone()));
        kept
    });
    let painter = ui.painter();
    for mesh in kept.meshes.iter() {
        painter.add(Shape::Mesh(mesh.clone()));
    }
}
