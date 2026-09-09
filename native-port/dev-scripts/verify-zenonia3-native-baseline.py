#!/usr/bin/env python3

import hashlib
import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]
PAYLOAD_DEFAULT = REPO_ROOT / "build/evidence/guest-package/Payload/zenonia3.app"
EVIDENCE_DIR = REPO_ROOT / "native-port/diagnostics/re"
BASELINE_DIR = REPO_ROOT / "native-port/diagnostics/baseline"
XCODE_PROJECT = REPO_ROOT / "build/native/device-signing/Zenonia3NativeDevice.xcodeproj"
EXPECTED_TESTS = 114
EXPECTED_FILES = 1739
EXPECTED_EXTENSIONS = {
    "(none)": 3,
    "caf": 17,
    "crc": 1,
    "dlg": 1,
    "ft2": 5,
    "gif": 1,
    "html": 5,
    "mp3": 59,
    "mpl": 214,
    "nib": 2,
    "plist": 2,
    "png": 193,
    "ptc": 56,
    "pza": 4,
    "pzd": 108,
    "pzf": 19,
    "pzx": 338,
    "sql": 1,
    "txt": 2,
    "zt1": 708,
}
REQUIRED_EVIDENCE = ("binary.sha256", "z3-armv7.nm", "z3-armv7.asm")


def run(cmd, cwd=None, env=None, timeout=600):
    merged_env = os.environ.copy()
    if env:
        merged_env.update(env)
    result = subprocess.run(
        cmd,
        cwd=cwd,
        env=merged_env,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=timeout,
        check=False,
    )
    return result.returncode, result.stdout


def version(cmd):
    code, output = run(cmd)
    return output.strip().splitlines()[0] if code == 0 and output.strip() else None


