#!/usr/bin/env python3
"""Generate typed Rust accessors + tests for the Zenonia 3 GXL/GST tables.

Run from the workspace root:
    python3 native-port/dev-scripts/gen_tables.py

This reads the recovered payload's data/*.zt1 files, derives each table's byte
layout from the GXL header (magic, record_size, column_count, row_count, column
type table), and emits:
    native-port/src/tables.rs           typed accessors for all Xls*/Str* tables
    native-port/tests/tables.rs         record-count + spot-check tests

Format notes (verified against the ARMv7 constructor at 0xba384):
    bytes 0..4   = "GXL\\x01"
    bytes 4..6   = record_size (u16 LE)
    bytes 6..8   = column_count (u16 LE)
    bytes 8..10  = row_count (u16 LE)
    bytes 10..   = column type table (1 byte per column), then records.
    type 0/1 -> 1-byte int, type 2/3 -> 2-byte int, type 4 -> 4-byte int,
    type >= 11 -> fixed-width string of (type - 10) bytes.
"""

import json
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
APP = os.path.join(ROOT, "build", "evidence", "guest-package", "Payload", "zenonia3.app")
DATA = os.path.join(APP, "data")

# Field names recovered from binary accessors. Direct `0xba514` and `0xba4b8`
# call sites are required; unlisted columns intentionally remain unknown.
# `CMvTitleMgr::Load*` reads `data/XlsTitle.zt1` via the generic field reader
# with a column index:
#   LoadConditionType  -> column 0
#   LoadSubType        -> column (1 + sub_index), i.e. columns 1 and 2
#   LoadCompleteValue  -> column 3
#   LoadRewordItemTID  -> column 4
#   LoadItemQulity     -> column 5
FIELD_NAMES = {
    "XlsChar": {
        0: "name",
    },
    "XlsDropItem": {
        0: "drop_rate",
    },
    "XlsItem": {
        1: "item_subtype",
        2: "name",
        7: "item_category",
        11: "max_durability",
    },
    "XlsMap": {
        0: "map_name",
        1: "map_type",
        2: "map_bgm",
        3: "background_map_id",
        4: "background_map_scroll_type_bottom_layer",
        5: "background_map_scroll_type_sort_layer",
        7: "has_minimap",
    },
    "XlsNPC": {
        0: "npc_type",
        1: "name",
    },
    "XlsPCAction": {
        0: "action_type",
        14: "sound_id",
    },
    "XlsQUEST": {
        0: "name",
        1: "quest_type",
        13: "reward_type",
        14: "reward_item_tid",
        15: "reward_item_quantity",
    },
    "XlsSkill": {
        0: "name",
        10: "max_level",
    },
    "XlsTitle": {
        0: "condition_type",
        1: "sub_type_0",
        2: "sub_type_1",
        3: "complete_value",
        4: "reward_item_tid",
        5: "item_quality",
    },
}


def field_parts(t):
    if t <= 1:
        return ("u8", 1)
    if t <= 3:
        return ("u16", 2)
    if t == 4:
        return ("u32", 4)
    if t <= 10:
        raise ValueError(f"invalid column type {t}")
    return ("str", t - 10)


def parse_gxl(payload):
    if payload[:4] != b"GXL\x01":
        raise ValueError(f"bad magic {payload[:4]!r}")
    rsize, ccol, rcount = struct.unpack("<HHH", payload[4:10])
    types = list(payload[10 : 10 + ccol])
    if len(types) != ccol:
        raise ValueError("truncated type table")
    rec_start = 10 + ccol
    if len(payload) != rec_start + rsize * rcount:
        raise ValueError(
            f"size mismatch: {len(payload)} != {rec_start + rsize * rcount}"
        )
    offsets = []
    acc = 0
    kinds = []
    for t in types:
        offsets.append(acc)
        kind, size = field_parts(t)
        kinds.append(kind)
        acc += size
    if acc != rsize:
        raise ValueError(f"field sizes {acc} != record_size {rsize}")
    return {
        "rsize": rsize,
        "ccol": ccol,
        "rcount": rcount,
        "types": types,
        "offsets": offsets,
        "kinds": kinds,
        "rec_start": rec_start,
        "payload": payload,
    }


