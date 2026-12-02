from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import cast

from build_application_bundle import BUNDLE, BUNDLE_IDENTIFIER, EXECUTABLE_NAME, PRODUCT_NAME

INSTALLED_BUNDLE = Path("/Applications") / f"{PRODUCT_NAME}.app"
DATA_DIRECTORY = Path.home() / "Library" / "Application Support" / BUNDLE_IDENTIFIER
SETTINGS_FILE = DATA_DIRECTORY / "settings.json"
EVENT_LOG = DATA_DIRECTORY / "events.tsv"
RAYCAST_BUNDLE = Path("/Applications/Raycast.app")
RAYCAST_IDENTIFIER = "com.raycast.macos"
RAYCAST_PROCESS = "Raycast"
PRIMARY_HOTKEY = "cmd+space"
SECONDARY_HOTKEY = "alt+space"
WAIT_SECONDS = 10.0
PROGRAM_TIMEOUT_SECONDS = 120
POLL_INTERVAL_SECONDS = 0.25
EVENT_FIELD_COUNT_MIN = 3
REGISTRATION_EVENT = "hotkey_registration"
TARGETS = ("runecast", "raycast")
SPOTLIGHT_ADVICE = (
    "Turn off Cmd+Space for Spotlight in System Settings > Keyboard > Keyboard Shortcuts"
)
HELP_DESCRIPTION = (
    "Switch the Cmd+Space launcher between Raycast and Runecast. Each direction undoes the other."
)
HELP_EPILOG = f"""\
runecast:
  1. quit Raycast and remove its login item
  2. install the built {PRODUCT_NAME}.app into /Applications when a build exists
  3. set the Runecast hotkey to {PRIMARY_HOTKEY} and start Runecast at login
  4. restart Runecast and confirm that the hotkey is registered
raycast:
  1. set the Runecast hotkey back to {SECONDARY_HOTKEY}, stop Runecast at login, quit Runecast
  2. add the Raycast login item and open Raycast
settings file: {SETTINGS_FILE}
"""


def run_program(arguments: list[str]) -> subprocess.CompletedProcess[str]:
    assert arguments, "a program call has arguments"
    assert all(arguments), "no argument is empty"
    return subprocess.run(
        arguments, check=False, capture_output=True, text=True, timeout=PROGRAM_TIMEOUT_SECONDS
    )


def run_apple_script(source: str) -> subprocess.CompletedProcess[str]:
    assert source, "a script has source text"
    completed = run_program(["osascript", "-e", source])
    assert completed.returncode >= 0, "osascript exits normally"
    return completed


def report(line: str) -> None:
    assert line, "a report line has text"
    assert "\n" not in line, "a report line is one line"
    sys.stdout.write(f"{line}\n")
    sys.stdout.flush()


def application_running(name: str) -> bool:
    assert name, "a process has a name"
    completed = run_program(["pgrep", "-x", name])
    assert completed.returncode >= 0, "pgrep exits normally"
    return completed.returncode == 0


def wait_until_stopped(name: str) -> bool:
    assert name, "a process has a name"
    deadline = time.monotonic() + WAIT_SECONDS
    while application_running(name) and time.monotonic() < deadline:
        time.sleep(POLL_INTERVAL_SECONDS)
    stopped = not application_running(name)
    assert stopped or time.monotonic() >= deadline, "the wait ends at a stop or the deadline"
    return stopped


def quit_raycast() -> None:
    assert RAYCAST_IDENTIFIER, "Raycast has a bundle identifier"
    if application_running(RAYCAST_PROCESS):
        run_apple_script(f'tell application id "{RAYCAST_IDENTIFIER}" to quit')
        stopped = wait_until_stopped(RAYCAST_PROCESS)
        report("Raycast quit" if stopped else "Raycast is still running: quit it from its menu")
    else:
        report("Raycast is not running")
    removal = run_apple_script(
        'tell application "System Events"\n'
        f'if exists login item "{RAYCAST_PROCESS}" then '
        f'delete login item "{RAYCAST_PROCESS}"\n'
        "end tell"
    )
    assert removal.returncode >= 0, "the login item script exits normally"
    if removal.returncode == 0:
        report("Raycast no longer opens at login")
    else:
        report(f"cannot remove the Raycast login item: {removal.stderr.strip()}")


def restore_raycast() -> None:
    assert RAYCAST_BUNDLE.suffix == ".app", "Raycast is an application bundle"
    if not RAYCAST_BUNDLE.exists():
        report(f"{RAYCAST_BUNDLE} is not installed")
        return
    addition = run_apple_script(
        'tell application "System Events"\n'
        f'if not (exists login item "{RAYCAST_PROCESS}") then make login item at end '
        f'with properties {{path:"{RAYCAST_BUNDLE}", hidden:false}}\n'
        "end tell"
    )
    if addition.returncode == 0:
        report("Raycast opens at login")
    else:
        report(f"cannot add the Raycast login item: {addition.stderr.strip()}")
    opened = run_program(["open", str(RAYCAST_BUNDLE)])
    assert opened.returncode >= 0, "open exits normally"
    report("Raycast is open" if opened.returncode == 0 else "cannot open Raycast")


def stop_runecast() -> None:
    assert EXECUTABLE_NAME, "Runecast has a process name"
    if application_running(EXECUTABLE_NAME):
        run_apple_script(f'tell application id "{BUNDLE_IDENTIFIER}" to quit')
        if not wait_until_stopped(EXECUTABLE_NAME):
            run_program(["pkill", "-x", EXECUTABLE_NAME])
            wait_until_stopped(EXECUTABLE_NAME)
    assert not application_running(EXECUTABLE_NAME), "Runecast stops before the change"


