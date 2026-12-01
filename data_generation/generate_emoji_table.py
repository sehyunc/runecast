from __future__ import annotations

import argparse
import html
import re
import sys
import unicodedata
from dataclasses import dataclass
from pathlib import Path

REPOSITORY = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT = REPOSITORY / "launcher_core" / "data" / "emoji_table.tsv"
VARIATION_SELECTOR = "\ufe0f"
GLYPH_LENGTH_MAX = 2
FIELD_COUNT = 5
SUPPLEMENTARY_PLANE_START = 0x10000
UNICODE_NAME_FILLER_WORDS = frozenset({"a", "and", "of", "sign", "the", "with"})
HELP_DESCRIPTION = (
    "Write the emoji table of launcher_core (data/emoji_table.tsv) from the Unicode character "
    "database of this Python interpreter. Standard library only; no network."
)
HELP_EPILOG = """\
format: one glyph per line, five tab-separated fields: glyph, name, keywords, category, rank.
  name: the CLDR short name when the script lists one, else the lowercased Unicode name
  keywords: space-separated search words, with the words of the Unicode name when the CLDR
    short name replaces it, so "grinning" finds the star-struck and zany faces,
    and the words of the CLDR annotation keywords (--cldr-annotations and
    --cldr-derived-annotations); a hyphenated word also gives its parts, so "heart" finds
    the smiling face with heart-eyes as a whole word
  rank: the popularity rank of the glyph, 0 for the most frequent, from the ranked order of
    the Unicode emoji frequency page (--frequency); empty for a glyph that the page omits
  category: the picker section of the glyph, from the group of the glyph in the Unicode file
    emoji-test.txt (--emoji-test); Smileys & Emotion and People & Body form Smileys & People
order: the picker sections in the order of CATEGORY_OF_GROUP, and inside each section the order
  of emoji-test.txt (CLDR order); a glyph that the file does not list goes last in Symbols
coverage: the single code points of the emoji blocks, and every fully-qualified emoji of
  emoji-test.txt without a skin tone modifier: joined (ZWJ) sequences, keycaps and flags. A
  skin tone variant is no entry of its own; the default tone stands for it, so
  Smileys & People holds 559 glyphs with emoji-test.txt 17.0.
  name of a sequence: the CLDR name of emoji-test.txt; keywords: its words without punctuation
source of emoji-test.txt: https://unicode.org/Public/emoji/latest/emoji-test.txt, or the copy in
  the tests of the unicode-width crate in the Cargo registry.
source of the CLDR annotations: common/annotations/en.xml and common/annotationsDerived/en.xml
  of https://github.com/unicode-org/cldr (release 45; release 46 adds haha and happy to the
  face with tears of joy, which would then match the query h).
source of the frequency page: https://www.unicode.org/emoji/frequency.html
the sources are inputs only; the repository keeps the generated table, not the sources.
"""
FULLY_QUALIFIED = "fully-qualified"
VARIATION_SELECTOR_CODE = 0xFE0F
SKIN_TONE_MODIFIERS = frozenset(range(0x1F3FB, 0x1F400))
NAME_PUNCTUATION = ":,"
VERSION_PATTERN = re.compile(r"E\d+\.\d+")
UNLISTED_CATEGORY = "Symbols"
CATEGORY_OF_GROUP = {
    "Smileys & Emotion": "Smileys & People",
    "People & Body": "Smileys & People",
    "Animals & Nature": "Animals & Nature",
    "Food & Drink": "Food & Drink",
    "Activities": "Activities",
    "Travel & Places": "Travel & Places",
    "Objects": "Objects",
    "Symbols": "Symbols",
    "Flags": "Flags",
}
GROUP_PREFIX = "# group: "
ANNOTATION_PATTERN = re.compile(r'<annotation cp="([^"]+)">([^<]*)</annotation>')
ANNOTATION_SEPARATOR = "|"
FREQUENCY_SECTION_START = "Ranked Order by Median Frequency"
FREQUENCY_SECTION_END = "</table>"
TAG_PATTERN = re.compile(r"<[^>]+>")
FREQUENCY_FILLER_TOKENS = frozenset({"\u2026"})
ANNOTATION_COUNT_MAX = 20_000
EMOJI_TEST_LINE_COUNT_MAX = 100_000

