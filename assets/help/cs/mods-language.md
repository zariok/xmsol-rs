# Jazyky

<!-- updated for xmsol-rs -->
Jazyky jsou prosté textové soubory ve formátu [Fluent](https://projectfluent.org/). Každý jazyk má vlastní složku, která se jmenuje podle jeho kódu BCP-47 (například `cs`, `de`, `sr-Latn`), ve složce `i18n`: `i18n/<kód>/xmsol.ftl`. Soubory musí být v kódování UTF-8, takže lze použít libovolné písmo.

Nový jazyk přidáte tak, že zkopírujete soubor `i18n/en/xmsol.ftl` do `i18n/<kód>/xmsol.ftl` a přeložíte text za každým znakem `=`. Pravidla:

- První zpráva, `language-name`, je název jazyka napsaný v tomto jazyce; zobrazuje se v menu Jazyk.
- Ostatní zprávy mají klíč `m-<číslo>`. Číslo je pořadové číslo textu v souborech LNG původního programu (každý textový řetězec má přiřazeno unikátní číslo), takže stávající překlady lze převzít.
- Zástupné symboly se píší `{ $arg1 }`, `{ $arg2 }`... ve stejném pořadí jako `%s`, `%d`, `%u` v původních řetězcích. Všechny musí zůstat zachovány, slova kolem nich můžete přeskládat.
- Zkratky s `&` se už nepoužívají.
- Konec řádku a tabulátor se zapisují `{ "\u000A" }` a `{ "\u0009" }`.
- Řádky začínající znakem `#` jsou komentáře.
- Chybějící zpráva se zobrazí anglicky, takže překlad lze dokončovat postupně.

Staré soubory LNG (kódování Windows ANSI, řádky `číslo=text`) lze převést nástrojem `lng2ftl`, který je součástí zdrojových kódů a také převede kódování do UTF-8.
