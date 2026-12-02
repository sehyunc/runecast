from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path
from typing import cast

from build_application_bundle import (
    BUILD_DIRECTORY,
    BUNDLE_IDENTIFIER,
    MINIMUM_SYSTEM_VERSION,
    PRODUCT_NAME,
    build_signed_bundle,
    configured_value,
    package_version,
    run_program,
    signing_identity,
)

DISTRIBUTION_DIRECTORY = BUILD_DIRECTORY / "distribution"
STAGING_DIRECTORY = BUILD_DIRECTORY / "disk_image_staging"
NOTARIZATION_DIRECTORY = BUILD_DIRECTORY / "notarization"
INSTALL_GUIDE_NAME = f"Install {PRODUCT_NAME}.txt"
DEFAULT_NOTARY_PROFILE = "runecast-notary"
NOTARY_PROFILE_KEY = "notary_profile"
NOTARY_PROFILE_ENVIRONMENT_VARIABLE = "RUNECAST_NOTARY_PROFILE"
ACCEPTED_STATUS = "Accepted"
NOTARIZATION_TIMEOUT_SECONDS = 4 * 3600
DATA_DIRECTORY = f"~/Library/Application Support/{BUNDLE_IDENTIFIER}"
HELP_DESCRIPTION = (
    "Build the arm64 Runecast bundle, sign it with Developer ID, notarize and staple it, and "
    "make the signed, notarized beta disk image Runecast-<version>.dmg in "
    ".build/distribution."
)
HELP_EPILOG = f"""\
steps:
  1. scripts/build_application_bundle.py --signing distribution: the Developer ID identity
     of RUNECAST_DISTRIBUTION_IDENTITY or of distribution_identity in
     code_signing.toml, hardened runtime, secure timestamp
  2. ditto a zip of the bundle; xcrun notarytool submit --keychain-profile PROFILE --wait;
     xcrun stapler staple the bundle. PROFILE is {NOTARY_PROFILE_ENVIRONMENT_VARIABLE}, else
     {NOTARY_PROFILE_KEY} in code_signing.toml, else {DEFAULT_NOTARY_PROFILE}; make it
     once with `xcrun notarytool store-credentials PROFILE`
  3. a staging directory with {PRODUCT_NAME}.app, a link to /Applications and the install guide
     "{INSTALL_GUIDE_NAME}" that this script writes
  4. hdiutil create --format UDZO, hdiutil verify, codesign the disk image with the same
     identity, notarize and staple it
  5. spctl --assess --type exec on the bundle and --type open --context
     context:primary-signature on the disk image
A status other than {ACCEPTED_STATUS} stops the script and prints the notarytool log.
It prints the submission identifiers, the spctl output and the disk image path on the
last line. It never starts the launcher.
"""


def install_guide(version: str) -> str:
    assert version, "a version has text"
    lines = [
        f"{PRODUCT_NAME} {version} beta",
        "",
        f"{PRODUCT_NAME} is a keyboard launcher for macOS {MINIMUM_SYSTEM_VERSION} or later",
        "on Macs with Apple silicon. It works offline and makes no network requests.",
        "",
        "Install",
        f"1. Drag {PRODUCT_NAME}.app onto the Applications folder in this window.",
        f"2. Open {PRODUCT_NAME} from the Applications folder.",
        "",
        "Set up",
        "3. Press Option-Space to show the panel.",
        f"4. Type set up and press Return to open Set Up {PRODUCT_NAME}.",
        f"5. Select Accessibility and press Return. Turn on {PRODUCT_NAME} in System Settings >",
        "   Privacy & Security > Accessibility. Paste needs this permission.",
        "",
        "Change the hotkey",
        f"6. In Set Up {PRODUCT_NAME}, select Hotkey and press Return. Finder shows",
        f"   settings.json in {DATA_DIRECTORY}.",
        '7. Change the value of "hotkey", for example "ctrl+space" or "f18", and save',
        f"   the file. {PRODUCT_NAME} reads it again at once.",
        "",
        "Report a problem",
        f"8. In Set Up {PRODUCT_NAME}, press Command-K and choose Copy Diagnostics.",
        "   Paste the text into your message. It holds the version, the macOS version,",
        "   the hotkey, the permission status, recent events and the newest crash",
        "   report. It holds no clipboard items and no search text.",
        "",
        "Quit",
        "9. Show the panel and press Command-Q.",
        "",
        "Uninstall",
        f"10. Quit {PRODUCT_NAME}. Delete {PRODUCT_NAME}.app from the Applications folder.",
        f"11. Delete the data directory {DATA_DIRECTORY}",
        "    (it holds the clipboard history, the settings and the event log).",
        "",
    ]
    text = "\n".join(lines)
    assert "Accessibility" in text, "the guide explains the permission"
    assert DATA_DIRECTORY in text, "the guide names the data directory"
    return text


def notary_profile() -> str:
    profile = configured_value(
        NOTARY_PROFILE_KEY, NOTARY_PROFILE_ENVIRONMENT_VARIABLE, DEFAULT_NOTARY_PROFILE
    )
    assert profile, "a notary profile has a name"
    assert not profile.startswith("-"), "a notary profile is no option"
    return profile