SUPPLEMENTARY_RANGES = (
    (0x1F300, 0x1F320),
    (0x1F32D, 0x1F335),
    (0x1F337, 0x1F37C),
    (0x1F37E, 0x1F393),
    (0x1F3A0, 0x1F3CA),
    (0x1F3CF, 0x1F3D3),
    (0x1F3E0, 0x1F3F0),
    (0x1F3F8, 0x1F43E),
    (0x1F440, 0x1F440),
    (0x1F442, 0x1F4FC),
    (0x1F4FF, 0x1F53D),
    (0x1F54B, 0x1F54E),
    (0x1F550, 0x1F567),
    (0x1F57A, 0x1F57A),
    (0x1F595, 0x1F596),
    (0x1F5A4, 0x1F5A4),
    (0x1F5FB, 0x1F64F),
    (0x1F680, 0x1F6C5),
    (0x1F6CC, 0x1F6CC),
    (0x1F6D0, 0x1F6D2),
    (0x1F6D5, 0x1F6D7),
    (0x1F6DC, 0x1F6DF),
    (0x1F6EB, 0x1F6EC),
    (0x1F6F4, 0x1F6FC),
    (0x1F7E0, 0x1F7EB),
    (0x1F7F0, 0x1F7F0),
    (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945),
    (0x1F947, 0x1F9FF),
    (0x1FA70, 0x1FA7C),
    (0x1FA80, 0x1FA88),
    (0x1FA90, 0x1FABD),
    (0x1FABF, 0x1FAC5),
    (0x1FACE, 0x1FADB),
    (0x1FAE0, 0x1FAE8),
    (0x1FAF0, 0x1FAF8),
)
TEXT_DEFAULT_SUPPLEMENTARY = (
    0x1F321,
    0x1F336,
    0x1F37D,
    0x1F3CB,
    0x1F3CC,
    0x1F3CD,
    0x1F3CE,
    0x1F3D4,
    0x1F3F3,
    0x1F3F5,
    0x1F3F7,
    0x1F43F,
    0x1F441,
    0x1F4FD,
    0x1F549,
    0x1F54A,
    0x1F56F,
    0x1F570,
    0x1F573,
    0x1F574,
    0x1F575,
    0x1F576,
    0x1F577,
    0x1F578,
    0x1F579,
    0x1F587,
    0x1F58A,
    0x1F58B,
    0x1F58C,
    0x1F58D,
    0x1F590,
    0x1F5A5,
    0x1F5A8,
    0x1F5B1,
    0x1F5B2,
    0x1F5BC,
    0x1F5C2,
    0x1F5C3,
    0x1F5C4,
    0x1F5D1,
    0x1F5D2,
    0x1F5D3,
    0x1F5DC,
    0x1F5DD,
    0x1F5DE,
    0x1F5E1,
    0x1F5E3,
    0x1F5E8,
    0x1F5EF,
    0x1F5F3,
    0x1F5FA,
    0x1F6CB,
    0x1F6CD,
    0x1F6CE,
    0x1F6CF,
    0x1F6E0,
    0x1F6E1,
    0x1F6E2,
    0x1F6E3,
    0x1F6E4,
    0x1F6E5,
    0x1F6E9,
    0x1F6F0,
    0x1F6F3,
)
EMOJI_PRESENTATION_BASIC = (
    0x231A,
    0x231B,
    0x23E9,
    0x23EA,
    0x23EB,
    0x23EC,
    0x23F0,
    0x23F3,
    0x25FD,
    0x25FE,
    0x2614,
    0x2615,
    *range(0x2648, 0x2654),
    0x267F,
    0x2693,
    0x26A1,
    0x26AA,
    0x26AB,
    0x26BD,
    0x26BE,
    0x26C4,
    0x26C5,
    0x26CE,
    0x26D4,
    0x26EA,
    0x26F2,
    0x26F3,
    0x26F5,
    0x26FA,
    0x26FD,
    0x2705,
    0x270A,
    0x270B,
    0x2728,
    0x274C,
    0x274E,
    0x2753,
    0x2754,
    0x2755,
    0x2757,
    0x2795,
    0x2796,
    0x2797,
    0x27B0,
    0x27BF,
    0x2B1B,
    0x2B1C,
    0x2B50,
    0x2B55,
)
TEXT_DEFAULT_BASIC = (
    0x00A9,
    0x00AE,
    0x203C,
    0x2049,
    0x2122,
    0x2139,
    *range(0x2194, 0x219A),
    0x21A9,
    0x21AA,
    0x2328,
    0x23CF,
    0x23ED,
    0x23EE,
    0x23EF,
    0x23F1,
    0x23F2,
    0x23F8,
    0x23F9,
    0x23FA,
    0x24C2,
    0x25AA,
    0x25AB,
    0x25B6,
    0x25C0,
    0x25FB,
    0x25FC,
    0x2600,
    0x2601,
    0x2602,
    0x2603,
    0x2604,
    0x260E,
    0x2611,
    0x2618,
    0x261D,
    0x2620,
    0x2622,
    0x2623,
    0x2626,
    0x262A,
    0x262E,
    0x262F,
    0x2638,
    0x2639,
    0x263A,
    0x2640,
    0x2642,
    0x265F,
    0x2660,
    0x2663,
    0x2665,
    0x2666,
    0x2668,
    0x267B,
    0x267E,
    0x2692,
    0x2694,
    0x2695,
    0x2696,
    0x2697,
    0x2699,
    0x269B,
    0x269C,
    0x26A0,
    0x26A7,
    0x26B0,
    0x26B1,
    0x26C8,
    0x26CF,
    0x26D1,
    0x26D3,
    0x26E9,
    0x26F0,
    0x26F1,
    0x26F4,
    0x26F7,
    0x26F8,
    0x26F9,
    0x2702,
    0x2708,
    0x2709,
    0x270C,
    0x270D,
    0x270F,
    0x2712,
    0x2714,
    0x2716,
    0x271D,
    0x2721,
    0x2733,
    0x2734,
    0x2744,
    0x2747,
    0x2763,
    0x2764,
    0x27A1,
    0x2934,
    0x2935,
    0x2B05,
    0x2B06,
    0x2B07,
    0x3030,
    0x303D,
    0x3297,
    0x3299,
)
CLDR_NAMES = {
    0x1F44D: "thumbs up",
    0x1F44E: "thumbs down",
    0x2764: "red heart",
    0x2714: "check mark",
    0x2705: "check mark button",
    0x2611: "check box with check",
    0x274C: "cross mark",
    0x2716: "multiply",
    0x1F600: "grinning face",
    0x1F603: "grinning face with big eyes",
    0x1F604: "grinning face with smiling eyes",
    0x1F601: "beaming face with smiling eyes",
    0x1F606: "grinning squinting face",
    0x1F605: "grinning face with sweat",
    0x1F923: "rolling on the floor laughing",
    0x1F602: "face with tears of joy",
    0x1F642: "slightly smiling face",
    0x1F643: "upside-down face",
    0x1F609: "winking face",
    0x1F60A: "smiling face with smiling eyes",
    0x1F607: "smiling face with halo",
    0x1F970: "smiling face with hearts",
    0x1F60D: "smiling face with heart-eyes",
    0x1F929: "star-struck",
    0x1F618: "face blowing a kiss",
    0x1F617: "kissing face",
    0x263A: "smiling face",
    0x1F61A: "kissing face with closed eyes",
    0x1F619: "kissing face with smiling eyes",
    0x1F60B: "face savoring food",
    0x1F61B: "face with tongue",
    0x1F61C: "winking face with tongue",
    0x1F92A: "zany face",
    0x1F61D: "squinting face with tongue",
    0x1F911: "money-mouth face",
    0x1F917: "smiling face with open hands",
    0x1F92D: "face with hand over mouth",
    0x1F92B: "shushing face",
    0x1F914: "thinking face",
    0x1F910: "zipper-mouth face",
    0x1F928: "face with raised eyebrow",
    0x1F610: "neutral face",
    0x1F611: "expressionless face",
    0x1F636: "face without mouth",
    0x1F60F: "smirking face",
    0x1F612: "unamused face",
    0x1F644: "face with rolling eyes",
    0x1F62C: "grimacing face",
    0x1F925: "lying face",
    0x1F60C: "relieved face",
    0x1F614: "pensive face",
    0x1F62A: "sleepy face",
    0x1F924: "drooling face",
    0x1F634: "sleeping face",
    0x1F637: "face with medical mask",
    0x1F912: "face with thermometer",
    0x1F915: "face with head-bandage",
    0x1F922: "nauseated face",
    0x1F92E: "face vomiting",
    0x1F927: "sneezing face",
    0x1F975: "hot face",
    0x1F976: "cold face",
    0x1F974: "woozy face",
    0x1F635: "face with crossed-out eyes",
    0x1F92F: "exploding head",
    0x1F920: "cowboy hat face",
    0x1F973: "partying face",
    0x1F60E: "smiling face with sunglasses",
    0x1F913: "nerd face",
    0x1F9D0: "face with monocle",
    0x1F615: "confused face",
    0x1F61F: "worried face",
    0x1F641: "slightly frowning face",
    0x2639: "frowning face",
    0x1F62E: "face with open mouth",
    0x1F62F: "hushed face",
    0x1F632: "astonished face",
    0x1F633: "flushed face",
    0x1F97A: "pleading face",
    0x1F626: "frowning face with open mouth",
    0x1F627: "anguished face",
    0x1F628: "fearful face",
    0x1F630: "anxious face with sweat",
    0x1F625: "sad but relieved face",
    0x1F622: "crying face",
    0x1F62D: "loudly crying face",
    0x1F631: "face screaming in fear",
    0x1F616: "confounded face",
    0x1F623: "persevering face",
    0x1F61E: "disappointed face",
    0x1F613: "downcast face with sweat",
    0x1F629: "weary face",
    0x1F62B: "tired face",
    0x1F971: "yawning face",
    0x1F624: "face with steam from nose",
    0x1F621: "enraged face",
    0x1F620: "angry face",
    0x1F92C: "face with symbols on mouth",
    0x1F608: "smiling face with horns",
    0x1F47F: "angry face with horns",
    0x1F480: "skull",
    0x1F4A9: "pile of poo",
    0x1F921: "clown face",
    0x1F479: "ogre",
    0x1F47A: "goblin",
    0x1F47B: "ghost",
    0x1F47D: "alien",
    0x1F47E: "alien monster",
    0x1F916: "robot",
    0x1F44B: "waving hand",
    0x1F44C: "ok hand",
    0x270C: "victory hand",
    0x1F91E: "crossed fingers",
    0x1F918: "sign of the horns",
    0x1F919: "call me hand",
    0x1F448: "backhand index pointing left",
    0x1F449: "backhand index pointing right",
    0x1F446: "backhand index pointing up",
    0x1F447: "backhand index pointing down",
    0x261D: "index pointing up",
    0x270A: "raised fist",
    0x1F44A: "oncoming fist",
    0x1F44F: "clapping hands",
    0x1F64C: "raising hands",
    0x1F450: "open hands",
    0x1F64F: "folded hands",
    0x1F4AA: "flexed biceps",
    0x1F440: "eyes",
    0x1F441: "eye",
    0x1F9E1: "orange heart",
    0x1F49B: "yellow heart",
    0x1F49A: "green heart",
    0x1F499: "blue heart",
    0x1F49C: "purple heart",
    0x1F5A4: "black heart",
    0x1F90D: "white heart",
    0x1F90E: "brown heart",
    0x1F494: "broken heart",
    0x2763: "heart exclamation",
    0x1F495: "two hearts",
    0x1F49E: "revolving hearts",
    0x1F493: "beating heart",
    0x1F497: "growing heart",
    0x1F496: "sparkling heart",
    0x1F498: "heart with arrow",
    0x1F49D: "heart with ribbon",
    0x1F4AF: "hundred points",
    0x1F4A5: "collision",
    0x1F4AB: "dizzy",
    0x1F4A6: "sweat droplets",
    0x1F4A8: "dashing away",
    0x1F4AC: "speech balloon",
    0x1F4AD: "thought balloon",
    0x1F4A4: "zzz",
    0x1F525: "fire",
    0x2728: "sparkles",
    0x2B50: "star",
    0x1F31F: "glowing star",
    0x1F389: "party popper",
    0x1F38A: "confetti ball",
    0x1F381: "wrapped gift",
    0x1F680: "rocket",
    0x2600: "sun",
    0x2601: "cloud",
    0x26A1: "high voltage",
    0x2744: "snowflake",
    0x2603: "snowman",
    0x26C4: "snowman without snow",
    0x2615: "hot beverage",
    0x1F37A: "beer mug",
    0x1F37B: "clinking beer mugs",
    0x1F377: "wine glass",
    0x26A0: "warning",
    0x26D4: "no entry",
    0x1F6AB: "prohibited",
    0x2753: "red question mark",
    0x2757: "red exclamation mark",
    0x2754: "white question mark",
    0x2755: "white exclamation mark",
    0x203C: "double exclamation mark",
    0x2049: "exclamation question mark",
    0x27A1: "right arrow",
    0x2B05: "left arrow",
    0x2B06: "up arrow",
    0x2B07: "down arrow",
    0x2795: "plus",
    0x2796: "minus",
    0x2797: "divide",
    0x00A9: "copyright",
    0x00AE: "registered",
    0x2122: "trade mark",
    0x1F4F1: "mobile phone",
    0x1F4BB: "laptop",
    0x2328: "keyboard",
    0x1F4E7: "e-mail",
    0x1F4DD: "memo",
    0x1F4CC: "pushpin",
    0x1F4CE: "paperclip",
    0x1F512: "locked",
    0x1F513: "unlocked",
    0x1F511: "key",
    0x1F527: "wrench",
    0x1F528: "hammer",
    0x2699: "gear",
    0x1F6A8: "police car light",
    0x1F697: "automobile",
    0x2708: "airplane",
    0x1F3E0: "house",
    0x1F436: "dog face",
    0x1F431: "cat face",
    0x1F63A: "grinning cat",
    0x1F638: "grinning cat with smiling eyes",
    0x1F639: "cat with tears of joy",
    0x1F63B: "smiling cat with heart-eyes",
    0x1F63C: "cat with wry smile",
    0x1F63D: "kissing cat",
    0x1F640: "weary cat",
    0x1F63F: "crying cat",
    0x1F63E: "pouting cat",
    0x1F984: "unicorn",
    0x1F41B: "bug",
    0x1F34E: "red apple",
    0x1F355: "pizza",
    0x1F354: "hamburger",
    0x2614: "umbrella with rain drops",
    0x1F308: "rainbow",
    0x1F30D: "globe showing europe-africa",
    0x1F30E: "globe showing americas",
    0x1F30F: "globe showing asia-australia",
}
KEYWORDS = {
    0x1F44D: "like approve yes agree +1 good",
    0x1F44E: "dislike no disagree -1 bad",
    0x2764: "love heart",
    0x2714: "done yes correct tick",
    0x2705: "done yes correct tick",
    0x274C: "no wrong cancel",
    0x1F600: "smile happy face",
    0x1F602: "laugh lol funny",
    0x1F923: "laugh lol rofl",
    0x1F62D: "cry sad sob",
    0x1F622: "cry sad tear",
    0x1F60D: "love crush",
    0x1F914: "think hmm",
    0x1F64F: "please thanks pray",
    0x1F44F: "applause bravo",
    0x1F525: "lit hot flame",
    0x1F389: "party celebration tada",
    0x1F680: "launch ship space",
    0x2728: "shiny magic",
    0x1F440: "look see watch",
    0x1F4AF: "perfect score",
    0x1F44B: "hello hi bye wave",
    0x1F4AA: "strong muscle",
    0x1F937: "shrug whatever",
    0x1F926: "facepalm",
    0x1F60E: "cool",
    0x1F973: "party celebration birthday",
    0x26A0: "caution",
    0x1F41B: "insect",
    0x1F442: "hear",
}


