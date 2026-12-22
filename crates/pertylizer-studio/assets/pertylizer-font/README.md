# Studio icon font

Studio embeds the unmodified TTF from
[Pertylizer Font 1.418](https://github.com/pertyjons/pertylizer-font/blob/4e4552b59110455c168adb7feed45ec5b32018d6/assets/fonts/pertylizer-font.ttf).
The Studio symbols occupy U+E190 through U+E1A1 in the
[codepoint registry](https://github.com/pertyjons/pertylizer-font/blob/4e4552b59110455c168adb7feed45ec5b32018d6/assets/icons/codepoints.json).
The [FONT_FAMILY alias](https://github.com/pertyjons/pertylizer-font/blob/5447edfe8cd3884832424e45ce644d88991fc0f3/scripts/icon-compatibility.txt)
shares U+E190 with `match_case`.
See [NOTICE](NOTICE.md)
for brand credits and exceptions to the [MIT](LICENSE-MIT) and
[Apache 2.0](LICENSE-APACHE) licenses.

Build and verify the font in its own repository. Copy the generated
`assets/fonts/pertylizer-font.ttf` here and match [Studio's role mapping](../../src/icons.rs)
to the font repository's `assets/icons/codepoints.json`. Check the role
coverage test and compare the light and dark gallery references.