def extension_counts(root):
    counts = {}
    symlinks = 0
    for path in root.rglob("*"):
        if path.is_symlink():
            symlinks += 1
            continue
        if not path.is_file():
            continue
        suffix = path.suffix.lower().lstrip(".")
        key = suffix if suffix else "(none)"
        counts[key] = counts.get(key, 0) + 1
    return counts, symlinks


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def main():
    payload_override = None
    if len(sys.argv) > 1:
        if sys.argv[1] == "--payload":
            if len(sys.argv) != 3:
                print("usage: verify-zenonia3-native-baseline.py [--payload PATH]", file=sys.stderr)
                return 2
            payload_override = Path(sys.argv[2])
        else:
            print("usage: verify-zenonia3-native-baseline.py [--payload PATH]", file=sys.stderr)
            return 2
    payload_default = payload_override or PAYLOAD_DEFAULT

    parser_errors = []
    observations = {}

    if not payload_default.is_dir():
        parser_errors.append(f"missing payload: {payload_default}")
    observations["payload"] = str(payload_default)

    binary = payload_default / "zenonia3"
    if binary.is_file():
        actual_hash = sha256(binary)
        observations["binary"] = {
            "path": str(binary),
            "sha256": actual_hash,
            "size": binary.stat().st_size,
        }
    else:
        actual_hash = None
        parser_errors.append("missing recovered binary: zenonia3")

    hash_file = EVIDENCE_DIR / "binary.sha256"
    recorded_hash = None
    if hash_file.is_file():
        first_line = hash_file.read_text(errors="replace").splitlines()[0]
        parts = first_line.split()
        if len(parts) >= 1:
            recorded_hash = parts[0]
    observations["binary_hash_file"] = str(hash_file)
    observations["binary_hash_recorded"] = recorded_hash
    if recorded_hash is None:
        parser_errors.append("binary hash evidence is missing or malformed")
    elif actual_hash is not None and actual_hash != recorded_hash:
        parser_errors.append(
            f"binary hash mismatch: actual={actual_hash} recorded={recorded_hash}"
        )

    evidence = {}
    for name in REQUIRED_EVIDENCE:
        path = EVIDENCE_DIR / name
        if path.is_file():
            evidence[name] = {
                "path": str(path),
                "size": path.stat().st_size,
                "sha256": sha256(path),
            }
        else:
            evidence[name] = {"path": str(path), "size": None, "sha256": None}
            parser_errors.append(f"missing required evidence: {name}")
    observations["evidence"] = evidence

    counts, symlinks = (
        extension_counts(payload_default) if payload_default.is_dir() else ({}, 0)
    )
    observations["asset_count"] = {
        "files": sum(counts.values()),
        "symlinks": symlinks,
        "extensions": dict(sorted(counts.items())),
    }
    if symlinks != 1:
        parser_errors.append(
            f"payload symlink count mismatch: actual={symlinks} expected=1"
        )
    if counts:
        if sum(counts.values()) != EXPECTED_FILES:
            parser_errors.append(
                f"asset file count mismatch: actual={sum(counts.values())} expected={EXPECTED_FILES}"
            )
        for extension, expected in EXPECTED_EXTENSIONS.items():
            actual = counts.get(extension, 0)
            if actual != expected:
                parser_errors.append(
                    f"asset extension count mismatch: {extension} actual={actual} expected={expected}"
                )

    git_status_code, git_status = run(
        ["git", "status", "--porcelain=v1"], cwd=REPO_ROOT
    )
    git_branch_code, git_branch = run(
        ["git", "rev-parse", "--abbrev-ref", "HEAD"], cwd=REPO_ROOT
    )
    git_head_code, git_head = run(
        ["git", "rev-parse", "--short", "HEAD"], cwd=REPO_ROOT
    )
    if git_status_code != 0:
        parser_errors.append("git status failed")
    observations["git"] = {
        "status": git_status,
        "branch": git_branch.strip() if git_branch_code == 0 else None,
        "head": git_head.strip() if git_head_code == 0 else None,
    }

    rustc = version(["rustc", "--version"])
    cargo = version(["cargo", "--version"])
    observations["tools"] = {"rustc": rustc, "cargo": cargo}
    if rustc is None or cargo is None:
        parser_errors.append("rust toolchain unavailable")

    developer_dir = os.environ.get(
        "DEVELOPER_DIR", "/Applications/Xcode-beta.app/Contents/Developer"
    )
    xcodebuild = Path(developer_dir) / "usr/bin/xcodebuild"
    if xcodebuild.is_file():
        xcode_version = version([str(xcodebuild), "-version"])
        xcode_list_code, xcode_list = run(
            [str(xcodebuild), "-list", "-project", str(XCODE_PROJECT)],
            env={"DEVELOPER_DIR": developer_dir},
        )
        observations["xcode"] = {
            "developer_dir": developer_dir,
            "version": xcode_version,
            "project": str(XCODE_PROJECT),
            "list_output": xcode_list,
        }
        if xcode_list_code != 0:
            parser_errors.append("could not list native Xcode project")
        else:
            if "Targets:" not in xcode_list or "Zenonia3Native" not in xcode_list:
                parser_errors.append("native Xcode target Zenonia3Native missing")
            if "Schemes:" not in xcode_list or "Zenonia3Native" not in xcode_list:
                parser_errors.append("native Xcode scheme Zenonia3Native missing")
    else:
        observations["xcode"] = {
            "developer_dir": developer_dir,
            "version": None,
            "project": str(XCODE_PROJECT),
            "list_output": "",
        }
        parser_errors.append("xcodebuild unavailable under DEVELOPER_DIR")

    xcodegen = version(["xcodegen", "version"])
    observations["tools"]["xcodegen"] = xcodegen
    if xcodegen is None:
        parser_errors.append("xcodegen unavailable")

    test_code, test_output = run(
        ["cargo", "test", "-p", "zenonia3_native_core", "--quiet"],
        cwd=REPO_ROOT,
        env={"DEVELOPER_DIR": developer_dir},
    )
    passed = 0
    failed = 0
    bins = 0
    for line in test_output.splitlines():
        match = re.match(
            r"^test result: (ok|FAILED)\.\s+(\d+) passed;\s+(\d+) failed;",
            line.strip(),
        )
        if match:
            bins += 1
            passed += int(match.group(2))
            failed += int(match.group(3))
    observations["tests"] = {
        "command": "cargo test -p zenonia3_native_core --quiet",
        "exit_code": test_code,
        "binaries": bins,
        "passed": passed,
        "failed": failed,
        "expected": EXPECTED_TESTS,
    }
    if test_code != 0:
        parser_errors.append(f"native-core tests failed with exit code {test_code}")
    if failed != 0:
        parser_errors.append(f"native-core test failures: {failed}")
    if passed != EXPECTED_TESTS:
        parser_errors.append(
            f"native-core test count mismatch: actual={passed} expected={EXPECTED_TESTS}"
        )

    report = {
        "schema_version": 1,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "task": "Z3-00",
        "status": "pass" if not parser_errors else "fail",
        "errors": parser_errors,
        "observations": observations,
    }

    BASELINE_DIR.mkdir(parents=True, exist_ok=True)
    output_path = BASELINE_DIR / "baseline.json"
    output_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    sys.stdout.write(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return 0 if not parser_errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
