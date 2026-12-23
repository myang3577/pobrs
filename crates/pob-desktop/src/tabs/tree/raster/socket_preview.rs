//! The passive tree of the active build around a jewel socket, as upstream `DrawViewer` of a
//! socket slot shows it. The Items tab and the Items view of the Compare tab show it.

use std::sync::Arc;

use gpui::{AnyElement, Context, Entity, IntoElement, Pixels, RenderImage, Styled, Task, img, px};
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::DrawList;
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::scene::{PointerMarks, TreeScene};
use tiny_skia::{Pixmap, Transform};

use super::paint;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::tiles::job::render_image;

/// Side of the default view, in pixels.
const DEFAULT_SIDE: f64 = 250.;
/// Pixels for each tree unit: the view shows about the large jewel radius around the socket.
const SCALE: f64 = 0.1;
/// Device pixels for each view pixel.
const DEVICE: f32 = 2.;

/// The last drawn view of a view `V`: its socket, build revision, and image.
pub(crate) struct SocketPreview {
    side: f64,
    image: Option<(u32, u64, Arc<RenderImage>)>,
    task: Option<(u32, u64, Task<()>)>,
}

impl Default for SocketPreview {
    fn default() -> Self {
        Self::with_side(DEFAULT_SIDE)
    }
}

impl SocketPreview {
    /// A socket preview whose rendered image is `side` by `side` logical pixels.
    #[must_use]
    pub(crate) const fn with_side(side: f64) -> Self {
        Self {
            side,
            image: None,
            task: None,
        }
    }

    /// The image and its side, when the view around socket `node_id` at build `revision` is drawn.
    pub(crate) fn drawn(&self, node_id: u32, revision: u64) -> Option<(Arc<RenderImage>, Pixels)> {
        let (node, at, image) = self.image.as_ref()?;
        if *node != node_id || *at != revision {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "The view side is a small positive constant."
        )]
        let side = px(self.side as f32);
        Some((Arc::clone(image), side))
    }

    /// The view of the tree of `tree` around socket `node_id` at build `revision`. `None` until
    /// it is drawn, and without a loaded tree. `get` finds the preview in the view `V`.
    pub(crate) fn image<V: 'static>(
        &self,
        tree: &Entity<TreeTab>,
        node_id: u32,
        revision: u64,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> Option<AnyElement> {
        if let Some((image, side)) = self.drawn(node_id, revision) {
            return Some(img(image).size(side).flex_none().into_any_element());
        }
        let pending = self
            .task
            .as_ref()
            .is_some_and(|(node, at, _)| *node == node_id && *at == revision);
        if !pending {
            let entity = cx.entity();
            let tree = tree.clone();
            cx.defer(move |cx| {
                entity.update(cx, |view, cx| {
                    get(view).start(&tree, node_id, revision, cx, get);
                });
            });
        }
        None
    }

    fn start<V: 'static>(
        &mut self,
        tree: &Entity<TreeTab>,
        node_id: u32,
        revision: u64,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self
            .task
            .as_ref()
            .is_some_and(|(n, r, _)| *n == node_id && *r == revision)
        {
            return;
        }
        let Some(loaded) = tree.read(cx).tree.as_ref() else {
            return;
        };
        let side = self.side;
        let data = Arc::clone(&loaded.data);
        let graph = Arc::clone(&loaded.build.graph);
        let marks = Arc::clone(&loaded.build.marks);
        // A socket without a place in the tree shows the middle of the tree.
        let center = graph
            .node(node_id)
            .map_or_else(Point::default, |node| node.position);
        let entity = cx.entity().downgrade();
        let task = cx.spawn(async move |_, cx| {
            let image = cx
                .background_executor()
                .spawn(async move {
                    let viewport = Size::new(side, side);
                    let camera = Camera {
                        scale: SCALE,
                        offset: Point::new(0., 0.),
                    }
                    .center_on(center, viewport);
                    let pointer = PointerMarks {
                        hover: Some(node_id),
                        ..PointerMarks::default()
                    };
                    let scene = TreeScene {
                        graph: &graph,
                        art: data.art.as_deref(),
                        camera,
                        size: viewport,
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
                    let pixels = (side as f32 * DEVICE) as u32;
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
            let _ = entity.update(cx, |view, cx| {
                let preview = get(view);
                if let Some(image) = image {
                    preview.image = Some((node_id, revision, image));
                }
                preview.task = None;
                cx.notify();
            });
        });
        // A newer request replaces the task, which stops the delivery of the older view.
        self.task = Some((node_id, revision, task));
    }
}
