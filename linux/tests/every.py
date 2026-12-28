#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run every test of the Linux part, and say which share of its lines ran.

    python3 tests/every.py 93.5

from the folder `linux`, on a test machine with `vkms` and `uinput`, as a
person who may use `sudo`. The number is the least share, in per cent; raise
it when more is tested, never lower it. `llvm-tools` of the Rust toolchain
count the lines; `LLVM_BIN` names another folder with these tools.
"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", HERE.parent / "target")) / "coverage"
# Each program writes its counts while it runs, so one that is killed counts too.
FLAGS = "-Cinstrument-coverage -Cllvm-args=-runtime-counter-relocation"


def out(*command, **more):
    """What a command prints. It must succeed."""
    return subprocess.run(command, check=True, text=True, stdout=subprocess.PIPE, cwd=HERE.parent, **more).stdout


def tools():
    """The folder of `llvm-cov` and `llvm-profdata`."""
    if "LLVM_BIN" in os.environ:
        return pathlib.Path(os.environ["LLVM_BIN"])
    host = next(line[6:] for line in out("rustc", "-vV").splitlines() if line.startswith("host: "))
    return pathlib.Path(out("rustc", "--print", "sysroot").strip()) / "lib/rustlib" / host / "bin"


def built(*command):
    """Build so that lines are counted, and return the programs made."""
    env = dict(os.environ, RUSTFLAGS=FLAGS, CARGO_TARGET_DIR=str(TARGET), LLVM_PROFILE_FILE=os.devnull)
    lines = out("cargo", *command, "--locked", "--message-format=json", env=env).splitlines()
    return [made["executable"] for made in map(json.loads, lines) if made.get("executable")]


def main():
    """Build, test, count."""
    floor = float(sys.argv[1])
    (program,), units = built("build"), built("test", "--no-run")
    with tempfile.TemporaryDirectory() as folder:
        os.chmod(folder, 0o777)  # the screen tests run as root
        counts = f"LLVM_PROFILE_FILE={folder}/%p%c.profraw"
        runs = [[unit, "-q"] for unit in units]
        runs += [["sudo", "env", counts, sys.executable, str(test), program] for test in sorted(HERE.glob("*_test.py"))]
        failed = []
        for run in runs:
            print("==", pathlib.Path(run[-2] if run[0] == "sudo" else run[0]).name, flush=True)
            if subprocess.run(["env", counts, *run], cwd=HERE).returncode:
                failed.append(run)
        subprocess.run(["sudo", "chmod", "-R", "a+r", folder], check=True)
        merged = f"{folder}/all.profdata"
        raw = map(str, pathlib.Path(folder).glob("*.profraw"))
        out(str(tools() / "llvm-profdata"), "merge", "-sparse", *raw, "-o", merged)
        objects = [word for unit in units for word in ("-object", unit)]
        report = [str(tools() / "llvm-cov"), "export", "-summary-only", program, *objects, f"-instr-profile={merged}"]
        (data,) = json.loads(out(*report, str(HERE.parent / "src")))["data"]
    for file in data["files"]:
        lines = file["summary"]["lines"]
        print(f"{lines['percent']:7.2f}%  {lines['count'] - lines['covered']:4} not run  {pathlib.Path(file['filename']).name}")
    lines = data["totals"]["lines"]
    print(f"[coverage] {lines['percent']:.2f}% of {lines['count']} lines, at least {floor}% needed")
    if failed or lines["percent"] < floor:
        sys.exit(f"{len(failed)} of {len(runs)} test programs failed")


if __name__ == "__main__":
    main()