def emoji_name(code_point: int) -> str:
    assert code_point > 0, "a code point is positive"
    override = CLDR_NAMES.get(code_point)
    name = unicode_name(code_point) if override is None else override
    assert name, "every listed code point has a name"
    return name


def unicode_name(code_point: int) -> str:
    assert code_point > 0, "a code point is positive"
    name = unicodedata.name(chr(code_point)).lower()
    name = name.removesuffix(" sign") if code_point >= SUPPLEMENTARY_PLANE_START else name
    assert name, "every listed code point has a name"
    return name


def search_keywords(code_point: int) -> str:
    keywords = KEYWORDS.get(code_point, "").split()
    if code_point in CLDR_NAMES:
        keywords.extend(unicode_name(code_point).split())
    name_words = set(emoji_name(code_point).split())
    unique = [word for index, word in enumerate(keywords) if word not in keywords[:index]]
    distinct = [
        word for word in unique if word not in name_words and word not in UNICODE_NAME_FILLER_WORDS
    ]
    assert len(distinct) <= len(keywords), "keywords are only removed"
    assert all(word not in name_words for word in distinct), "keywords add to the name"
    return " ".join(distinct)


def glyph_text(code_point: int) -> str:
    assert code_point > 0, "a code point is positive"
    needs_selector = code_point in TEXT_DEFAULT_BASIC or code_point in TEXT_DEFAULT_SUPPLEMENTARY
    text = chr(code_point) + (VARIATION_SELECTOR if needs_selector else "")
    assert 1 <= len(text) <= GLYPH_LENGTH_MAX, "a glyph is one code point and a selector"
    return text