def parse_gst(payload):
    if payload[:4] != b"GST\x01":
        raise ValueError(f"bad magic {payload[:4]!r}")
    count = struct.unpack("<H", payload[4:6])[0] + 1
    return {"count": count, "payload": payload}


def load_tables():
    xls = {}
    strs = {}
    for name in sorted(os.listdir(DATA)):
        if not name.endswith(".zt1"):
            continue
        raw = open(os.path.join(DATA, name), "rb").read()
        payload = zlib.decompress(raw[8:])
        stem = name[:-4]
        if stem.startswith("Xls"):
            xls[stem] = parse_gxl(payload)
        elif stem.startswith("Str"):
            strs[stem] = parse_gst(payload)
    return xls, strs


def rust_ident(stem):
    # XlsItem -> XlsItem; StrQuest_C -> StrQuestC
    out = []
    upper_next = True
    for ch in stem:
        if ch == "_":
            upper_next = True
            continue
        if ch.isupper() and not out:
            out.append(ch)
        else:
            out.append(ch.upper() if upper_next else ch)
        upper_next = False
    return "".join(out)


def str_value(payload, index):
    """Extract a nul-trimmed string entry from a GST payload."""
    count = struct.unpack("<H", payload[4:6])[0] + 1
    data_offset = struct.unpack("<H", payload[6:8])[0]
    offsets = struct.unpack("<" + "H" * count, payload[6 : 6 + 2 * count])
    start = offsets[index]
    end = offsets[index + 1] if index + 1 < count else len(payload)
    raw = payload[start:end]
    nul = raw.find(b"\x00")
    return raw[:nul] if nul >= 0 else raw


def field_value(table, row, col):
    payload = table["payload"]
    rec = payload[table["rec_start"] + row * table["rsize"] :]
    off = table["offsets"][col]
    kind = table["kinds"][col]
    if kind == "str":
        width = table["types"][col] - 10
        raw = rec[off : off + width]
        nul = raw.find(b"\x00")
        return raw[:nul] if nul >= 0 else raw
    if kind == "u8":
        return rec[off]
    if kind == "u16":
        return struct.unpack("<H", rec[off : off + 2])[0]
    if kind == "u32":
        return struct.unpack("<I", rec[off : off + 4])[0]
    raise AssertionError(kind)


def render_rust_literal(value):
    if isinstance(value, bytes):
        return "&[" + ", ".join(f"0x{b:02x}" for b in value) + "]"
    return str(value)


