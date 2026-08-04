/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSOperationQueue`.

use crate::objc::{id, objc_classes, ClassExports, TrivialHostObject};

#[derive(Default)]
pub struct State {
    main_queue: Option<id>,
    current_queue: Option<id>,
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSOperationQueue: NSObject

+ (id)mainQueue {
    if let Some(queue) = env.framework_state.foundation.ns_operation_queue.main_queue {
        queue
    } else {
        let queue = env.objc.alloc_static_object(
            this,
            Box::new(TrivialHostObject),
            &mut env.mem,
        );
        env.framework_state.foundation.ns_operation_queue.main_queue = Some(queue);
        queue
    }
}

+ (id)currentQueue {
    if let Some(queue) = env.framework_state.foundation.ns_operation_queue.current_queue {
        queue
    } else {
        let queue = env.objc.alloc_static_object(
            this,
            Box::new(TrivialHostObject),
            &mut env.mem,
        );
        env.framework_state.foundation.ns_operation_queue.current_queue = Some(queue);
        queue
    }
}

- (())addOperation:(id)operation {
    log!(
        "TODO: [(NSOperationQueue *){:?} addOperation:{:?}] (ignored)",
        this,
        operation
    );
}

- (())addOperationWithBlock:(id)block {
    log!(
        "TODO: [(NSOperationQueue *){:?} addOperationWithBlock:{:?}] (ignored)",
        this,
        block
    );
}

- (())cancelAllOperations {
    log!(
        "TODO: [(NSOperationQueue *){:?} cancelAllOperations] (ignored)",
        this
    );
}

- (())waitUntilAllOperationsAreFinished {}

- (())setMaxConcurrentOperationCount:(i32)count {
    log!(
        "TODO: [(NSOperationQueue *){:?} setMaxConcurrentOperationCount:{}] (ignored)",
        this,
        count
    );
}

@end

@implementation NSOperation: NSObject

+ (())initialize {}

- (())start {
    log!("TODO: [(NSOperation *){:?} start] (ignored)", this);
}

- (())main {
    log!("TODO: [(NSOperation *){:?} main] (ignored)", this);
}

- (())cancel {
    log!("TODO: [(NSOperation *){:?} cancel] (ignored)", this);
}

- (bool)isCancelled {
    false
}

- (bool)isExecuting {
    false
}

- (bool)isFinished {
    true
}

- (bool)isReady {
    true
}

- (())addDependency:(id)operation {
    log!(
        "TODO: [(NSOperation *){:?} addDependency:{:?}] (ignored)",
        this,
        operation
    );
}

- (())removeDependency:(id)operation {
    log!(
        "TODO: [(NSOperation *){:?} removeDependency:{:?}] (ignored)",
        this,
        operation
    );
}

@end

};