def install_runecast() -> bool:
    assert INSTALLED_BUNDLE.parent == Path("/Applications"), "Runecast installs into /Applications"
    if not BUNDLE.exists():
        report(f"no build at {BUNDLE}: keeping {INSTALLED_BUNDLE}")
        return INSTALLED_BUNDLE.exists()
    staging = INSTALLED_BUNDLE.with_name(f".{PRODUCT_NAME}.app.installing")
    if staging.exists():
        shutil.rmtree(staging)
    copied = run_program(["ditto", str(BUNDLE), str(staging)])
    if copied.returncode != 0:
        report(f"cannot copy the build into /Applications: {copied.stderr.strip()}")
        return INSTALLED_BUNDLE.exists()
    if INSTALLED_BUNDLE.exists():
        shutil.rmtree(INSTALLED_BUNDLE)
    staging.rename(INSTALLED_BUNDLE)
    assert INSTALLED_BUNDLE.exists(), "the installed bundle exists after the copy"
    report(f"installed {INSTALLED_BUNDLE}")
    return True


def read_settings_document() -> dict[str, object]:
    assert SETTINGS_FILE.name == "settings.json", "Runecast reads settings.json"
    if not SETTINGS_FILE.exists():
        return {}
    loaded: object = json.loads(SETTINGS_FILE.read_text())
    if not isinstance(loaded, dict):
        return {}
    members = cast("dict[str, object]", loaded)
    document = {str(key): value for key, value in members.items()}
    assert len(document) == len(members), "each member keeps its key"
    return document


def write_settings(hotkey: str, *, starts_at_login: bool) -> None:
    assert hotkey in (PRIMARY_HOTKEY, SECONDARY_HOTKEY), "the hotkey is a known chord"
    document = read_settings_document()
    document["hotkey"] = hotkey
    document["start_at_login"] = starts_at_login
    DATA_DIRECTORY.mkdir(parents=True, exist_ok=True)
    SETTINGS_FILE.write_text(json.dumps(document, indent=2) + "\n")
    assert SETTINGS_FILE.exists(), "the settings file exists after the write"
    login = "starts" if starts_at_login else "does not start"
    report(f"Runecast hotkey is {hotkey}; Runecast {login} at login")


def event_lines() -> list[str]:
    assert EVENT_LOG.name == "events.tsv", "Runecast logs events to events.tsv"
    if not EVENT_LOG.exists():
        return []
    lines = EVENT_LOG.read_text(errors="replace").splitlines()
    assert all("\n" not in line for line in lines), "each event is one line"
    return lines


def registration_result(first_line: int) -> str | None:
    assert first_line >= 0, "the first new line has an index"
    for line in event_lines()[first_line:]:
        fields = line.split("\t")
        if len(fields) >= EVENT_FIELD_COUNT_MIN and fields[1] == REGISTRATION_EVENT:
            assert fields[2], "a registration event has details"
            return fields[2]
    return None


def start_runecast() -> bool:
    assert INSTALLED_BUNDLE.exists(), "Runecast is installed before it starts"
    first_line = len(event_lines())
    opened = run_program(["open", str(INSTALLED_BUNDLE)])
    if opened.returncode != 0:
        report(f"cannot open {INSTALLED_BUNDLE}: {opened.stderr.strip()}")
        return False
    deadline = time.monotonic() + WAIT_SECONDS
    result = registration_result(first_line)
    while result is None and time.monotonic() < deadline:
        time.sleep(POLL_INTERVAL_SECONDS)
        result = registration_result(first_line)
    if result is None:
        report("Runecast is open, but it logged no hotkey registration")
        return False
    if "status=registered" not in result:
        report(f"Runecast cannot take the hotkey ({result})")
        report(SPOTLIGHT_ADVICE)
        return False
    assert result.endswith("status=registered"), "the registration succeeded"
    report(f"Runecast is open on {PRIMARY_HOTKEY}")
    return True


def switch_to_runecast() -> int:
    assert PRIMARY_HOTKEY != SECONDARY_HOTKEY, "the two hotkeys differ"
    quit_raycast()
    stop_runecast()
    if not install_runecast():
        report(f"Runecast is not installed: build it or copy {PRODUCT_NAME}.app to /Applications")
        return 1
    write_settings(PRIMARY_HOTKEY, starts_at_login=True)
    started = start_runecast()
    assert INSTALLED_BUNDLE.exists(), "Runecast stays installed"
    return 0 if started else 1


def switch_to_raycast() -> int:
    assert SECONDARY_HOTKEY != PRIMARY_HOTKEY, "the two hotkeys differ"
    write_settings(SECONDARY_HOTKEY, starts_at_login=False)
    stop_runecast()
    report("Runecast quit")
    restore_raycast()
    assert not application_running(EXECUTABLE_NAME), "Runecast stays stopped"
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/switch_launcher.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("target", choices=TARGETS)
    arguments = parser.parse_args()
    target = str(arguments.target)
    assert target in TARGETS, "the target is known"
    status = switch_to_runecast() if target == "runecast" else switch_to_raycast()
    assert status in (0, 1), "the status is success or failure"
    return status


if __name__ == "__main__":
    sys.exit(main())
