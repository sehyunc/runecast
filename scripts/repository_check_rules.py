from __future__ import annotations

import re
import tomllib
from dataclasses import dataclass
from typing import cast

RUNE_REPOSITORY_URL = "https://github.com/anomalyco/rune"
DEPENDENCY_TABLE_NAMES = ("dependencies", "dev-dependencies", "build-dependencies")
REVISION_PATTERN = r"[0-9a-f]{40}"
LOCK_SOURCE_PATTERN = r"git\+(?P<url>[^?#]+)(?:\?(?P<query>[^#]*))?#(?P<commit>[0-9a-f]+)"
TOOLCHAIN_CHANNEL_PATTERN = r"[0-9]+\.[0-9]+\.[0-9]+"
VERSION_PART_COUNT = 3
RAW_PREFIX_LENGTH_MAX = 2
CLIPPY_ARGUMENTS = (
    "cargo",
    "clippy",
    "--workspace",
    "--all-targets",
    "--locked",
    "--",
    "--deny",
    "warnings",
    "--deny",
    "clippy::pedantic",
    "--allow",
    "clippy::missing_errors_doc",
    "--allow",
    "clippy::missing_panics_doc",
)
FORMAT_ARGUMENTS = ("cargo", "fmt", "--all", "--check")
TEST_ARGUMENTS = ("cargo", "test", "--workspace", "--locked")
PROGRAM_STEPS = (("format", FORMAT_ARGUMENTS), ("lint", CLIPPY_ARGUMENTS), ("test", TEST_ARGUMENTS))
SOURCE_STEPS = ("rust-toolchain", "rune-pins", "rust-comments", "python-syntax")
STEP_NAMES = (*SOURCE_STEPS, *(name for name, _ in PROGRAM_STEPS))


@dataclass(frozen=True)
class RunePin:
    location: str
    revision: str | None


def normalized_url(url: str) -> str:
    assert url, "a URL has text"
    normalized = url.strip().removesuffix("/").removesuffix(".git").lower()
    assert normalized, "a normalized URL has text"
    return normalized


def is_rune_url(url: object) -> bool:
    assert RUNE_REPOSITORY_URL.startswith("https://"), "the Rune URL is absolute"
    if not isinstance(url, str) or not url.strip():
        return False
    matches = normalized_url(url) == normalized_url(RUNE_REPOSITORY_URL)
    assert url.strip(), "a compared URL has text"
    return matches


def entry_pin(location: str, entry: object) -> RunePin | None:
    assert location, "a pin has a location"
    if not isinstance(entry, dict):
        return None
    table = cast("dict[str, object]", entry)
    if not is_rune_url(table.get("git")):
        return None
    revision = table.get("rev")
    pin = RunePin(location, revision if isinstance(revision, str) else None)
    assert pin.location == location, "the pin keeps its location"
    return pin


def table_pins(location: str, table: object) -> list[RunePin]:
    assert location, "a table has a location"
    if not isinstance(table, dict):
        return []
    entries = cast("dict[str, object]", table)
    pins = [
        pin
        for name, entry in sorted(entries.items())
        if (pin := entry_pin(f"{location}.{name}", entry)) is not None
    ]
    assert len(pins) <= len(entries), "each entry gives at most one pin"
    return pins


def dependency_pins(location: str, owner: object) -> list[RunePin]:
    assert location, "an owner has a location"
    if not isinstance(owner, dict):
        return []
    tables = cast("dict[str, object]", owner)
    pins: list[RunePin] = []
    for name in DEPENDENCY_TABLE_NAMES:
        pins += table_pins(f"{location}[{name}]", tables.get(name))
    assert all(pin.location.startswith(location) for pin in pins), "pins name their owner"
    return pins


def patch_pins(location: str, patches: object) -> list[RunePin]:
    assert location, "a patch table has a location"
    if not isinstance(patches, dict):
        return []
    registries = cast("dict[str, object]", patches)
    pins: list[RunePin] = []
    for registry, table in sorted(registries.items()):
        prefix = f"{location}[patch.{registry}]"
        pins += table_pins(prefix, table)
        if is_rune_url(registry) and isinstance(table, dict):
            entries = cast("dict[str, object]", table)
            found = {pin.location for pin in pins}
            pins += [
                RunePin(f"{prefix}.{name}", None)
                for name in sorted(entries)
                if f"{prefix}.{name}" not in found
            ]
    assert all(pin.location.startswith(location) for pin in pins), "pins name their file"
    return pins


def manifest_pins(path: str, text: str) -> list[RunePin]:
    assert path, "a manifest has a path"
    manifest = tomllib.loads(text)
    pins = dependency_pins(path, manifest)
    pins += dependency_pins(f"{path}[workspace]", manifest.get("workspace"))
    targets = manifest.get("target")
    if isinstance(targets, dict):
        for name, target in sorted(cast("dict[str, object]", targets).items()):
            pins += dependency_pins(f"{path}[target.{name}]", target)
    pins += patch_pins(path, manifest.get("patch"))
    assert all(pin.location.startswith(path) for pin in pins), "pins name their manifest"
    return pins