def code_points() -> list[int]:
    listed: set[int] = set(EMOJI_PRESENTATION_BASIC) | set(TEXT_DEFAULT_BASIC)
    listed.update(TEXT_DEFAULT_SUPPLEMENTARY)
    for first, last in SUPPLEMENTARY_RANGES:
        listed.update(range(first, last + 1))
    named = sorted(code for code in listed if unicodedata.name(chr(code), ""))
    assert named, "the table has glyphs"
    assert len(named) <= len(listed), "unnamed code points are dropped"
    return named


@dataclass(frozen=True)
class EmojiPlacement:
    order: int
    category: str


@dataclass(frozen=True)
class SequenceEntry:
    order: int
    category: str
    text: str
    name: str


@dataclass(frozen=True)
class EmojiTestEntries:
    singles: dict[int, EmojiPlacement]
    sequences: tuple[SequenceEntry, ...]
    qualified_singles: dict[int, SequenceEntry]


@dataclass(frozen=True)
class EmojiTestLine:
    code_points: tuple[int, ...]
    status: str
    name: str


def parse_emoji_test_line(line: str) -> EmojiTestLine | None:
    if ";" not in line or "#" not in line or line.startswith("#"):
        return None
    code_field, rest = line.split(";", 1)
    status, comment = rest.split("#", 1)
    comment_words = comment.split()
    version_index = next(
        (index for index, word in enumerate(comment_words) if VERSION_PATTERN.fullmatch(word)),
        None,
    )
    if version_index is None:
        return None
    parsed = EmojiTestLine(
        code_points=tuple(int(field, 16) for field in code_field.split()),
        status=status.strip(),
        name=" ".join(comment_words[version_index + 1 :]).lower(),
    )
    assert parsed.code_points, "a line lists code points"
    assert parsed.name, "a line names its emoji"
    return parsed


