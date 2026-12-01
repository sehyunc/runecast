from __future__ import annotations

import argparse
import re
import sys
import unicodedata
from pathlib import Path

REPOSITORY = Path(__file__).resolve().parents[1]
DATA_DIRECTORY = REPOSITORY / "launcher_core" / "data"
DEFAULT_EMOJI_TABLE = DATA_DIRECTORY / "emoji_table.tsv"
DEFAULT_OUTPUT = DATA_DIRECTORY / "symbol_table.tsv"
VARIATION_SELECTOR = "️"
SYMBOL_CATEGORY = "Symbols"
FIELD_COUNT = 5
SYMBOL_BLOCKS = ((0x2600, 0x26FF), (0x2700, 0x27BF))
SYMBOL_COUNT_MAX = 512
HYPHENATED_WORD = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)+")
HELP_DESCRIPTION = (
    "Write the symbol table of launcher_core (data/symbol_table.tsv): the named characters of "
    "the Unicode blocks Miscellaneous Symbols (U+2600 to U+26FF) and Dingbats (U+2700 to "
    "U+27BF) that the emoji table does not list, for the Symbols section of the picker. "
    "Standard library only; no network."
)
HELP_EPILOG = """\
format: one glyph per line, five tab-separated fields: glyph, name, keywords, category, rank.
  name: the lowercased Unicode name of this Python interpreter
  keywords: the parts of each hyphenated word of the name, so "pointing" finds
    "white up pointing index"
  category: always Symbols; the core lists these glyphs after the Symbols section of the
    emoji table
  rank: empty, because the Unicode emoji frequency page ranks no symbol
"""


def listed_glyphs(emoji_table_text: str) -> set[str]:
    glyphs = {
        line.split("\t", 1)[0].replace(VARIATION_SELECTOR, "")
        for line in emoji_table_text.splitlines()
        if line
    }
    assert glyphs, "the emoji table lists glyphs"
    assert all(VARIATION_SELECTOR not in glyph for glyph in glyphs), "selectors are removed"
    return glyphs


def hyphen_parts(name: str) -> str:
    parts = [part for word in HYPHENATED_WORD.findall(name) for part in word.split("-") if part]
    unique = [part for index, part in enumerate(parts) if part not in parts[:index]]
    assert all("-" not in part for part in unique), "a part has no hyphen"
    assert len(unique) <= len(parts), "parts are only removed"
    return " ".join(unique)


def symbol_lines(listed: set[str]) -> list[str]:
    lines: list[str] = []
    for first, last in SYMBOL_BLOCKS:
        for code_point in range(first, last + 1):
            glyph = chr(code_point)
            name = unicodedata.name(glyph, "").lower()
            if not name or glyph in listed:
                continue
            lines.append(f"{glyph}\t{name}\t{hyphen_parts(name)}\t{SYMBOL_CATEGORY}\t")
    assert all(line.count("\t") == FIELD_COUNT - 1 for line in lines), "five fields"
    assert len(lines) <= SYMBOL_COUNT_MAX, "the symbol table stays bounded"
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 data_generation/generate_symbol_table.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT, help="table path")
    parser.add_argument(
        "--emoji-table",
        type=Path,
        default=DEFAULT_EMOJI_TABLE,
        help="path of the emoji table whose glyphs the symbol table leaves out",
    )
    arguments = parser.parse_args()
    output: Path = arguments.output
    emoji_table: Path = arguments.emoji_table
    lines = symbol_lines(listed_glyphs(emoji_table.read_text(encoding="utf-8")))
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    sys.stdout.write(f"{output}: {len(lines)} symbols\n")
    assert output.is_file(), "the table is written"
    assert lines, "the table has symbols"
    return 0


if __name__ == "__main__":
    sys.exit(main())