def emit_tables(xls, strs):
    lines = []
    lines.append("// @generated by dev-scripts/gen_tables.py -- do not edit by hand.")
    lines.append("//! Typed accessors for the Zenonia 3 design tables (`data/Xls*.zt1`,")
    lines.append("//! `data/Str*.zt1`). Field layouts are derived from the GXL/GST")
    lines.append("//! headers, which were reverse-engineered from the ARMv7 table")
    lines.append("//! constructor (`CGsSingleton`/`0xba384`) and the `CMvTitleMgr` accessors.")
    lines.append("")
    lines.append("use super::{GstTable, GxlTable, NativeDataError, Zt1Table};")
    lines.append("")
    lines.append("/// A convenience for building a typed table from raw `.zt1` bytes.")
    lines.append("fn decode_gxl(bytes: &[u8]) -> Result<GxlTable, NativeDataError> {")
    lines.append("    GxlTable::parse(Zt1Table::parse(bytes)?.bytes())")
    lines.append("}")
    lines.append("")
    lines.append("/// A convenience for building a string table from raw `.zt1` bytes.")
    lines.append("fn decode_gst(bytes: &[u8]) -> Result<GstTable, NativeDataError> {")
    lines.append("    GstTable::parse(Zt1Table::parse(bytes)?.bytes())")
    lines.append("}")
    lines.append("")

    # Xls tables.
    for stem in sorted(xls):
        t = xls[stem]
        ident = rust_ident(stem)
        lines.append(f"/// Typed accessor for `data/{stem}.zt1` ({t['rcount']} rows x {t['rsize']} B).")
        lines.append("#[derive(Debug, Clone, Eq, PartialEq)]")
        lines.append(f"pub struct {ident} {{")
        lines.append("    table: GxlTable,")
        lines.append("}")
        lines.append("")
        lines.append(f"impl {ident} {{")
        lines.append("    /// Parse the `.zt1` bytes for this table.")
        lines.append("    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {")
        lines.append("        Ok(Self { table: decode_gxl(bytes)? })")
        lines.append("    }")
        lines.append("")
        lines.append("    pub fn table(&self) -> &GxlTable { &self.table }")
        lines.append(f"    pub fn record_count(&self) -> usize {{ self.table.row_count() as usize }}")
        lines.append(f"    pub fn record_size(&self) -> u16 {{ self.table.record_size() }}")
        lines.append(f"    pub fn column_count(&self) -> u16 {{ self.table.column_count() }}")
        lines.append("    pub fn raw_record(&self, row: usize) -> Option<&[u8]> { self.table.record(row) }")
        lines.append("")
        # Typed column accessors.
        names = FIELD_NAMES.get(stem, {})
        for col, kind in enumerate(t["kinds"]):
            field_name = names.get(col, f"unknown_{col}")
            off = t["offsets"][col]
            ty = t["types"][col]
            if kind == "str":
                lines.append(f"    /// Column {col} (offset {off}): fixed-width string field (type {ty}).")
                lines.append(f"    pub fn {field_name}(&self, row: usize) -> Option<&[u8]> {{")
                lines.append(f"        self.table.field_str(row, {col})")
                lines.append("    }")
            else:
                lines.append(f"    /// Column {col} (offset {off}): {kind} field (type {ty}).")
                lines.append(f"    pub fn {field_name}(&self, row: usize) -> Option<{kind}> {{")
                lines.append(f"        self.table.field_{kind}(row, {col})")
                lines.append("    }")
        lines.append("}")
        lines.append("")

    # Str tables.
    for stem in sorted(strs):
        s = strs[stem]
        ident = rust_ident(stem)
        lines.append(f"/// Typed accessor for `data/{stem}.zt1` ({s['count']} strings).")
        lines.append("#[derive(Debug, Clone, Eq, PartialEq)]")
        lines.append(f"pub struct {ident} {{")
        lines.append("    table: GstTable,")
        lines.append("}")
        lines.append("")
        lines.append(f"impl {ident} {{")
        lines.append("    /// Parse the `.zt1` bytes for this string table.")
        lines.append("    pub fn parse(bytes: &[u8]) -> Result<Self, NativeDataError> {")
        lines.append("        Ok(Self { table: decode_gst(bytes)? })")
        lines.append("    }")
        lines.append("")
        lines.append("    pub fn table(&self) -> &GstTable { &self.table }")
        lines.append(f"    pub fn count(&self) -> usize {{ self.table.count() as usize }}")
        lines.append("    pub fn get(&self, index: usize) -> Option<&[u8]> { self.table.entry(index) }")
        lines.append("    pub fn get_lossy(&self, index: usize) -> Option<String> {")
        lines.append("        self.table.entry(index).map(|e| String::from_utf8_lossy(e).into_owned())")
        lines.append("    }")
        lines.append("}")
        lines.append("")

    return "\n".join(lines).rstrip() + "\n"