def shows_as_own_entry(parsed: EmojiTestLine) -> bool:
    shown = parsed.status == FULLY_QUALIFIED and not any(
        code_point in SKIN_TONE_MODIFIERS for code_point in parsed.code_points
    )
    assert not shown or parsed.status == FULLY_QUALIFIED, "only qualified emoji show"
    assert not shown or SKIN_TONE_MODIFIERS.isdisjoint(parsed.code_points), "no skin tones"
    return shown


def emoji_entries(emoji_test_text: str) -> EmojiTestEntries:
    lines = emoji_test_text.splitlines()
    assert len(lines) <= EMOJI_TEST_LINE_COUNT_MAX, "the Unicode file is bounded"
    singles: dict[int, EmojiPlacement] = {}
    qualified_singles: dict[int, SequenceEntry] = {}
    sequences: list[SequenceEntry] = []
    category: str | None = None
    for order, line in enumerate(lines):
        if line.startswith(GROUP_PREFIX):
            category = CATEGORY_OF_GROUP.get(line.removeprefix(GROUP_PREFIX).strip())
            continue
        parsed = parse_emoji_test_line(line)
        if category is None or parsed is None:
            continue
        single = [code for code in parsed.code_points if code != VARIATION_SELECTOR_CODE]
        text = "".join(chr(code) for code in parsed.code_points)
        entry = SequenceEntry(order, category, text, parsed.name)
        if len(single) == 1:
            singles.setdefault(single[0], EmojiPlacement(order=order, category=category))
            if shows_as_own_entry(parsed):
                qualified_singles.setdefault(single[0], entry)
        elif shows_as_own_entry(parsed):
            sequences.append(entry)
    assert singles, "the Unicode file lists emoji"
    assert all(entry.category for entry in sequences), "every group maps"
    return EmojiTestEntries(
        singles=singles, sequences=tuple(sequences), qualified_singles=qualified_singles
    )


