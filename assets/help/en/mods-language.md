# MODS - Language

<!-- updated for xmsol-rs -->
Languages are plain text files in the [Fluent](https://projectfluent.org/) format. Every language lives in its own folder named after its BCP-47 locale (for example `cs`, `de`, `sr-Latn`) in the `i18n` folder: `i18n/<locale>/xmsol.ftl`. Files must be UTF-8, so every script is supported.

To add a language, copy `i18n/en/xmsol.ftl` to `i18n/<locale>/xmsol.ftl` and translate the text after each `=` sign. Rules:

- The first message, `language-name`, is the name of the language written in that language; it is shown in the language menu.
- Every other message has a key `m-<number>`. The number is the index that the string had in the `.lng` files of the original program (every string in the interface has its own index number), so existing translations map one to one.
- Placeholders are written `{ $arg1 }`, `{ $arg2 }`... in the same order as the `%s`, `%d`, `%u` of the original strings. Keep all of them; the order of the words around them may change.
- Accelerator marks (`&`) are no longer used.
- Line breaks and tabs are written `{ "\u000A" }` and `{ "\u0009" }`.
- Lines starting with `#` are comments.
- A message that is missing in your file falls back to the English text, so a translation can be completed gradually.

The plain-language rules of the Rules window live in a second file, `i18n/<locale>/guide.ftl`, with keys starting `guide-`. Its messages are sentences assembled from parts, so they use Fluent selectors (for example `{ $kind -> [foundation] ... *[other] ... }`) and plural forms. Translate the whole file or none of it: a language without `guide.ftl` shows those rules in English, so a sentence never mixes two languages. The game guides are Markdown files in `help/<locale>/games/`, one per game, named after the game in lower case with other characters turned into `-` (`baker-s-dozen.md`).

Old `.lng` files (Windows ANSI encoding, `number=text` lines) can be converted with the `lng2ftl` tool included in the source code, which also converts the encoding to UTF-8.
