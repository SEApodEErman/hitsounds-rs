# hitsounds-rs interface text: English, the source and fallback (D-150, D-151).
# Every other locale file has exactly these keys and arguments; the tests in
# src/i18n.rs check it. Keep osu! terms such as hitnormal and .osu as they are (D-153).

## Language picker, pinned above the App settings tabs (D-150)

language-label = Language
language-hint = The language of the interface. Each language is listed in its own name, so you can always find yours.
# $language is the native name of the language Windows uses, such as 日本語.
language-system-default = System default ({ $language })

## Command palette (D-150)

# $language is a native language name, such as Español.
palette-language = Language: { $language }
