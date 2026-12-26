//! macOS behind-window vibrancy using `NSVisualEffectView`, respecting the system
//! "Reduce transparency" accessibility preference.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use winit::window::Window;

use super::ns_view;
use crate::Backdrop;

/// `NSVisualEffectBlendingModeBehindWindow`.
const BLEND_BEHIND_WINDOW: isize = 0;
/// `NSVisualEffectStateFollowsWindowActiveState`.
const STATE_FOLLOWS_WINDOW: isize = 0;
/// `NSVisualEffectMaterialSidebar` (rich translucent glass).
const MATERIAL_SIDEBAR: isize = 7;
/// `NSVisualEffectMaterialUnderWindowBackground` (softer frosted glass).
const MATERIAL_UNDER_WINDOW: isize = 21;
/// `NSWindowOrderingMode::Below`.
const ORDER_BELOW: isize = -1;

/// Applies `backdrop` to `window` and returns whether behind-window vibrancy is active.
pub(crate) fn apply(window: &Window, backdrop: Backdrop) -> bool {
    let Some(content_view) = ns_view(window) else {
        return false;
    };
    // SAFETY: main-thread AppKit calls on a live window's content view.
    unsafe {
        let ns_window: *mut AnyObject = msg_send![content_view, window];
        let Some(ns_window) = ns_window.as_ref() else {
            return false;
        };
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let reduce = workspace.as_ref().is_some_and(|ws| {
            let flag: Bool = msg_send![ws, accessibilityDisplayShouldReduceTransparency];
            flag.as_bool()
        });
        let active = backdrop != Backdrop::None && !reduce;

        let _: () = msg_send![ns_window, setOpaque: Bool::new(!active)];
        let bg: *mut AnyObject = if active {
            msg_send![class!(NSColor), clearColor]
        } else {
            msg_send![class!(NSColor), windowBackgroundColor]
        };
        let _: () = msg_send![ns_window, setBackgroundColor: bg];

        let existing = find_effect_view(content_view);
        if !active {
            if let Some(view) = existing {
                let _: () = msg_send![view, setHidden: Bool::YES];
            }
            return false;
        }

        let effect_view = match existing {
            Some(view) => view,
            None => {
                let created: Retained<AnyObject> = msg_send![class!(NSVisualEffectView), new];
                let _: () = msg_send![
                    &*created,
                    setTranslatesAutoresizingMaskIntoConstraints: Bool::NO
                ];
                let _: () = msg_send![&*created, setWantsLayer: Bool::YES];
                let _: () = msg_send![
                    content_view,
                    addSubview: &*created,
                    positioned: ORDER_BELOW,
                    relativeTo: std::ptr::null::<AnyObject>()
                ];
                pin_edges(content_view, &created);
                let layer: *mut AnyObject = msg_send![&*created, layer];
                if let Some(layer) = layer.as_ref() {
                    let _: () = msg_send![layer, setZPosition: -1.0_f64];
                }
                let ptr = Retained::as_ptr(&created);
                drop(created);
                &*ptr
            }
        };

        let material = match backdrop {
            Backdrop::Mica => MATERIAL_UNDER_WINDOW,
            Backdrop::Acrylic => MATERIAL_SIDEBAR,
            Backdrop::None => unreachable!(),
        };
        let _: () = msg_send![effect_view, setBlendingMode: BLEND_BEHIND_WINDOW];
        let _: () = msg_send![effect_view, setState: STATE_FOLLOWS_WINDOW];
        let _: () = msg_send![effect_view, setMaterial: material];
        let _: () = msg_send![effect_view, setHidden: Bool::NO];
        true
    }
}

/// Finds an existing `NSVisualEffectView` subview of `content_view`, if already attached.
unsafe fn find_effect_view(content_view: &AnyObject) -> Option<&AnyObject> {
    // SAFETY: caller ensures main-thread access to a live NSView.
    unsafe {
        let cls = class!(NSVisualEffectView);
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let subviews = subviews.as_ref()?;
        let count: usize = msg_send![subviews, count];
        for index in 0..count {
            let sub: *mut AnyObject = msg_send![subviews, objectAtIndex: index];
            if let Some(sub) = sub.as_ref() {
                let matches: Bool = msg_send![sub, isKindOfClass: cls];
                if matches.as_bool() {
                    return Some(sub);
                }
            }
        }
        None
    }
}

unsafe fn pin_edges(parent: &AnyObject, child: &AnyObject) {
    // SAFETY: caller ensures both views are live NSViews on the main thread with child in parent.
    unsafe {
        let pin = |a: *mut AnyObject, b: *mut AnyObject| {
            if let (Some(a), Some(b)) = (a.as_ref(), b.as_ref()) {
                let constraint: *mut AnyObject = msg_send![a, constraintEqualToAnchor: b];
                if let Some(constraint) = constraint.as_ref() {
                    let _: () = msg_send![constraint, setActive: Bool::YES];
                }
            }
        };
        pin(
            msg_send![child, leadingAnchor],
            msg_send![parent, leadingAnchor],
        );
        pin(
            msg_send![child, trailingAnchor],
            msg_send![parent, trailingAnchor],
        );
        pin(msg_send![child, topAnchor], msg_send![parent, topAnchor]);
        pin(
            msg_send![child, bottomAnchor],
            msg_send![parent, bottomAnchor],
        );
    }
}
