from __future__ import annotations

import argparse
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import cast

PACKAGE_DIRECTORY = Path(__file__).resolve().parents[1] / "rune_launcher"
REPOSITORY_DIRECTORY = PACKAGE_DIRECTORY.parent
BUILD_DIRECTORY = REPOSITORY_DIRECTORY / ".build"
MANIFEST = PACKAGE_DIRECTORY / "Cargo.toml"
SIGNING_CONFIGURATION = REPOSITORY_DIRECTORY / "code_signing.toml"
CRATE_EXECUTABLE_NAME = "rune_launcher"
PRODUCT_NAME = "Runecast"
EXECUTABLE_NAME = "runecast"
BUNDLE_IDENTIFIER = "dev.runecast.app"
MINIMUM_SYSTEM_VERSION = "13.0"
TARGET_TRIPLE = "aarch64-apple-darwin"
BUNDLE = BUILD_DIRECTORY / "application" / f"{PRODUCT_NAME}.app"
ENTITLEMENTS = BUILD_DIRECTORY / "signing" / "runecast.entitlements"
INFORMATION_PROPERTY_LIST = PACKAGE_DIRECTORY / "Info.plist"
AD_HOC_IDENTITY = "-"
IDENTITY_KEYS = ("identity", "distribution_identity")
IDENTITY_ENVIRONMENT_VARIABLES = {
    "identity": "RUNECAST_SIGNING_IDENTITY",
    "distribution_identity": "RUNECAST_DISTRIBUTION_IDENTITY",
}
APPLE_EVENTS_USAGE = (
    "Runecast asks Finder to show the Info window of an application that you choose, and "
    "asks System Events to remove or restore the Raycast login item when you switch "
    "launchers."
)
SIGNING_CHOICES = ("development", "distribution", "ad-hoc")
HELP_DESCRIPTION = "Build Runecast as an arm64 release bundle and sign it."
HELP_EPILOG = f"""\
steps:
  1. rustup target add {TARGET_TRIPLE} when that target is not installed
  2. cargo build --release --target {TARGET_TRIPLE} (MACOSX_DEPLOYMENT_TARGET=
     {MINIMUM_SYSTEM_VERSION}; RUNECAST_BUILD_NUMBER is the commit count); the bundle has
     no x86_64 slice: macOS 28 drops Intel Macs and Rosetta, and an x86_64 slice that
     runs under Rosetta makes macOS show an App Update Required alert
  3. copy the executable (renamed {EXECUTABLE_NAME}) into the bundle
  4. write Info.plist: CFBundleShortVersionString is the version of Cargo.toml,
     CFBundleVersion is `git rev-list --count HEAD`, LSMinimumSystemVersion is
     {MINIMUM_SYSTEM_VERSION} (the Metal floor of Rune and the floor of SMAppService)
  5. codesign --force --options runtime with the Apple Events entitlement, then
     codesign --verify --strict, and print the designated requirement

signing (--signing):
  development   the environment variable RUNECAST_SIGNING_IDENTITY, else the key identity
                of code_signing.toml (an Apple Development identity); ad hoc when
                neither gives one, so a build with no configuration needs no certificate
  distribution  the environment variable RUNECAST_DISTRIBUTION_IDENTITY, else the key
                distribution_identity (Developer ID Application), with a secure timestamp;
                scripts/build_beta_disk_image.py uses it and notarizes
  ad-hoc        codesign --sign - (the designated requirement is the code hash, so
                macOS asks for Accessibility again after each new build)
signing configuration: code_signing.toml is a local file; keep it out of a public
  repository. Each identity is the SHA-1 hash or the full name of a certificate in the login
  keychain, from `security find-identity -v -p codesigning`:
    identity = "Apple Development: NAME (TEAM)"
    distribution_identity = "Developer ID Application: NAME (TEAM)"
    notary_profile = "runecast-notary"
It prints the bundle path on the last line. It never starts the launcher.
"""


def run_program(arguments: list[str], environment: dict[str, str] | None = None) -> str:
    assert arguments, "a program call has arguments"
    assert all(argument for argument in arguments), "no argument is empty"
    completed = subprocess.run(
        arguments, check=False, capture_output=True, text=True, env=environment
    )
    if completed.returncode != 0:
        command = " ".join(arguments)
        message = f"`{command}` exited with status {completed.returncode}: {completed.stderr}"
        raise RuntimeError(message)
    return completed.stdout + completed.stderr