def emit_tests(xls, strs):
    lines = []
    lines.append("// @generated by dev-scripts/gen_tables.py -- do not edit by hand.")
    lines.append("//! Integration tests that assert each design table's record/string count")
    lines.append("//! against the recovered payload and spot-check at least one field per table.")
    lines.append("")
    lines.append("use std::fs;")
    lines.append("use std::path::{Path, PathBuf};")
    lines.append("")
    lines.append("use zenonia3_native_core::tables::*;")
    lines.append("")
    lines.append("fn data_dir() -> PathBuf {")
    lines.append("    Path::new(env!(\"CARGO_MANIFEST_DIR\"))")
    lines.append("        .join(\"../build/evidence/guest-package/Payload/zenonia3.app/data\")")
    lines.append("}")
    lines.append("")
    lines.append("fn read(name: &str) -> Vec<u8> {")
    lines.append("    let path = data_dir().join(name);")
    lines.append("    fs::read(&path).unwrap_or_else(|e| panic!(\"missing {path:?}: {e}\"))")
    lines.append("}")
    lines.append("")

    for stem in sorted(xls):
        t = xls[stem]
        ident = rust_ident(stem)
        lines.append(f"#[test]")
        lines.append(f"fn {ident.lower()}_record_count_and_spot_check() {{")
        lines.append(f"    let table = {ident}::parse(&read(\"{stem}.zt1\")).unwrap();")
        lines.append(f"    assert_eq!(table.record_count(), {t['rcount']});")
        lines.append(f"    assert_eq!(table.record_size(), {t['rsize']});")
        lines.append(f"    assert_eq!(table.column_count(), {t['ccol']});")
        # Spot-check the string field when present, else the first non-zero
        # numeric field of record 0, else column 0.
        names = FIELD_NAMES.get(stem, {})
        str_col = next((c for c, k in enumerate(t["kinds"]) if k == "str"), None)
        pick = None
        if str_col is not None:
            pick = str_col
        else:
            for col in range(t["ccol"]):
                val = field_value(t, 0, col)
                if val != 0:
                    pick = col
                    break
            if pick is None:
                pick = 0
        val = field_value(t, 0, pick)
        field_name = names.get(pick, f"unknown_{pick}")
        if t["kinds"][pick] == "str":
            lines.append(f"    assert_eq!(table.{field_name}(0), Some({render_rust_literal(val)}[..]));")
        else:
            lines.append(f"    assert_eq!(table.{field_name}(0), Some({render_rust_literal(val)}));")
        lines.append("}")
        lines.append("")

    for stem in sorted(strs):
        s = strs[stem]
        ident = rust_ident(stem)
        first = str_value(s["payload"], 0)
        lines.append(f"#[test]")
        lines.append(f"fn {ident.lower()}_string_count_and_spot_check() {{")
        lines.append(f"    let table = {ident}::parse(&read(\"{stem}.zt1\")).unwrap();")
        lines.append(f"    assert_eq!(table.count(), {s['count']});")
        lines.append(f"    assert_eq!(table.get(0), Some({render_rust_literal(first)}[..]));")
        lines.append("}")
        lines.append("")

    return "\n".join(lines).rstrip() + "\n"


def main():
    xls, strs = load_tables()
    tables_rs = emit_tables(xls, strs)
    tests_rs = emit_tests(xls, strs)

    src_path = os.path.join(ROOT, "native-port", "src", "tables.rs")
    test_path = os.path.join(ROOT, "native-port", "tests", "tables.rs")
    os.makedirs(os.path.dirname(test_path), exist_ok=True)

    with open(src_path, "w") as fh:
        fh.write(tables_rs)
    with open(test_path, "w") as fh:
        fh.write(tests_rs)

    print(f"wrote {src_path} ({len(tables_rs)} bytes)")
    print(f"wrote {test_path} ({len(tests_rs)} bytes)")
    print(f"xls tables: {len(xls)}, str tables: {len(strs)}")


if __name__ == "__main__":
    main()
