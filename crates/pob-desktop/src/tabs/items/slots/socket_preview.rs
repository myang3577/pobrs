//! The passive tree of the build around a jewel socket, as upstream `DrawViewer` of a socket
//! slot shows it.

use std::sync::Arc;

use gpui::{AnyElement, Context, IntoElement, RenderImage, Styled, Task, img, px};
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::DrawList;
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::scene::{PointerMarks, TreeScene};
use tiny_skia::{Pixmap, Transform};

use super::super::ItemsTab;
use crate::tabs::tree::raster::paint;
use crate::tabs::tree::tiles::job::render_image;

/// Side of the view, in pixels.
const SIDE: f64 = 250.;
/// Pixels for each tree unit: the view shows about the large jewel radius around the socket.
const SCALE: f64 = 0.1;
/// Device pixels for each view pixel.
const DEVICE: f32 = 2.;

/// The last drawn view: its socket, build revision, and image.
#[derive(Default)]
pub(in super::super) struct SocketPreview {
    image: Option<(u32, u64, Arc<RenderImage>)>,
    task: Option<(u32, u64, Task<()>)>,
}

impl ItemsTab {
    /// The view of the tree around socket `node_id`. `None` until it is drawn, and without a
    /// loaded tree.
    pub(in super::super) fn socket_preview_image(
        &self,
        node_id: u32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let revision = self.revision;
        let preview = &self.slots.preview;
        if let Some((node, at, image)) = &preview.image
            && *node == node_id
            && *at == revision
        {
            return Some(
                img(Arc::clone(image))
                    .size(px(250.))
                    .flex_none()
                    .into_any_element(),
            );
        }
        let pending = preview
            .task
            .as_ref()
            .is_some_and(|(node, at, _)| *node == node_id && *at == revision);
        if !pending {
            let entity = cx.entity();
            cx.defer(move |cx| {
                entity.update(cx, |tab, cx| {
                    tab.start_socket_preview(node_id, revision, cx);
                });
            });
        }
        None
    }

    fn start_socket_preview(&mut self, node_id: u32, revision: u64, cx: &mut Context<Self>) {
        if self
            .slots
            .preview
            .task
            .as_ref()
            .is_some_and(|(n, r, _)| *n == node_id && *r == revision)
        {
            return;
        }
        let Some(loaded) = self.tree.read(cx).tree.as_ref() else {
            return;
        };
        let data = Arc::clone(&loaded.data);
        let graph = Arc::clone(&loaded.build.graph);
        let marks = Arc::clone(&loaded.build.marks);
        let Some(center) = graph.node(node_id).map(|node| node.position) else {
            return;
        };
        let entity = cx.entity().downgrade();
        let task = cx.spawn(async move |_, cx| {
            let image = cx
                .background_executor()
                .spawn(async move {
                    let size = Size::new(SIDE, SIDE);
                    let camera = Camera {
                        scale: SCALE,
                        offset: Point::new(0., 0.),
                    }
                    .center_on(center, size);
                    let pointer = PointerMarks {
                        hover: Some(node_id),
                        ..PointerMarks::default()
                    };
                    let scene = TreeScene {
                        graph: &graph,
                        art: data.art.as_deref(),
                        camera,
                        size,
                        build: &marks,
                        pointer: &pointer,
                        ring_clock: 0.,
                    };
                    let list = DrawList::tree(&scene);
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "The view side is a small positive constant."
                    )]
                    let pixels = (SIDE as f32 * DEVICE) as u32;
                    let mut pixmap = Pixmap::new(pixels, pixels)?;
                    paint(
                        &mut pixmap.as_mut(),
                        &data.pixmaps,
                        Transform::from_scale(DEVICE, DEVICE),
                        &list.items,
                    );
                    Some(render_image(pixmap, false))
                })
                .await;
            let _ = entity.update(cx, |tab, cx| {
                if let Some(image) = image {
                    tab.slots.preview.image = Some((node_id, revision, image));
                }
                tab.slots.preview.task = None;
                cx.notify();
            });
        });
        // A newer request replaces the task, which stops the delivery of the older view.
        self.slots.preview.task = Some((node_id, revision, task));
    }
}