def placement_of(code_point: int, placements: dict[int, EmojiPlacement]) -> EmojiPlacement:
    assert code_point > 0, "a code point is positive"
    unlisted = EmojiPlacement(
        order=EMOJI_TEST_LINE_COUNT_MAX + code_point, category=UNLISTED_CATEGORY
    )
    placement = placements.get(code_point, unlisted)
    assert placement.category, "a placement has a category"
    return placement


def sequence_keywords(name: str) -> str:
    name_words = set(name.split())
    plain_words = [word.strip(NAME_PUNCTUATION) for word in name.split()]
    distinct = [
        word
        for index, word in enumerate(plain_words)
        if word
        and word not in name_words
        and word not in plain_words[:index]
        and word not in UNICODE_NAME_FILLER_WORDS
    ]
    assert all(word not in name_words for word in distinct), "keywords add to the name"
    assert all(NAME_PUNCTUATION not in word for word in distinct), "keywords are plain"
    return " ".join(distinct)


def single_name(
    code_point: int, sequence_names: set[str], qualified_singles: dict[int, SequenceEntry]
) -> str:
    name = emoji_name(code_point)
    qualified = qualified_singles.get(code_point)
    if name in sequence_names and qualified is not None:
        name = qualified.name
    assert name, "every single has a name"
    assert name not in sequence_names, "a single name differs from every sequence name"
    return name


