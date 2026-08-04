#!/usr/bin/env python3
"""Inspect or safely clone a Zenonia 3 option.sav with a chosen quality mode."""

from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import sys


EXPECTED_SIZE = 712
EXPECTED_PREFIX = bytes((0x02, 0x03, 0x0A))
MODE_OFFSET = 3
MODES = {"low": 0, "medium": 1, "high": 2}


def describe(data: bytes) -> str:
    value = data[MODE_OFFSET]
    name = next((name for name, number in MODES.items() if number == value), "unknown")
    digest = hashlib.sha256(data).hexdigest()
    return f"mode={name} value={value} size={len(data)} sha256={digest}"


def validate(data: bytes) -> None:
    if len(data) != EXPECTED_SIZE:
        raise ValueError(f"expected {EXPECTED_SIZE} bytes, got {len(data)}")
    if data[: len(EXPECTED_PREFIX)] != EXPECTED_PREFIX:
        actual = data[: len(EXPECTED_PREFIX)].hex(" ")
        raise ValueError(
            f"unexpected option.sav prefix {actual}; refusing to modify an unknown format"
        )
    if data[MODE_OFFSET] not in MODES.values():
        raise ValueError(
            f"unexpected quality value {data[MODE_OFFSET]} at offset 0x{MODE_OFFSET:x}"
        )


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Inspect Zenonia 3 option.sav, or write a validated copy with byte 0x03 "
            "set to low (0), medium (1), or high (2)."
        )
    )
    parser.add_argument("input", type=Path)
    parser.add_argument("--mode", choices=MODES)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()

    try:
        source = args.input.read_bytes()
        validate(source)
    except (OSError, ValueError) as error:
        parser.error(str(error))

    print(f"input:  {args.input}: {describe(source)}")
    if args.mode is None:
        if args.output is not None:
            parser.error("--output requires --mode")
        return 0
    if args.output is None:
        parser.error("--mode requires --output")
    if args.output.exists():
        parser.error(f"output already exists: {args.output}")

    result = bytearray(source)
    result[MODE_OFFSET] = MODES[args.mode]
    changed_offsets = [
        index for index, (before, after) in enumerate(zip(source, result)) if before != after
    ]
    if changed_offsets not in ([], [MODE_OFFSET]):
        raise AssertionError(f"unexpected changed offsets: {changed_offsets}")

    try:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_bytes(result)
    except OSError as error:
        parser.error(str(error))
    print(f"output: {args.output}: {describe(result)}")
    print(
        "changed offsets: "
        + ("none" if not changed_offsets else ", ".join(hex(x) for x in changed_offsets))
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