def signing_configuration() -> dict[str, object]:
    if not SIGNING_CONFIGURATION.exists():
        return {}
    configuration = tomllib.loads(SIGNING_CONFIGURATION.read_text())
    assert isinstance(configuration, dict)
    assert all(isinstance(key, str) for key in configuration)
    return configuration


def configured_value(key: str, environment_variable: str, default: str) -> str:
    assert key, "a configuration key has text"
    assert environment_variable.startswith("RUNECAST_"), "the variable has the product prefix"
    from_environment = os.environ.get(environment_variable, "").strip()
    if from_environment:
        return from_environment
    value = signing_configuration().get(key, default)
    if not isinstance(value, str) or not value.strip():
        message = f"{SIGNING_CONFIGURATION}: {key} is not a text value"
        raise RuntimeError(message)
    return value.strip()


def configured_identity(key: str) -> str:
    assert key in IDENTITY_KEYS, "a known key names the identity"
    identity = configured_value(key, IDENTITY_ENVIRONMENT_VARIABLES[key], AD_HOC_IDENTITY)
    assert isinstance(identity, str)
    assert identity, "an identity has text"
    return identity


def signing_identity(signing: str) -> str:
    assert signing in SIGNING_CHOICES, "a known signing choice"
    if signing == "ad-hoc":
        return AD_HOC_IDENTITY
    key = "distribution_identity" if signing == "distribution" else "identity"
    identity = configured_identity(key)
    if signing == "distribution" and identity == AD_HOC_IDENTITY:
        variable = IDENTITY_ENVIRONMENT_VARIABLES["distribution_identity"]
        message = f"set {variable} or distribution_identity in {SIGNING_CONFIGURATION}"
        raise RuntimeError(message)
    assert identity, "an identity has text"
    return identity


def package_version() -> str:
    manifest = tomllib.loads(MANIFEST.read_text())
    version = manifest["package"]["version"]
    assert isinstance(version, str)
    assert version[0].isdigit(), "the version starts with a number"
    return version


def build_number() -> str:
    output = run_program(["git", "-C", str(REPOSITORY_DIRECTORY), "rev-list", "--count", "HEAD"])
    number = output.strip()
    assert number.isdigit(), "the commit count is a number"
    assert int(number) > 0, "the history has a commit"
    return number


def ensure_rust_target() -> None:
    installed = run_program(["rustup", "target", "list", "--installed"]).split()
    if TARGET_TRIPLE not in installed:
        run_program(["rustup", "target", "add", TARGET_TRIPLE])
    assert TARGET_TRIPLE.startswith("aarch64"), "the bundle is for Apple silicon"
    assert TARGET_TRIPLE.endswith("apple-darwin"), "the bundle is for macOS"


def cargo_target_directory() -> Path:
    arguments = ["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"]
    output = run_program([*arguments, "--manifest-path", str(MANIFEST)])
    metadata: object = json.loads(output[output.index("{") : output.rindex("}") + 1])
    assert isinstance(metadata, dict), "cargo metadata is a JSON object"
    directory = cast("dict[str, object]", metadata).get("target_directory")
    assert isinstance(directory, str), "cargo metadata names the target directory"
    assert Path(directory).is_absolute(), "the target directory is absolute"
    return Path(directory)


def build_executable(build: str) -> Path:
    environment = dict(os.environ)
    environment["MACOSX_DEPLOYMENT_TARGET"] = MINIMUM_SYSTEM_VERSION
    environment["RUNECAST_BUILD_NUMBER"] = build
    arguments = ["cargo", "build", "--release", "--quiet", "--manifest-path", str(MANIFEST)]
    run_program([*arguments, "--target", TARGET_TRIPLE], environment)
    executable = cargo_target_directory() / TARGET_TRIPLE / "release" / CRATE_EXECUTABLE_NAME
    if not executable.is_file():
        message = f"cargo did not write {executable}"
        raise RuntimeError(message)
    assert executable.stat().st_size > 0, "the executable has content"
    assert build.isdigit(), "the build number is a number"
    return executable


