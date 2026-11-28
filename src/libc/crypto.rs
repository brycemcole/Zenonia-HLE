/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! CommonCrypto and friends

use crate::dyld::FunctionExports;
use crate::mem::{ConstVoidPtr, MutPtr};
use crate::{export_c_func, Environment};
use digest::Digest;
use md5::Md5;
use sha1::Sha1;

const CCHMAC_ALG_SHA1: u32 = 0;
const CCHMAC_ALG_MD5: u32 = 1;

fn CC_MD5(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let mut hasher = Md5::new();
    hasher.update(env.mem.bytes_at(data.cast(), len));
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 16).copy_from_slice(&digest[..]);
    md
}

fn CC_SHA1(env: &mut Environment, data: ConstVoidPtr, len: u32, md: MutPtr<u8>) -> MutPtr<u8> {
    let mut hasher = Sha1::new();
    hasher.update(env.mem.bytes_at(data.cast(), len));
    let digest = hasher.finalize();
    env.mem.bytes_at_mut(md, 20).copy_from_slice(&digest[..]);
    md
}

fn hmac_digest<D: Digest>(key: &[u8], data: &[u8]) -> Vec<u8> {
    let block_size = 64;
    let mut key_block = [0u8; 64];
    if key.len() > block_size {
        key_block[..<D as Digest>::output_size()].copy_from_slice(&D::digest(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner_pad = [0u8; 64];
    let mut outer_pad = [0u8; 64];
    for ((inner, outer), key_byte) in inner_pad
        .iter_mut()
        .zip(outer_pad.iter_mut())
        .zip(key_block.iter())
    {
        *inner = key_byte ^ 0x36;
        *outer = key_byte ^ 0x5c;
    }

    let mut inner = D::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = D::new();
    outer.update(outer_pad);
    outer.update(inner_digest);
    outer.finalize().to_vec()
}

fn CCHmac(
    env: &mut Environment,
    algorithm: u32,
    key: ConstVoidPtr,
    key_length: u32,
    data: ConstVoidPtr,
    data_length: u32,
    mac_out: MutPtr<u8>,
) {
    let key = env.mem.bytes_at(key.cast(), key_length);
    let data = env.mem.bytes_at(data.cast(), data_length);
    let digest = match algorithm {
        CCHMAC_ALG_SHA1 => hmac_digest::<Sha1>(key, data),
        CCHMAC_ALG_MD5 => hmac_digest::<Md5>(key, data),
        _ => panic!("CCHmac: unsupported algorithm {algorithm}"),
    };
    env.mem
        .bytes_at_mut(mac_out, digest.len() as u32)
        .copy_from_slice(&digest);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CCHmac(_, _, _, _, _, _)),
    export_c_func!(CC_MD5(_, _, _)),
    export_c_func!(CC_SHA1(_, _, _)),
];
