from __future__ import annotations

import argparse
import functools
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast

from repository_check_rules import (
    PROGRAM_STEPS,
    STEP_NAMES,
    lock_pins,
    manifest_pins,
    rune_pin_problems,
    rust_comment_lines,
    toolchain_channel,
    toolchain_problems,
)

DEFAULT_ROOT = Path(__file__).resolve().parents[1]
SKIPPED_DIRECTORIES = (".git", "target", ".build", "__pycache__")
PYTHON_DIRECTORIES = ("scripts", "data_generation")
FILE_COUNT_MAX = 4096
PROGRAM_TIMEOUT_SECONDS = 3600
VERSION_TIMEOUT_SECONDS = 60
HELP_DESCRIPTION = "Run every check of the Runecast repository. CI runs the same command."
HELP_EPILOG = f"""\
steps, in order:
  rust-toolchain  the active rustc is the exact version that rust-toolchain.toml pins
  rune-pins       every git dependency on Rune and every [patch] entry for it in a
                  Cargo.toml, and every Rune package in Cargo.lock, use the same rev
  rust-comments   no comments and no doc comments in Rust source
  python-syntax   every Python file in {" and ".join(PYTHON_DIRECTORIES)}/ compiles
  format          {" ".join(PROGRAM_STEPS[0][1])}
  lint            {" ".join(PROGRAM_STEPS[1][1])}
  test            {" ".join(PROGRAM_STEPS[2][1])}
It prints PASS or FAIL for each step and exits with status 1 when a step fails.
"""


def source_files(root: Path, suffix: str) -> list[Path]:
    assert root.is_dir(), "the repository root exists"
    found = [
        path
        for path in sorted(root.rglob(f"*{suffix}"))[:FILE_COUNT_MAX]
        if path.is_file()
        and not any(part in SKIPPED_DIRECTORIES for part in path.relative_to(root).parts)
    ]
    assert all(path.suffix == suffix for path in found), "each file has the suffix"
    return found


def rust_toolchain_problems(root: Path) -> list[str]:
    toolchain = root / "rust-toolchain.toml"
    assert root.is_dir(), "the repository root exists"
    if not toolchain.is_file():
        return ["rust-toolchain.toml is missing"]
    channel = toolchain_channel(toolchain.read_text())
    completed = subprocess.run(
        ["rustc", "--version"],
        check=False,
        capture_output=True,
        text=True,
        cwd=root,
        timeout=VERSION_TIMEOUT_SECONDS,
    )
    if completed.returncode != 0:
        return [f"rustc --version exited with status {completed.returncode}"]
    problems = toolchain_problems(channel, completed.stdout)
    assert len(problems) <= 1, "one toolchain gives at most one problem"
    return problems


def rune_problems(root: Path) -> list[str]:
    manifests = [root / "Cargo.toml", *sorted(root.glob("*/Cargo.toml"))]
    pins = [
        pin
        for manifest in manifests
        if manifest.is_file()
        for pin in manifest_pins(manifest.relative_to(root).as_posix(), manifest.read_text())
    ]
    lock = root / "Cargo.lock"
    if lock.is_file():
        pins += lock_pins("Cargo.lock", lock.read_text())
    problems = rune_pin_problems(pins)
    assert all(pin.location for pin in pins), "each pin names its file"
    assert all(problems), "each problem has text"
    return problems


def comment_problems(root: Path) -> list[str]:
    problems: list[str] = []
    files = source_files(root, ".rs")
    for path in files:
        relative = path.relative_to(root).as_posix()
        lines = rust_comment_lines(path.read_text())
        problems += [f"{relative}:{line}: a comment; explain with names" for line in lines]
    assert files, "the repository holds Rust source"
    assert all(problems), "each problem has text"
    return problems


def python_problems(root: Path) -> list[str]:
    problems: list[str] = []
    assert root.is_dir(), "the repository root exists"
    for directory in PYTHON_DIRECTORIES:
        if not (root / directory).is_dir():
            continue
        for path in source_files(root / directory, ".py"):
            try:
                compile(path.read_text(), str(path), "exec", dont_inherit=True)
            except SyntaxError as error:
                problems.append(f"{path.relative_to(root).as_posix()}:{error.lineno}: {error.msg}")
    assert all(problems), "each problem has text"
    return problems


def program_problems(root: Path, arguments: tuple[str, ...]) -> list[str]:
    assert arguments, "a program step has arguments"
    assert root.is_dir(), "the repository root exists"
    try:
        completed = subprocess.run(
            list(arguments), check=False, cwd=root, timeout=PROGRAM_TIMEOUT_SECONDS
        )
    except subprocess.TimeoutExpired:
        return [f"`{' '.join(arguments)}` ran longer than {PROGRAM_TIMEOUT_SECONDS} seconds"]
    if completed.returncode != 0:
        return [f"`{' '.join(arguments)}` exited with status {completed.returncode}"]
    return []


def step_checks() -> dict[str, Callable[[Path], list[str]]]:
    checks: dict[str, Callable[[Path], list[str]]] = {
        "rust-toolchain": rust_toolchain_problems,
        "rune-pins": rune_problems,
        "rust-comments": comment_problems,
        "python-syntax": python_problems,
    }
    for name, arguments in PROGRAM_STEPS:
        checks[name] = functools.partial(program_problems, arguments=arguments)
    assert tuple(checks) == STEP_NAMES, "every step has one check, in order"
    assert all(callable(check) for check in checks.values()), "each check runs"
    return checks


def run_steps(root: Path, names: list[str]) -> int:
    assert names, "at least one step runs"
    checks = step_checks()
    failed: list[str] = []
    for name in names:
        sys.stdout.write(f"step {name}\n")
        sys.stdout.flush()
        problems = checks[name](root)
        sys.stdout.write("".join(f"  {problem}\n" for problem in problems))
        sys.stdout.write(f"{'FAIL' if problems else 'PASS'} {name}\n")
        sys.stdout.flush()
        if problems:
            failed.append(name)
    verdict = "FAIL" if failed else "PASS"
    sys.stdout.write(f"{verdict}: {len(names)} steps, {len(failed)} failed {failed}\n")
    assert len(failed) <= len(names), "a step fails at most once"
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/check_repository.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--step",
        action="append",
        choices=STEP_NAMES,
        help="run only this step; repeat the option for more steps (default: every step)",
    )
    parser.add_argument(
        "--root", type=Path, default=DEFAULT_ROOT, help="repository root (default: ..)"
    )
    arguments = parser.parse_args()
    root = cast("Path", arguments.root).resolve()
    names = cast("list[str] | None", arguments.step) or list(STEP_NAMES)
    assert root.is_absolute(), "the root is absolute"
    assert set(names) <= set(STEP_NAMES), "each step is known"
    try:
        return run_steps(root, names)
    except (OSError, ValueError, UnicodeDecodeError) as error:
        sys.stderr.write(f"check failed: {error}\n")
        return 1


if __name__ == "__main__":
    sys.exit(main())
