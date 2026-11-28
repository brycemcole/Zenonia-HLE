/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFReadStream`.

use super::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use super::cf_url::CFURLRef;
use super::CFTypeRef;
use crate::dyld::{export_c_func, FunctionExports};
use crate::libc::posix_io;
use crate::mem::MutPtr;
use crate::objc::{msg, objc_classes, ClassExports, HostObject};
use crate::Environment;

type CFReadStreamRef = CFTypeRef;
type CFStreamStatus = i32;

const KCF_STREAM_STATUS_NOT_OPEN: CFStreamStatus = 0;
const KCF_STREAM_STATUS_OPEN: CFStreamStatus = 1;
const KCF_STREAM_STATUS_READING: CFStreamStatus = 2;
const KCF_STREAM_STATUS_AT_END: CFStreamStatus = 3;
const KCF_STREAM_STATUS_CLOSED: CFStreamStatus = 4;
const KCF_STREAM_STATUS_ERROR: CFStreamStatus = 5;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _touchHLE_CFReadStream: NSObject
@end

};

struct CFReadStreamHostObject {
    fd: Option<posix_io::FileDescriptor>,
    status: CFStreamStatus,
}
impl HostObject for CFReadStreamHostObject {}

fn CFReadStreamCreateWithFile(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    file_url: CFURLRef,
) -> CFReadStreamRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default());

    let path: crate::objc::id = msg![env; file_url path];
    let path_ptr: crate::mem::ConstPtr<u8> = msg![env; path UTF8String];
    let fd = posix_io::open_direct(env, path_ptr, posix_io::O_RDONLY);
    let status = if fd == -1 {
        KCF_STREAM_STATUS_ERROR
    } else {
        KCF_STREAM_STATUS_NOT_OPEN
    };

    let class = env
        .objc
        .get_known_class("_touchHLE_CFReadStream", &mut env.mem);
    env.objc.alloc_object(
        class,
        Box::new(CFReadStreamHostObject {
            fd: if fd == -1 { None } else { Some(fd) },
            status,
        }),
        &mut env.mem,
    )
}

fn CFReadStreamOpen(env: &mut Environment, stream: CFReadStreamRef) -> bool {
    let stream = env.objc.borrow_mut::<CFReadStreamHostObject>(stream);
    if stream.fd.is_some() {
        stream.status = KCF_STREAM_STATUS_OPEN;
        true
    } else {
        stream.status = KCF_STREAM_STATUS_ERROR;
        false
    }
}

fn CFReadStreamGetStatus(env: &mut Environment, stream: CFReadStreamRef) -> CFStreamStatus {
    env.objc.borrow::<CFReadStreamHostObject>(stream).status
}

fn CFReadStreamHasBytesAvailable(env: &mut Environment, stream: CFReadStreamRef) -> bool {
    let stream = env.objc.borrow::<CFReadStreamHostObject>(stream);
    let Some(fd) = stream.fd else {
        return false;
    };
    if stream.status == KCF_STREAM_STATUS_AT_END {
        return false;
    }

    let current = posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR);
    if current == -1 {
        return false;
    }
    let end = posix_io::lseek(env, fd, 0, posix_io::SEEK_END);
    if end == -1 {
        return false;
    }
    posix_io::lseek(env, fd, current, posix_io::SEEK_SET);
    end > current
}

fn CFReadStreamRead(
    env: &mut Environment,
    stream: CFReadStreamRef,
    buffer: MutPtr<u8>,
    buffer_length: i32,
) -> i32 {
    let fd = {
        let stream = env.objc.borrow_mut::<CFReadStreamHostObject>(stream);
        let Some(fd) = stream.fd else {
            stream.status = KCF_STREAM_STATUS_ERROR;
            return -1;
        };
        if stream.status != KCF_STREAM_STATUS_OPEN
            && stream.status != KCF_STREAM_STATUS_READING
            && stream.status != KCF_STREAM_STATUS_AT_END
        {
            return -1;
        }

        stream.status = KCF_STREAM_STATUS_READING;
        fd
    };
    let read = posix_io::read(env, fd, buffer.cast(), buffer_length as u32);
    let stream = env.objc.borrow_mut::<CFReadStreamHostObject>(stream);
    if read == 0 {
        stream.status = KCF_STREAM_STATUS_AT_END;
    } else if read == -1 {
        stream.status = KCF_STREAM_STATUS_ERROR;
    }
    read
}

fn CFReadStreamClose(env: &mut Environment, stream: CFReadStreamRef) {
    let fd = {
        let stream = env.objc.borrow_mut::<CFReadStreamHostObject>(stream);
        stream.fd.take()
    };
    if let Some(fd) = fd {
        posix_io::close(env, fd);
    }
    let stream = env.objc.borrow_mut::<CFReadStreamHostObject>(stream);
    stream.status = KCF_STREAM_STATUS_CLOSED;
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFReadStreamCreateWithFile(_, _)),
    export_c_func!(CFReadStreamOpen(_)),
    export_c_func!(CFReadStreamGetStatus(_)),
    export_c_func!(CFReadStreamHasBytesAvailable(_)),
    export_c_func!(CFReadStreamRead(_, _, _)),
    export_c_func!(CFReadStreamClose(_)),
];
