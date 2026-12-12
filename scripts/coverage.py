"""Measure production Rust line coverage with the active toolchain's LLVM tools."""

import json
import os
from pathlib import Path
import subprocess
import tempfile


def measure(directory):
    host = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    tools = Path(sysroot) / "lib" / "rustlib" / host / "bin"
    os.environ["PATH"] = str(tools) + os.pathsep + os.environ["PATH"]
    os.environ["LLVM_PROFILE_FILE"] = str(directory / "%m-%p.profraw")
    os.environ["RUSTFLAGS"] = "-C instrument-coverage"
    tests = subprocess.run(
        ["cargo", "test", "--workspace", "--locked", "--tests", "--message-format=json"],
        text=True, stdout=subprocess.PIPE,
    )
    if tests.returncode:
        print(tests.stdout)
        tests.check_returncode()

    # Include real CLI and stdio server executables exercised by child processes.
    objects = set()
    for line in tests.stdout.splitlines():
        if line.startswith("{"):
            event = json.loads(line)
            if event.get("executable"):
                objects.add(event["executable"])
    profile = directory / "coverage.profdata"
    subprocess.run(["llvm-profdata", "merge", "-sparse", *directory.glob("*.profraw"),
                    "-o", profile], check=True)
    args = [f"-instr-profile={profile}",
            r"-ignore-filename-regex=/.cargo/|/rustc/|/target/|/tests/|/tests\.rs$"]
    for path in sorted(objects):
        args.extend(["-object", path])
    subprocess.run(["llvm-cov", "report", *args], check=True)
    summary = subprocess.check_output(["llvm-cov", "export", "-summary-only", *args])
    lines = json.loads(summary)["data"][0]["totals"]["lines"]
    if not lines["count"] or lines["percent"] < 60:
        raise SystemExit("Production line coverage must reach 60%")


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parents[1])
    Path("target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=Path("target").resolve()) as tmp:
        measure(Path(tmp))
