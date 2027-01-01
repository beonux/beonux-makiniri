#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run every test of the Linux part, and say which share of its lines ran.

    python3 tests/every.py 97.8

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


def ran(report):
    """How often each line of each file ran, from the text that llvm-cov writes."""
    files = {}
    for line in report.splitlines():
        what, _, rest = line.partition(":")
        if what == "SF":
            lines = files.setdefault(pathlib.Path(rest).name, {})
        elif what == "DA":
            number, times = map(int, rest.split(",")[:2])
            lines[number] = lines.get(number, 0) + times
    return files


def spans(numbers):
    """Line numbers as a person writes them: 3, 7-9."""
    found = []
    for number in sorted(numbers):
        if found and found[-1][1] == number - 1:
            found[-1][1] = number
        else:
            found.append([number, number])
    return ", ".join(str(a) if a == b else f"{a}-{b}" for a, b in found)


def run_suite(folder, program, units):
    """Run unit and screen tests, returning failed commands and parsed coverage."""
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
    report = [str(tools() / "llvm-cov"), "export", "-format=lcov", program, *objects, f"-instr-profile={merged}"]
    return failed, len(runs), ran(out(*report, str(HERE.parent / "src")))


def report_coverage(files, floor):
    """Print per-file coverage and return the overall covered percentage."""
    for name, lines in files.items():
        missed = [line for line, times in lines.items() if not times]
        print(f"{100 - 100 * len(missed) / len(lines):7.2f}%  {name}  not run: {spans(missed) or 'none'}")
    every = [times for lines in files.values() for times in lines.values()]
    share = 100 * sum(map(bool, every)) / len(every)
    print(f"[coverage] {share:.2f}% of {len(every)} lines, at least {floor}% needed")
    return share


def main():
    """Build, test, count."""
    floor = float(sys.argv[1])
    (program,), units = built("build"), built("test", "--no-run")
    with tempfile.TemporaryDirectory() as folder:
        os.chmod(folder, 0o777)  # the screen tests run as root
        failed, total, files = run_suite(folder, program, units)
    share = report_coverage(files, floor)
    if failed or share < floor:
        sys.exit(f"{len(failed)} of {total} test programs failed")


if __name__ == "__main__":
    main()
