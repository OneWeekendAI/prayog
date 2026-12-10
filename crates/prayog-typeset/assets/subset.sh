#!/usr/bin/env bash
# Regenerates STIXTwoMath-subset.otf (the font embedded in prayog-typeset) from the upstream
# STIX Two Math release (SIL OFL, see OFL.txt). The full 808 KB font is not kept in git.
#
#   assets/subset.sh                      # download upstream, then subset
#   FULL=/path/STIXTwoMath-Regular.otf assets/subset.sh   # use a local copy
#   PYFT=/path/to/pyftsubset assets/subset.sh              # use an existing fonttools
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

full="${FULL:-}"
if [ -z "$full" ]; then
  full="$tmp/STIXTwoMath-Regular.otf"
  curl -fsSL -o "$full" "https://raw.githubusercontent.com/stipub/stixfonts/master/archive/STIXv2.0.2/OTF/STIX2Math.otf"
fi

pyft="${PYFT:-}"
if [ -z "$pyft" ]; then
  python3 -m venv "$tmp/venv"
  "$tmp/venv/bin/pip" install -q fonttools
  pyft="$tmp/venv/bin/pyftsubset"
fi

# Code points the parser can emit (every \u{..} / non-ASCII literal in parser.rs and layout.rs,
# plus Basic Latin, Greek and the math alphanumerics used by \mathbf, \mathcal, ...), with a
# little slack around arrows and operators. The subsetter's MATH closure adds the size
# variants and assembly parts of the delimiters and radicals. The prayog-typeset test
# `every_parser_char_has_a_glyph` fails if a code point goes missing.
"$pyft" "$full" \
  --output-file="$here/STIXTwoMath-subset.otf" \
  --unicodes='U+0020-007E,U+00A0-00B1,U+00D7,U+00F7,U+0300-0308,U+030C,U+0391-03A9,U+03B1-03C9,U+03D1,U+03D5-03D6,U+03F0-03F1,U+03F5,U+2016,U+2022,U+2026,U+2032-2034,U+2057,U+20D7,U+2102,U+210A-2113,U+2115,U+2118-211D,U+2124,U+2128,U+212C-212D,U+212F-2135,U+2190-2199,U+21A6,U+21BC-21C1,U+21CC,U+21D0-21D5,U+2200-2209,U+220B,U+220F-2213,U+2216-221E,U+2220,U+2223,U+2225-222E,U+223C,U+2243,U+2245,U+2248,U+2260-2261,U+2264-2265,U+226A-226B,U+2282-2287,U+2295-2299,U+22A2-22A5,U+22A8,U+22C0-22C6,U+22EE-22F1,U+2308-230B,U+27E8-27E9,U+27F6,U+27F9,U+2A00-2A06,U+1D400-1D4CF,U+1D504-1D537,U+1D538-1D56B,U+1D5A0-1D5D3,U+1D670-1D6A3,U+1D6A8-1D6E1,U+1D6FC-1D755,U+1D7CE-1D7FF' \
  --layout-features='' --notdef-outline --no-hinting \
  --drop-tables+=DSIG,GSUB,GPOS,GDEF
ls -l "$here/STIXTwoMath-subset.otf"