def lock_pins(path: str, text: str) -> list[RunePin]:
    assert path, "a lock file has a path"
    lock = tomllib.loads(text)
    packages = cast("list[dict[str, object]]", lock.get("package", []))
    pins: list[RunePin] = []
    for package in packages:
        match = re.fullmatch(LOCK_SOURCE_PATTERN, str(package.get("source", "")))
        if match is None or not is_rune_url(match.group("url")):
            continue
        location = f"{path} package {package.get('name')} {package.get('version')}"
        query = dict(
            item.split("=", 1) for item in (match.group("query") or "").split("&") if "=" in item
        )
        pins.append(RunePin(f"{location} rev", query.get("rev")))
        pins.append(RunePin(f"{location} commit", match.group("commit")))
    assert len(pins) % 2 == 0, "each locked package gives a rev and a commit"
    return pins


def rune_pin_problems(pins: list[RunePin]) -> list[str]:
    assert all(pin.location for pin in pins), "each pin has a location"
    if not pins:
        return [f"no git dependency on {RUNE_REPOSITORY_URL} was found"]
    problems = [
        f"{pin.location} has no rev; pin {RUNE_REPOSITORY_URL} to a full commit"
        for pin in pins
        if pin.revision is None or re.fullmatch(REVISION_PATTERN, pin.revision) is None
    ]
    revisions = sorted({pin.revision for pin in pins if pin.revision is not None})
    if len(revisions) > 1:
        problems += [f"{pin.location} uses rev {pin.revision}" for pin in pins]
        problems.append(f"the Rune pins name {len(revisions)} revisions; use one")
    assert len(problems) <= 2 * len(pins) + 1, "the problem count is bounded"
    return problems


def toolchain_channel(text: str) -> str:
    assert text, "a toolchain file has text"
    toolchain = cast("dict[str, object]", tomllib.loads(text).get("toolchain", {}))
    channel = str(toolchain.get("channel", ""))
    if re.fullmatch(TOOLCHAIN_CHANNEL_PATTERN, channel) is None:
        message = f"the toolchain channel {channel!r} is not an exact version such as 1.98.1"
        raise ValueError(message)
    assert len(channel.split(".")) == VERSION_PART_COUNT, "an exact version has three parts"
    return channel


def toolchain_problems(channel: str, compiler_version: str) -> list[str]:
    assert channel, "a channel has text"
    words = compiler_version.split()
    active = words[1] if len(words) > 1 else compiler_version.strip()
    problems = (
        []
        if active == channel
        else [f"rustc {active} is active, but rust-toolchain.toml pins {channel}"]
    )
    assert len(problems) <= 1, "one comparison gives at most one problem"
    return problems


def quoted_end(text: str, start: int, quote: str) -> int:
    assert text[start] == quote, "a quoted literal starts with its quote"
    index = start + 1
    while index < len(text):
        if text[index] == "\\":
            index += 2
        elif text[index] == quote:
            return index + 1
        else:
            index += 1
    assert index >= len(text), "an open literal runs to the end"
    return len(text)


def raw_string_end(text: str, start: int) -> int | None:
    assert text[start] == "r", "a raw string starts with r"
    match = re.compile(r'r(#*)"').match(text, start)
    if match is None:
        return None
    closing = '"' + match.group(1)
    found = text.find(closing, match.end())
    end = len(text) if found < 0 else found + len(closing)
    assert end > start, "a raw string has length"
    return end


def character_end(text: str, start: int) -> int:
    assert text[start] == "'", "a character literal starts with a quote"
    if text[start + 1 : start + 2] == "\\":
        found = text.find("'", start + 3)
        return len(text) if found < 0 else found + 1
    if text[start + 2 : start + 3] == "'":
        return start + 3
    assert start + 1 <= len(text), "a lifetime has a name"
    return start + 1


def block_comment_end(text: str, start: int) -> int:
    assert text.startswith("/*", start), "a block comment starts with /*"
    depth = 0
    index = start
    while index < len(text):
        if text.startswith("/*", index):
            depth += 1
            index += 2
        elif text.startswith("*/", index):
            depth -= 1
            index += 2
            if depth == 0:
                return index
        else:
            index += 1
    assert depth > 0, "an open block comment runs to the end"
    return len(text)


def starts_raw_string(text: str, index: int) -> bool:
    assert 0 <= index < len(text), "the index is inside the text"
    if text[index] != "r":
        return False
    head = text[max(0, index - RAW_PREFIX_LENGTH_MAX) : index]
    prefix_free = not head or not (head[-1].isalnum() or head[-1] == "_")
    byte_prefix = head[-1:] in ("b", "c") and not (head[:1].isalnum() or head[:1] == "_")
    assert len(head) <= RAW_PREFIX_LENGTH_MAX, "the prefix check reads at most two characters"
    return prefix_free or byte_prefix


def rust_comment_lines(text: str) -> list[int]:
    assert text.count("\n") <= len(text), "the text has lines"
    lines: list[int] = []
    index = 0
    while index < len(text):
        character = text[index]
        if text.startswith("//", index):
            lines.append(text.count("\n", 0, index) + 1)
            found = text.find("\n", index)
            index = len(text) if found < 0 else found
        elif text.startswith("/*", index):
            lines.append(text.count("\n", 0, index) + 1)
            index = block_comment_end(text, index)
        elif starts_raw_string(text, index) and (end := raw_string_end(text, index)) is not None:
            index = end
        elif character == '"':
            index = quoted_end(text, index, '"')
        elif character == "'":
            index = character_end(text, index)
        else:
            index += 1
    assert all(line >= 1 for line in lines), "line numbers start at 1"
    return lines
