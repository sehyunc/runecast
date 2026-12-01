from __future__ import annotations

import argparse
import shutil
import sys
import tempfile
from pathlib import Path

from build_application_bundle import (
    REPOSITORY_DIRECTORY,
    build_executable,
    build_number,
    ensure_rust_target,
    run_program,
)

STATE_DIRECTORY = REPOSITORY_DIRECTORY / "docs" / "screenshot_states"
IMAGE_DIRECTORY = REPOSITORY_DIRECTORY / "docs" / "images"
APPEARANCES = ("light", "dark")
STATE_COUNT_MAX = 64
HELP_DESCRIPTION = (
    "Render the README screenshots of Runecast offscreen from the ViewState documents in "
    "docs/screenshot_states."
)
HELP_EPILOG = """\
steps:
  1. cargo build --release for arm64 (the same build as scripts/build_application_bundle.py)
  2. for each appearance (light, dark): write a --render-states request that names every
     STATE.json document, and run the executable with it; it opens no window on a display,
     posts no input events and reads no data directory
  3. copy each image to docs/images/STATE_APPEARANCE.png
     (1500 x 950 pixels, transparent outside the rounded corners)
It prints one line per image.
"""


def state_documents(directory: Path) -> list[Path]:
    assert directory.is_absolute(), "the state directory is absolute"
    documents = sorted(directory.glob("*.json"))
    if not documents:
        message = f"{directory} holds no ViewState document"
        raise RuntimeError(message)
    assert len(documents) <= STATE_COUNT_MAX, "the state count is bounded"
    return documents


def request_text(output_directory: Path, appearance: str, documents: list[Path]) -> str:
    assert appearance in APPEARANCES, "a known appearance"
    assert output_directory.is_absolute(), "the output directory is absolute"
    lines = [f"output_directory\t{output_directory}", f"appearance\t{appearance}"]
    lines += [f"state\t{document.stem}\t{document}" for document in documents]
    text = "\n".join(lines) + "\n"
    assert text.count("\nstate\t") == len(documents), "one state line per document"
    return text


def render_appearance(executable: Path, appearance: str, documents: list[Path]) -> list[Path]:
    assert executable.is_file(), "the executable exists"
    written: list[Path] = []
    with tempfile.TemporaryDirectory(prefix="runecast_screenshots_") as scratch:
        output_directory = Path(scratch)
        request = output_directory / "request.tsv"
        request.write_text(request_text(output_directory, appearance, documents))
        run_program([str(executable), "--render-states", str(request)])
        for document in documents:
            image = output_directory / f"{document.stem}.png"
            if not image.is_file():
                message = f"the renderer did not write {image.name}"
                raise RuntimeError(message)
            target = IMAGE_DIRECTORY / f"{document.stem}_{appearance}.png"
            shutil.copyfile(image, target)
            written.append(target)
    assert len(written) == len(documents), "one image per document"
    return written


def render_screenshots() -> list[Path]:
    documents = state_documents(STATE_DIRECTORY)
    ensure_rust_target()
    executable = build_executable(build_number())
    IMAGE_DIRECTORY.mkdir(parents=True, exist_ok=True)
    images: list[Path] = []
    for appearance in APPEARANCES:
        images += render_appearance(executable, appearance, documents)
    assert len(images) == len(documents) * len(APPEARANCES), "every state in each appearance"
    assert all(image.is_file() for image in images), "every image exists"
    return images


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/render_readme_screenshots.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.parse_args()
    try:
        images = render_screenshots()
    except (OSError, RuntimeError) as error:
        sys.stderr.write(f"screenshot rendering failed: {error}\n")
        return 1
    sys.stdout.write("".join(f"{image}\n" for image in images))
    assert images, "the run wrote images"
    return 0


if __name__ == "__main__":
    sys.exit(main())
