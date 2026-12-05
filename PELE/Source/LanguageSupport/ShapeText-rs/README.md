# ShapeText (Rust)

Arabic, Hindi and Thai text renderer used by P.E.L.E since 1.1.1. It replaces the earlier WPF version in `../ShapeText` and keeps the same `--worker` protocol, so `LanguageSupport.dll` did not change.

- Request (one line on stdin): `id<TAB>lang<TAB>width<TAB>maxHeight<TAB>size<TAB>wrap<TAB>align<TAB>#RRGGBBAA<TAB>base64(markup)`
- Response (one line on stdout): `id<TAB>base64(PNG)` or `id<TAB>-`
- Fonts are read from `fonts/ar.ttf`, `fonts/hi.ttf` and `fonts/th.ttf` next to the executable.
- Supported tags: `color`, `#RRGGBB(AA)`, `b`, `i`, `u`, `s`, `size=N%`, `mark`, `nobr`, `br`, `link`, `mspace` and the internal `pele-sprite`. Any other tag rejects the text, as before.

Build (Windows x64): `cargo build --release`, then copy `target/release/shapetext_rs.exe` to `renderer/ShapeText.exe`. Use `--remap-path-prefix` in `RUSTFLAGS` so the binary does not embed local folder names. Tests: `cargo test`.

Third-party licenses of the bundled libraries: `THIRD_PARTY_LICENSES.txt`. Code under MIT, like the rest of P.E.L.E.