def glyph_key(text: str) -> str:
    key = text.replace(VARIATION_SELECTOR, "")
    assert key or not text, "a glyph keeps a code point"
    assert VARIATION_SELECTOR not in key, "the key has no selector"
    return key


def annotation_keywords(annotations_text: str) -> dict[str, list[str]]:
    keywords: dict[str, list[str]] = {}
    for match in ANNOTATION_PATTERN.finditer(annotations_text):
        words: list[str] = []
        for phrase in html.unescape(match.group(2)).split(ANNOTATION_SEPARATOR):
            for word in phrase.lower().split():
                words.append(word)
                words.extend(part for part in word.split("-") if part and "-" in word)
        keywords.setdefault(glyph_key(html.unescape(match.group(1))), []).extend(words)
    assert len(keywords) <= ANNOTATION_COUNT_MAX, "the annotations are bounded"
    assert all(" " not in word for words in keywords.values() for word in words), "words"
    return keywords


def frequency_ranks(frequency_html: str) -> dict[str, int]:
    start = frequency_html.index(FREQUENCY_SECTION_START)
    end = frequency_html.index(FREQUENCY_SECTION_END, start)
    cells = re.findall(r"<td[^>]*>(.*?)</td>", frequency_html[start:end], flags=re.DOTALL)
    ranks: dict[str, int] = {}
    for cell in cells[1::2]:
        for token in html.unescape(TAG_PATTERN.sub(" ", cell)).split():
            if token not in FREQUENCY_FILLER_TOKENS:
                ranks.setdefault(glyph_key(token), len(ranks))
    assert ranks, "the frequency page ranks glyphs"
    assert sorted(ranks.values()) == list(range(len(ranks))), "ranks are dense"
    return ranks


