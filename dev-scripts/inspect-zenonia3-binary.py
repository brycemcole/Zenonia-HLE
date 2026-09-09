#!/usr/bin/env python3

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import struct
import zipfile


GAME_BINARY = "Payload/zenonia3.app/zenonia3"
CPU_TYPE_ARM = 12
ARM_SLICES = {6: "armv6", 9: "armv7"}


def u32(data: bytes, offset: int, endian: str = "<") -> int:
    return struct.unpack_from(f"{endian}I", data, offset)[0]


def text(value: bytes) -> str:
    return value.split(b"\0", 1)[0].decode("ascii", "replace")


def thin_report(data: bytes) -> dict[str, object]:
    if u32(data, 0) != 0xFEEDFACE:
        raise ValueError("expected a 32-bit little-endian Mach-O slice")
    _, cpu_type, cpu_subtype, file_type, command_count, command_size, flags = struct.unpack_from(
        "<IiiIIII", data, 0
    )
    report: dict[str, object] = {
        "cpu_type": cpu_type,
        "cpu_subtype": cpu_subtype,
        "file_type": file_type,
        "load_commands": command_count,
        "load_command_bytes": command_size,
        "flags": flags,
        "segments": [],
        "sections": [],
    }
    segments: list[dict[str, object]] = []
    sections: list[dict[str, object]] = []
    encryption: dict[str, int] | None = None
    cursor = 28
    for _ in range(command_count):
        command = u32(data, cursor)
        size = u32(data, cursor + 4)
        if size < 8 or cursor + size > len(data):
            raise ValueError(f"invalid load command at 0x{cursor:x}")
        if command == 1:
            segment_name = text(data[cursor + 8 : cursor + 24])
            vmaddr, vmsize, fileoff, filesize = struct.unpack_from(
                "<IIII", data, cursor + 24
            )
            section_count = u32(data, cursor + 48)
            segments.append(
                {
                    "name": segment_name,
                    "vmaddr": vmaddr,
                    "vmsize": vmsize,
                    "fileoff": fileoff,
                    "filesize": filesize,
                    "sections": section_count,
                }
            )
            section_cursor = cursor + 56
            for _ in range(section_count):
                section_name = text(data[section_cursor : section_cursor + 16])
                section_segment = text(data[section_cursor + 16 : section_cursor + 32])
                address, section_size, file_offset = struct.unpack_from(
                    "<III", data, section_cursor + 32
                )
                sections.append(
                    {
                        "segment": section_segment,
                        "name": section_name,
                        "vmaddr": address,
                        "size": section_size,
                        "fileoff": file_offset,
                    }
                )
                section_cursor += 68
        elif command == 0x21 and size >= 20:
            cryptoff, cryptsize, cryptid = struct.unpack_from("<III", data, cursor + 8)
            encryption = {"offset": cryptoff, "size": cryptsize, "id": cryptid}
        cursor += size
    report["segments"] = segments
    report["sections"] = sections
    report["encryption"] = encryption
    text_section = next(
        (section for section in sections if section["segment"] == "__TEXT" and section["name"] == "__text"),
        None,
    )
    report["text"] = text_section
    return report


def binary_report(data: bytes) -> dict[str, object]:
    if u32(data, 0, ">") == 0xCAFEBABE:
        count = u32(data, 4, ">")
        slices: list[dict[str, object]] = []
        for index in range(count):
            cursor = 8 + index * 20
            cpu_type, cpu_subtype, offset, size, alignment = struct.unpack_from(
                ">IIIII", data, cursor
            )
            if cpu_type != CPU_TYPE_ARM:
                continue
            name = ARM_SLICES.get(cpu_subtype & 0xFF, f"arm-subtype-{cpu_subtype & 0xFF}")
            report = thin_report(data[offset : offset + size])
            report.update({"name": name, "offset": offset, "size": size, "alignment": alignment})
            slices.append(report)
        return {"format": "fat32", "architectures": slices}
    return {"format": "thin32", "architectures": [thin_report(data)]}


def read_source(path: Path) -> tuple[str, bytes]:
    if path.suffix == ".ipa" or path.suffix == ".z3pkg":
        with zipfile.ZipFile(path) as archive:
            return GAME_BINARY, archive.read(GAME_BINARY)
    return path.name, path.read_bytes()


def load_report(path: Path) -> dict[str, object]:
    entry, data = read_source(path)
    report = binary_report(data)
    report.update(
        {
            "source": str(path),
            "entry": entry,
            "sha256": hashlib.sha256(data).hexdigest(),
            "size": len(data),
        }
    )
    return report


def format_hex(value: object) -> str:
    return f"0x{int(value):x}"


def report_text(report: dict[str, object]) -> str:
    lines = [
        f"source: {report['source']}",
        f"entry: {report['entry']}",
        f"sha256: {report['sha256']}",
        f"size: {report['size']}",
        f"format: {report['format']}",
        "architectures:",
    ]
    for architecture in report["architectures"]:
        lines.extend(
            [
                f"  - {architecture.get('name', 'thin')} subtype={architecture['cpu_subtype']} size={architecture.get('size', report['size'])}",
                f"    __text={format_hex(architecture['text']['vmaddr'])}+{format_hex(architecture['text']['size'])} fileoff={format_hex(architecture['text']['fileoff'])}",
                f"    encryption={architecture['encryption']}",
            ]
        )
    lines.extend(
        [
            "",
            "disassemble: /Library/Developer/CommandLineTools/usr/bin/llvm-objdump -d --triple=thumbv7-apple-ios",
            "guest addresses are the __TEXT,__text VM addresses; Thumb entry points carry bit 0 in runtime PCs",
        ]
    )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", nargs="?", default="ios-launcher/Zenonia3.z3pkg")
    parser.add_argument("--json", action="store_true", dest="as_json")
    args = parser.parse_args()
    report = load_report(Path(args.source))
    print(json.dumps(report, indent=2, sort_keys=True) if args.as_json else report_text(report))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