def property_list(version: str, build: str) -> dict[str, object]:
    with INFORMATION_PROPERTY_LIST.open("rb") as source:
        loaded: object = plistlib.load(source)
    assert isinstance(loaded, dict)
    values = cast("dict[str, object]", loaded)
    assert all(isinstance(key, str) for key in values), "the keys are strings"
    values["CFBundleIdentifier"] = BUNDLE_IDENTIFIER
    values["CFBundleShortVersionString"] = version
    values["CFBundleVersion"] = build
    values["LSMinimumSystemVersion"] = MINIMUM_SYSTEM_VERSION
    values["NSAppleEventsUsageDescription"] = APPLE_EVENTS_USAGE
    assert values["CFBundleExecutable"] == EXECUTABLE_NAME, "the executable has its name"
    assert values["CFBundleName"] == PRODUCT_NAME, "the bundle has the product name"
    return values


def write_entitlements() -> Path:
    ENTITLEMENTS.parent.mkdir(parents=True, exist_ok=True)
    with ENTITLEMENTS.open("wb") as target:
        plistlib.dump({"com.apple.security.automation.apple-events": True}, target)
    assert ENTITLEMENTS.is_file(), "the entitlements exist"
    assert ENTITLEMENTS.suffix == ".entitlements", "the file has its extension"
    return ENTITLEMENTS


def sign_bundle(bundle: Path, identity: str, *, timestamp: bool) -> str:
    assert bundle.suffix == ".app", "a bundle is signed"
    assert identity, "an identity has text"
    entitlements = write_entitlements()
    timestamp_option = "--timestamp" if timestamp else "--timestamp=none"
    run_program(
        [
            "codesign",
            "--force",
            "--options",
            "runtime",
            timestamp_option,
            "--entitlements",
            str(entitlements),
            "--sign",
            identity,
            str(bundle),
        ]
    )
    run_program(["codesign", "--verify", "--strict", "--verbose=2", str(bundle)])
    details = run_program(["codesign", "--display", "--requirements", "-", str(bundle)])
    requirement = next(
        (
            line.removeprefix("# ")
            for line in details.splitlines()
            if line.removeprefix("# ").startswith("designated =>")
        ),
        "designated => (none)",
    )
    assert requirement.startswith("designated =>"), "the requirement is named"
    return requirement


def assemble_bundle(executable: Path, version: str, build: str) -> Path:
    assert executable.is_file(), "the executable exists"
    contents = BUNDLE / "Contents"
    executable_directory = contents / "MacOS"
    if BUNDLE.exists():
        shutil.rmtree(BUNDLE)
    executable_directory.mkdir(parents=True)
    (contents / "Resources").mkdir(parents=True)
    bundled_executable = executable_directory / EXECUTABLE_NAME
    shutil.copy2(executable, bundled_executable)
    with (contents / "Info.plist").open("wb") as target:
        plistlib.dump(property_list(version, build), target)
    assert bundled_executable.is_file(), "the bundle has its executable"
    assert (contents / "Info.plist").is_file(), "the bundle has its property list"
    return BUNDLE


def build_signed_bundle(signing: str) -> tuple[Path, str, str]:
    identity = signing_identity(signing)
    ensure_rust_target()
    version = package_version()
    build = build_number()
    bundle = assemble_bundle(build_executable(build), version, build)
    requirement = sign_bundle(bundle, identity, timestamp=signing == "distribution")
    assert bundle.is_dir(), "the bundle is a directory"
    return bundle, f"{version} ({build})", requirement


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/build_application_bundle.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--signing", choices=SIGNING_CHOICES, default="development")
    arguments = parser.parse_args()
    signing = str(arguments.signing)
    try:
        bundle, version, requirement = build_signed_bundle(signing)
    except (OSError, RuntimeError) as error:
        sys.stderr.write(f"bundle build failed: {error}\n")
        return 1
    sys.stdout.write(f"version {version}\n{requirement}\n{bundle}\n")
    assert bundle.suffix == ".app", "the bundle is an application"
    return 0


if __name__ == "__main__":
    sys.exit(main())