def with_annotation_keywords(name: str, keywords: str, annotation_words: list[str]) -> str:
    name_words = set(name.split())
    words = keywords.split()
    for word in annotation_words:
        if word not in name_words and word not in words and word not in UNICODE_NAME_FILLER_WORDS:
            words.append(word)
    combined = " ".join(words)
    assert "\t" not in combined, "keywords are one field"
    assert len(words) >= len(keywords.split()), "keywords are only added"
    return combined


def ranked_line(
    fields: tuple[str, str, str, str], annotations: dict[str, list[str]], ranks: dict[str, int]
) -> str:
    text, name, keywords, category = fields
    key = glyph_key(text)
    rank = ranks.get(key)
    combined = with_annotation_keywords(name, keywords, annotations.get(key, []))
    line = "\t".join((text, name, combined, category, "" if rank is None else str(rank)))
    assert line.count("\t") == FIELD_COUNT - 1, "five fields"
    return line


def table_lines(
    entries: EmojiTestEntries, annotations: dict[str, list[str]], ranks: dict[str, int]
) -> list[str]:
    categories = list(dict.fromkeys(CATEGORY_OF_GROUP.values()))
    rows: list[tuple[int, int, tuple[str, str, str, str]]] = []
    known = set(code_points())
    unnamed_singles = [
        entry for code, entry in entries.qualified_singles.items() if code not in known
    ]
    sequence_names = {entry.name for entry in entries.sequences}
    for code_point in sorted(known):
        placement = placement_of(code_point, entries.singles)
        fields = (
            glyph_text(code_point),
            single_name(code_point, sequence_names, entries.qualified_singles),
            search_keywords(code_point),
            placement.category,
        )
        rows.append((categories.index(placement.category), placement.order, fields))
    for entry in (*entries.sequences, *unnamed_singles):
        fields = (entry.text, entry.name, sequence_keywords(entry.name), entry.category)
        rows.append((categories.index(entry.category), entry.order, fields))
    rows.sort(key=lambda row: (row[0], row[1]))
    lines = [ranked_line(fields, annotations, ranks) for _, _, fields in rows]
    assert all(line.count("\t") == FIELD_COUNT - 1 for line in lines), "five fields"
    assert len({line.split("\t")[1] for line in lines}) >= len(lines) // 2, "names vary"
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="python3 data_generation/generate_emoji_table.py",
        description=HELP_DESCRIPTION,
        epilog=HELP_EPILOG,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT, help="table path")
    parser.add_argument(
        "--emoji-test", type=Path, required=True, help="path of the Unicode emoji-test.txt"
    )
    parser.add_argument(
        "--cldr-annotations", type=Path, required=True, help="path of CLDR annotations/en.xml"
    )
    parser.add_argument(
        "--cldr-derived-annotations",
        type=Path,
        required=True,
        help="path of CLDR annotationsDerived/en.xml",
    )
    parser.add_argument(
        "--frequency", type=Path, required=True, help="path of the Unicode frequency.html"
    )
    arguments = parser.parse_args()
    output: Path = arguments.output
    emoji_test: Path = arguments.emoji_test
    annotations = annotation_keywords(
        arguments.cldr_annotations.read_text(encoding="utf-8")
        + arguments.cldr_derived_annotations.read_text(encoding="utf-8")
    )
    ranks = frequency_ranks(arguments.frequency.read_text(encoding="utf-8"))
    entries = emoji_entries(emoji_test.read_text(encoding="utf-8"))
    lines = table_lines(entries, annotations, ranks)
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    sys.stdout.write(f"{output}: {len(lines)} glyphs\n")
    assert output.is_file(), "the table is written"
    assert lines, "the table has glyphs"
    return 0


if __name__ == "__main__":
    sys.exit(main())
