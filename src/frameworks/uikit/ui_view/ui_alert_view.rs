/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIAlertView`.

use crate::frameworks::foundation::ns_string;
use crate::frameworks::foundation::NSInteger;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_super, nil, objc_classes, ClassExports,
    NSZonePtr, SEL,
};
use std::borrow::Cow;

struct UIAlertViewHostObject {
    superclass: super::UIViewHostObject,
    /// `UIAlertViewDelegate`, weak reference.
    delegate: id,
}
impl_HostObject_with_superclass!(UIAlertViewHostObject);
impl Default for UIAlertViewHostObject {
    fn default() -> Self {
        Self {
            superclass: Default::default(),
            delegate: nil,
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIAlertView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIAlertViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithTitle:(id)title
                      message:(id)message
                     delegate:(id)delegate
            cancelButtonTitle:(id)cancelButtonTitle
            otherButtonTitles:(id)otherButtonTitles {

    log!("TODO: [(UIAlertView*){:?} initWithTitle:{:?} message:{:?} delegate:{:?} cancelButtonTitle:{:?} otherButtonTitles:{:?}]", this, title, message, delegate, cancelButtonTitle, otherButtonTitles);

    let msg = if message == nil { Cow::from("(nil)") } else { ns_string::to_rust_string(env, message) };
    let title = if title == nil { Cow::from("(nil)") } else { ns_string::to_rust_string(env, title) };
    log!("UIAlertView: title: {:?}, message: {:?}", title, msg);

    let this: id = msg_super![env; this init];
    env.objc.borrow_mut::<UIAlertViewHostObject>(this).delegate = delegate;
    this
}

- (())addButtonWithTitle:(id)title {
    log!("TODO: [(UIAlertView *){:?} addButtonWithTitle:{}]", this, ns_string::to_rust_string(env, title));
}

- (())show {
    // Rendering interactive UIAlertViews is not implemented yet. Leaving an
    // invisible modal active permanently pauses some games, so take the
    // delegate's cancellation path. Do not synthesize a button click: legacy
    // apps do not consistently place the cancel action at index 0, and doing
    // so can accidentally trigger a retired App Store URL.
    log!("[(UIAlertView*){:?} show]: auto-cancelling invisible alert", this);
    let delegate = env.objc.borrow::<UIAlertViewHostObject>(this).delegate;
    if delegate == nil {
        return;
    }

    let button_index: NSInteger = 0;
    let cancel_sel: SEL = env
        .objc
        .register_host_selector("alertViewCancel:".to_string(), &mut env.mem);
    let responds: bool = msg![env; delegate respondsToSelector:cancel_sel];
    if responds {
        () = msg![env; delegate alertViewCancel:this];
    }

    let will_dismiss_sel: SEL = env.objc.register_host_selector(
        "alertView:willDismissWithButtonIndex:".to_string(),
        &mut env.mem,
    );
    let responds: bool = msg![env; delegate respondsToSelector:will_dismiss_sel];
    if responds {
        () = msg![env; delegate alertView:this willDismissWithButtonIndex:button_index];
    }

    let did_dismiss_sel: SEL = env.objc.register_host_selector(
        "alertView:didDismissWithButtonIndex:".to_string(),
        &mut env.mem,
    );
    let responds: bool = msg![env; delegate respondsToSelector:did_dismiss_sel];
    if responds {
        () = msg![env; delegate alertView:this didDismissWithButtonIndex:button_index];
    }
}

@end

};