def notarize(path: Path) -> str:
    assert path.exists(), "the notarized item exists"
    profile = notary_profile()
    submitted = run_program(
        [
            "xcrun",
            "notarytool",
            "submit",
            str(path),
            "--keychain-profile",
            profile,
            "--wait",
            "--output-format",
            "json",
        ],
        timeout_seconds=NOTARIZATION_TIMEOUT_SECONDS,
    )
    result: object = json.loads(submitted[submitted.index("{") : submitted.rindex("}") + 1])
    assert isinstance(result, dict)
    fields = {str(key): str(value) for key, value in cast("dict[str, object]", result).items()}
    submission = fields.get("id", "")
    status = fields.get("status", "")
    sys.stdout.write(f"notarization {path.name}: id {submission} status {status}\n")
    if status != ACCEPTED_STATUS:
        log = run_program(["xcrun", "notarytool", "log", submission, "--keychain-profile", profile])
        message = f"notarization {submission} of {path.name} is {status}:\n{log}"
        raise RuntimeError(message)
    assert submission, "an accepted submission has an identifier"
    return submission


def notarize_bundle(bundle: Path) -> str:
    assert bundle.suffix == ".app", "a bundle is notarized"
    NOTARIZATION_DIRECTORY.mkdir(parents=True, exist_ok=True)
    archive = NOTARIZATION_DIRECTORY / f"{bundle.stem}.zip"
    archive.unlink(missing_ok=True)
    run_program(["ditto", "-c", "-k", "--keepParent", str(bundle), str(archive)])
    submission = notarize(archive)
    run_program(["xcrun", "stapler", "staple", str(bundle)])
    assert archive.is_file(), "ditto wrote the archive"
    return submission


def stage_contents(bundle: Path, version: str) -> Path:
    assert bundle.is_dir(), "the bundle exists"
    if STAGING_DIRECTORY.exists():
        shutil.rmtree(STAGING_DIRECTORY)
    STAGING_DIRECTORY.mkdir(parents=True)
    run_program(["ditto", str(bundle), str(STAGING_DIRECTORY / bundle.name)])
    (STAGING_DIRECTORY / "Applications").symlink_to("/Applications")
    (STAGING_DIRECTORY / INSTALL_GUIDE_NAME).write_text(install_guide(version))
    assert (STAGING_DIRECTORY / bundle.name).is_dir(), "the staging holds the bundle"
    assert (STAGING_DIRECTORY / "Applications").is_symlink(), "the link exists"
    return STAGING_DIRECTORY


def create_disk_image(staging: Path, version: str, identity: str) -> Path:
    assert staging.is_dir(), "the staging directory exists"
    DISTRIBUTION_DIRECTORY.mkdir(parents=True, exist_ok=True)
    image = DISTRIBUTION_DIRECTORY / f"{PRODUCT_NAME}-{version}.dmg"
    image.unlink(missing_ok=True)
    run_program(
        [
            "hdiutil",
            "create",
            "-volname",
            f"{PRODUCT_NAME} {version}",
            "-srcfolder",
            str(staging),
            "-format",
            "UDZO",
            "-ov",
            str(image),
        ]
    )
    run_program(["hdiutil", "verify", str(image)])
    run_program(["codesign", "--force", "--timestamp", "--sign", identity, str(image)])
    assert image.is_file(), "hdiutil wrote the disk image"
    assert image.stat().st_size > 0, "the disk image has content"
    return image


def assess(bundle: Path, image: Path) -> str:
    application = run_program(["spctl", "--assess", "--verbose=4", "--type", "exec", str(bundle)])
    disk_image = run_program(
        [
            "spctl",
            "--assess",
            "--verbose=4",
            "--type",
            "open",
            "--context",
            "context:primary-signature",
            str(image),
        ]
    )
    output = application.strip() + "\n" + disk_image.strip()
    assert "accepted" in application, "Gatekeeper accepts the bundle"
    assert "accepted" in disk_image, "Gatekeeper accepts the disk image"
    return output


def build_disk_image() -> tuple[Path, str]:
    identity = signing_identity("distribution")
    bundle, build_text, requirement = build_signed_bundle("distribution")
    bundle_submission = notarize_bundle(bundle)
    version = package_version()
    image = create_disk_image(stage_contents(bundle, version), version, identity)
    image_submission = notarize(image)
    run_program(["xcrun", "stapler", "staple", str(image)])
    report = "\n".join(
        [
            f"version {build_text}",
            requirement,
            f"bundle notarization {bundle_submission}",
            f"disk image notarization {image_submission}",
            assess(bundle, image),
        ]
    )
    assert image.suffix == ".dmg", "the result is a disk image"
    return image, report


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/build_beta_disk_image.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.parse_args()
    try:
        image, report = build_disk_image()
    except (OSError, RuntimeError, ValueError) as error:
        sys.stderr.write(f"disk image build failed: {error}\n")
        return 1
    sys.stdout.write(f"{report}\n{image}\n")
    assert image.is_file(), "the disk image exists"
    return 0


if __name__ == "__main__":
    sys.exit(main())
