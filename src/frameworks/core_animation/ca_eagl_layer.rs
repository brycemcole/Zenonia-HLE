/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CAEAGLLayer`.

use super::ca_layer::CALayerHostObject;
use crate::frameworks::core_graphics::{cg_image, CGPoint, CGRect, CGSize};
use crate::objc::{id, msg, msg_class, nil, objc_classes, Class, ClassExports, ObjC};
use crate::Environment;
use std::sync::atomic::{AtomicBool, Ordering};

static ZENONIA_FAST_PATH_READY: AtomicBool = AtomicBool::new(false);

pub fn mark_zenonia_fast_path_ready() {
    ZENONIA_FAST_PATH_READY.store(true, Ordering::Release);
}

fn zenonia_fast_path_ready() -> bool {
    ZENONIA_FAST_PATH_READY.load(Ordering::Acquire)
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation CAEAGLLayer: CALayer

// EAGLDrawable implementation (the only one)

- (id)drawableProperties {
    // FIXME: do we need to return an empty dictionary rather than nil?
    env.objc.borrow::<CALayerHostObject>(this).drawable_properties
}

- (())setDrawableProperties:(id)props { // NSDictionary<NSString*, id>*
    let props: id = msg![env; props copy];
    env.objc.borrow_mut::<CALayerHostObject>(this).drawable_properties = props;
}

@end

};

/// Returns whether a layer subtree has any state that can contribute pixels
/// to composition. An opaque layer with no contents is still empty; UIKit
/// creates those as structural containers around the actual drawable.
fn layer_tree_has_visible_content(objc: &ObjC, layer: id) -> bool {
    let (hidden, opacity, has_content, sublayers) = {
        let host_obj = objc.borrow::<CALayerHostObject>(layer);
        let image_has_content = host_obj.contents != nil
            && cg_image::borrow_image(objc, host_obj.contents)
                .pixels()
                .chunks_exact(4)
                .any(|pixel| pixel[3] != 0);
        let presented_pixels_have_content = host_obj
            .presented_pixels
            .as_ref()
            .is_some_and(|(pixels, _, _)| pixels.chunks_exact(4).any(|pixel| pixel[3] != 0));
        (
            host_obj.hidden,
            host_obj.opacity,
            host_obj
                .background_color
                .as_ref()
                .is_some_and(|color| color.a > 0.0)
                || image_has_content
                || presented_pixels_have_content,
            host_obj.sublayers.clone(),
        )
    };

    if hidden || opacity <= 0.0 {
        return false;
    }
    has_content
        || sublayers
            .into_iter()
            .any(|sublayer| layer_tree_has_visible_content(objc, sublayer))
}

/// If there is an opaque `CAEAGLLayer` that covers the entire screen, this
/// returns a pointer to it. Otherwise, it returns [nil].
///
/// To avoid a state management nightmare, we want to have an internal OpenGL ES
/// context for compositing, separate from any OpenGL ES contexts the app uses
/// for its rendering. When we have a `CAEAGLLayer` though, we need to transfer
/// a rendered frame from the app's context to the compositor's context, and
/// unfortunately the most practical way to do this is `glReadPixels()`, which
/// is highly inefficient. To make things efficient, then, we have a shortcut:
/// if the result of composition would be identical to the rendered frame, i.e.
/// there's a single full-screen layer, we skip transferring between contexts
/// and present it directly from the app's context. This function is used to
/// determine when that will happen.
pub fn find_fullscreen_eagl_layer(env: &mut Environment) -> id {
    if env.options.force_composition {
        return nil;
    }

    let windows = env.framework_state.uikit.ui_view.ui_window.windows.clone();
    // Assumes the windows in the list are ordered back-to-front.
    // TODO: this may not be correct once we support windowLevel.
    let Some(top_window) = windows
        .into_iter()
        .rev()
        .find(|&window| !msg![env; window isHidden])
    else {
        return nil;
    };

    let screen_bounds: CGRect = {
        let screen: id = msg_class![env; UIScreen mainScreen];
        msg![env; screen bounds]
    };

    let mut layer: id = msg![env; top_window layer];
    let mut parent_size = screen_bounds.size;

    let close = |left: f32, right: f32| (left - right).abs() <= 0.001;
    let size_matches = |left: CGSize, right: CGSize| {
        close(left.width, right.width) && close(left.height, right.height)
    };

    // Descend through the hierarchy, looking only at the last layer in each
    // list of children, since that should be the one on top.
    // TODO: this is not correct once we support zPosition.
    loop {
        assert!(layer != nil);

        // Own a snapshot so class checks and sibling inspection can borrow the
        // Objective-C runtime again without holding a host-object reference.
        let layer_host_obj: CALayerHostObject = env.objc.borrow::<CALayerHostObject>(layer).clone();

        let transform = layer_host_obj.affine_transform;
        let identity_fullscreen =
            transform.is_identity() && size_matches(layer_host_obj.bounds.size, parent_size);
        let quarter_turn = close(transform.a, 0.0)
            && close(transform.d, 0.0)
            && close(transform.tx, 0.0)
            && close(transform.ty, 0.0)
            && ((close(transform.b, 1.0) && close(transform.c, -1.0))
                || (close(transform.b, -1.0) && close(transform.c, 1.0)));
        let rotated_fullscreen = quarter_turn
            && close(layer_host_obj.bounds.size.width, parent_size.height)
            && close(layer_host_obj.bounds.size.height, parent_size.width);

        // Legacy landscape apps commonly rotate a 480x320 window layer into a
        // portrait 320x480 screen coordinate space. That is still a true
        // fullscreen layer and can use the direct EAGL presentation path. Keep
        // carrying the current layer's untransformed bounds for its children.
        if (!identity_fullscreen && !rotated_fullscreen)
            || layer_host_obj.bounds.origin != (CGPoint { x: 0.0, y: 0.0 })
            || layer_host_obj.anchor_point != (CGPoint { x: 0.5, y: 0.5 })
            || !close(layer_host_obj.position.x, parent_size.width / 2.0)
            || !close(layer_host_obj.position.y, parent_size.height / 2.0)
            || layer_host_obj.hidden
            || layer_host_obj.opacity != 1.0
        {
            return nil;
        }

        parent_size = layer_host_obj.bounds.size;

        // UIKit can put an empty structural/interaction overlay after the
        // drawable. The old last-child walk treated that overlay as the
        // fullscreen leaf and forced the expensive readback compositor. If a
        // direct child is the real CAEAGLLayer, accept it when every sibling
        // above it is demonstrably empty.
        let ca_eagl_layer_class: Class = msg_class![env; CAEAGLLayer class];
        let child_ids = layer_host_obj.sublayers.clone();
        if let Some(candidate_index) = child_ids
            .iter()
            .position(|&child| msg![env; child isKindOfClass:ca_eagl_layer_class])
        {
            let candidate = child_ids[candidate_index];
            let candidate_obj = env.objc.borrow::<CALayerHostObject>(candidate);
            let candidate_transform = candidate_obj.affine_transform;
            let candidate_fullscreen = candidate_transform.is_identity()
                && size_matches(candidate_obj.bounds.size, parent_size)
                && candidate_obj.bounds.origin == (CGPoint { x: 0.0, y: 0.0 })
                && candidate_obj.anchor_point == (CGPoint { x: 0.5, y: 0.5 })
                && close(candidate_obj.position.x, parent_size.width / 2.0)
                && close(candidate_obj.position.y, parent_size.height / 2.0)
                && !candidate_obj.hidden
                && candidate_obj.opacity == 1.0;
            let later_sibling_has_content = child_ids[candidate_index + 1..]
                .iter()
                .copied()
                .any(|sibling| layer_tree_has_visible_content(&env.objc, sibling));
            let try_sibling_fast_path =
                env.options.zenonia_native_fast_path && zenonia_fast_path_ready();

            if candidate_fullscreen && (!later_sibling_has_content || try_sibling_fast_path) {
                return candidate;
            }
        }

        if let Some(&next) = layer_host_obj.sublayers.last() {
            layer = next;
        } else {
            break;
        }
    }

    // CAEAGLLayer itself defaults to transparent in touchHLE, but a
    // fullscreen renderbuffer still supplies the complete frame. The
    // fullscreen geometry checks above ensure that no other visible layer can
    // contribute pixels, so do not force this path through CPU readback just
    // because the leaf did not explicitly set opaque.
    let ca_eagl_layer_class: Class = msg_class![env; CAEAGLLayer class];
    let is_ca_eagl_layer: bool = msg![env; layer isKindOfClass:ca_eagl_layer_class];
    if !is_ca_eagl_layer {
        return nil;
    }

    layer
}

/// For use by `EAGLContext` when presenting to a `CAEAGLLayer`:
/// [std::mem::take]s the buffer used to hold the pixels. It should be passed
/// back to [present_pixels] once it has been filled.
pub fn get_pixels_vec_for_presenting(env: &mut Environment, layer: id) -> Vec<u8> {
    env.objc
        .borrow_mut::<CALayerHostObject>(layer)
        .presented_pixels
        .take()
        .map(|(vec, _width, _height)| vec)
        .unwrap_or_default()
}

/// For use by `EAGLContext` when presenting to a `CAEAGLLayer`: provide the new
/// frame rendered by the app, so it can be used when compositing. The buffer
/// should have been obtained with [get_pixels_vec_for_presenting] before
/// filling. The data must be in RGBA8 format.
pub fn present_pixels(env: &mut Environment, layer: id, pixels: Vec<u8>, width: u32, height: u32) {
    let host_obj = env.objc.borrow_mut::<CALayerHostObject>(layer);
    host_obj.presented_pixels = Some((pixels, width, height));
    host_obj.gles_texture_is_up_to_date = false;
}
