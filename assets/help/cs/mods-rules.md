# Pravidla her

Pravidla všech her jsou popsána v souboru XML (extensible markup language) ve složce `rules`. Můžete si vytvořit a přidat další hry. Stačí vám k tomu libovolný textový editor. Nikdy ale neměňte soubor `standard.xml`. Vytvořte si nový XML soubor, který bude obsahovat jen vaše hry. Složka rules může obsahovat libovolný počet souborů.

Kořenový element XML souboru musí být xmsol (to znamená, že soubor začíná tagem `<xmsol>` a končí tagem `</xmsol>`). Každá hra je reprezentována elementem game.

### Atributy elementu game

- `name` — název hry, povinný atribut, zobrazuje se v seznamu her a v titulku okna
- `decks` — počet balíčků karet, výchozí hodnota je 1
- `autoplay` — povolení automatického přesunu na cílové hromádky, výchozí hodnota je 1
- `pair` — Pokud je hodnota číslo, hráč musí párovat dvojice karet z daným součtem. Další možné hodnoty jsou "suit", "rank", "rankcolor".
- `suit` — omezení balíčku karet jen na určité barvy, hodnota atributu obsahuje znaky s,c,h,d (piky, kříže, srdce, káry)
- `rank` — omezení balíčku karet jen na určité hodnoty, hodnota atributu obsahuje znaky a,2,3,4,5,6,7,8,9,10,j,q,k

Uvnitř elementu game jsou elementy foundation, tableau, cell, stock, reserve, waste. Každý z nich reprezentuje určitý typ hromádky.

### Atributy elementů foundation, tableau, cell, stock, reserve, waste

- `repeat` — počet hromádek, výchozí hodnota je 1
- `lines` — počet řad, číslo od 1 do repeat, výchozí hodnota je 1
- `x` — vodorovná pozice první hromádky, číslo od 0 do 1000, výchozí hodnota je 0 (vlevo)
- `y` — svislá pozice první hromádky, číslo od 0 do 1000, výchozí hodnota je 0 (nahoře), tableau má výchozí hodnotu 320
- `w` — šířka skupiny hromádek (pokud je repeat>1), číslo od 0 do 1000, výchozí hodnota je 1000 (šířka celého okna)
- `h` — výška skupiny hromádek (pokud je repeat>1), číslo od 0 do 1000, výchozí hodnota je 1000 (výška celého okna)
- `count` — počet rozdaných karet, výchozí hodnota je 0, zbylé karty se rozdají na scénu nebo zůstanou v talónu
- `max` — nejvyšší povolený počet karet na jedné hromádce, výchozí hodnota je 255 (neomezeně)
- `show` — nejvyšší počet zobrazených karet (používá se v Klondike 3)
- `autoplay` — automatický přesunu karet z této hromádky, výchozí hodnota je 1
  - `0` — zakázán
  - `1` — povolen (ale lze zakázat v možnostech)
  - `base` — poslední karta nebude z hromádky odebrána, dokud na ní lze umístit kartu z libovolné jiné hromádky, pravidlo pro hodnotu následujících karet musí být rank, up nebo down
- `deal` — jak jsou karty rozmístěny při kliknutí na talón, výchozí hodnota je 1
  - `číslo` — počet karet, které se odeberou z talónu a rozdají
  - `fill` — karty se automaticky přesouvají z talónu na volná pole
  - `gaps` — všechny karty kromě hotových řad se znovu rozdají, aby za každou hotovou řadou bylo jedno volné pole
  - `bottomtotop` — na každé hromádce se přesune nejspodnější karta navrch hromádky
  - `max` — z talónu se na každou hromádku doplní tolik karet, aby hromádka byla plná (aby se počet karet rovnal hodnotě atributu max)
  - `start` — na začátku hry během rozdávání dává karty na toto pole, pokud to pravidla umožňují (atribut deal není u talónu, ale u cílového pole)
  - `start1` — podobné jako start, ale na každou cílovou hromádku umístí nejvýše 1 kartu
  - `start_col` — podobné jako start, ale cílové hromádka musí být ve stejném sloupci jako hromádka, kam by se karta rozdala
- `fill` — automatický přesun karet z této hromádky na prázdná pole, hodnota je počet přesouvaných karet
- `redeal` — kolikrát je povolen redeal (nové rozložení karet z talónu), hodnota inf znamená neomezeně
- `shuffle` — může být jen u elementu stock, pokud je hodnota rand, zamíchá karty během redeal
- `dir` — směr rozložení hromádky, hodnoty jsou left, right, up, down, no, výchozí hodnota pro element tableau je down, pro ostatní elementy je no
- `spacing` — relativní vzdálenost mezi hromádkami, výchozí hodnota je 100
- `prev` — index nebo směr předchozí hromádky, tento element zároveň musí obsahovat element prev, hodnota je buď číslo nebo left,right,up,down, výchozí hodnota je left
- `hide` — některé karty jsou otočeny, že je vidět rub (zadní strana) karty, výchozí hodnota je 0, talón má výchozí hodnotu all
  - kladné číslo - počet obrácených karet vespod každé hromádky
  - záporné číslo - počet viditelných karet navrchu každé hromádky, ostatní karty jsou obrácené
  - `all` — všechny karty jsou obrácené
  - `odd` — na každé hromádce se střídají viditelné a obrácené karty, nejspodnější je obrácená
  - `even` — na každé hromádce se střídají viditelné a obrácené karty, nejspodnější je viditelná
- `onhid` — jaké karty lze přesunout na otočenou (skrytou) kartu, hodnota je buď any (jakákoli) nebo k (král). Pokud atribut není definován, karta se automaticky otočí vrchní stranou nahoru (kromě talónu).
- `shape` — jakým způsobem jsou karty rozdány nebo jak jsou hromádky rozmístěny, výchozí hodnota je left
  - `incr` — každá další hromádka obsahuje o 1 kartu více
  - `decr` — každá další hromádka obsahuje o 1 kartu méně
  - `incr2` — každá další hromádka obsahuje o 2 karty více
  - `decr2` — každá další hromádka obsahuje o 2 karty méně
  - `pyramid` — hromádky jsou uspořádány ve tvaru pyramidy, každý řádek obsahuje o 1 hromádku více než předchozí řádek, řádky se překrývají a proto je každá karta blokována dvěma kartami z následujícího řádku, karty se proto musejí odebírat od posledního řádku směrem nahoru
  - `braid` — hromádky jsou uspořádány ve tvaru copu, na lichých řádcích je 1 karta, na sudých řádcích jsou 2 karty, řádky se překrývají
  - `bind` — sudé řádky jsou posunuty o půl karty doprava, řádky se překrývají
  - `left` — na všech hromádkách je stejný počet karet, na hromádkách směrem zleva může být o 1 kartu více (pokud celkový počet karet není dělitelný počtem hromádek)
  - `right` — stejný počet karet, směrem zprava může být o kartu více
  - `center` — stejný počet karet, uprostřed může být o kartu více
  - `side` — stejný počet karet, po obou stranách může být o kartu více
  - `first` — stejný počet karet kromě první hromádky, na které může být méně karet
  - `last` — stejný počet karet kromě poslední hromádky, na které může být méně karet
- `under` — hromádka je zablokovaná (nelze z ní odebrat kartu), pokud na jiné hromádce jsou nějaké karty
  - `waste` — odpad musí být prázdný
  - `next` — první hromádka z následujícího elementu musí být volná
  - `next+1` — druhá hromádka z následujícího elementu musí být volná
- `under2` — stejný význam jako under; používá se v případě, že potřebujete zadat dvě hodnoty

### Text uvnitř elementů foundation, tableau, cell, stock, reserve, waste

Může obsahovat více slov oddělených mezerami.

**Hodnota první karty:**

- `a` — eso
- `2`
- `3`
- `4`
- `5`
- `6`
- `7`
- `8`
- `9`
- `10`
- `j` — kluk
- `q` — královna
- `k` — král
- `no` — Volné místo nelze zaplnit
- `rand` — náhodná
- `rand+1` — náhodná+1
- `base` — stejný základ
- `anyrank` — libovolná
- `king4` — nejdříve krále a pak cokoli
- `ak` — eso nebo král

**Barva následujících karet:** <!-- updated for xmsol-rs -->

- `anysuit` — libovolná
- `suit` — stejná
- `diffsuit` — různá
- `color` — stejná barva, červená nebo černá
- `alter` — střídání červené/černé

**Hodnota následujících karet:**

- `anyseq` — libovolná
- `noseq` — Nelze přidávat další karty
- `rank` — stejná hodnota
- `down` — klesající
- `up` — rostoucí
- `updown` — nahoru nebo dolů
- `down2` — klesající liché nebo sudé
- `up2` — rostoucí liché nebo sudé
- `updown2` — nahoru nebo dolů, liché nebo sudé
- `updownequ` — nahoru nebo dolů nebo stejná
- `osmosis` — v předchozí hromádce je karta se stejnou hodnotou
- `synch` — Předchozí hromádka musí být plná
- `lower` — menší
- `higher` — větší
- `upequ` — nahoru nebo stejná
- `downequ` — dolů nebo stejná
- `cont` — cyklicky

**Barva první karty:** <!-- updated for xmsol-rs -->

- `spade nebo s` — piky
- `club nebo c` — kříže
- `heart nebo h` — srdce
- `diamond nebo d` — káry
- `red` — srdce nebo káry
- `black` — piky nebo kříže
- `hdcs` — srdce, káry, kříže, piky (v tomto pořadí, pokud repeat=4)
- `hsdc` — srdce, piky, káry, kříže
- `cdhs` — kříže, káry, srdce, piky
- `anycolor` — libovolná

**Přesun skupiny karet:**

- `group` — ano
- `all` — najednou 13 karet
- `nogroup` — ne
- `noempty` — musí zůstat alespoň jedna karta
- `anygroup` — libovolná sekvence
- `pilegroup` — celá hromádka libovolné sekvence
- `fillempty` — na prázdné pole
- `anygroupfreecell` — libovolná sekvence pokud jsou volná pole

**Přesun jen z:**

- `stock` — talón
- `reserve` — rezerva
- `tableau` — scéna
- `waste` — odpad
- `foundation` — cílové pole
- `cell` — pole

**Výchozí pravidla:**

- `foundation` — a up suit
- `tableau` — down
- `reserve` — no noseq
- `stock` — no noseq
- `waste` — stock
- `cell` — no

### Elementy

- `out` — pravidla pro přesun karet pryč z tohoto pole
- `same` — pravidla pro přesun karet z jiného pole stejného typu
- `prev` — pravidla pro předchozí pole (osmosis nebo synch)
- `init` — pravidla pro rozdání karet na začátku hry

### Poznámky ke slovům

<!-- updated for xmsol-rs -->

- Slova lze kombinovat v libovolném pořadí, například `<tableau>alter down group</tableau>`. Dvě slova, která nastavují stejnou vlastnost (například `up` a `down`), nelze použít současně; soubor je pak ohlášen jako soubor s překrývajícími se pravidly. Neznámá slova jsou ohlášena jako chyba s číslem řádku a sloupce.
- Slova pro typ pole (`stock`, `reserve`, `tableau`, `waste`, `foundation`, `cell`) omezují, odkud lze karty přesouvat. V textu elementu pole znamenají "přesun jen z" těchto hromádek, uvnitř elementu `<out>` znamenají "přesun jen na" tyto hromádky.

### Příklad

<!-- updated for xmsol-rs -->

Kompletní definice hry. Toto je hra Freecell ze souboru `standard.xml`: čtyři cílová pole od vodorovné pozice 590, osm hromádek na scéně, na které se karty ukládají se střídáním barev (výchozí směr je `down`), a čtyři volná pole v řadě široké 400 jednotek.

```xml
<xmsol>
  <game name="Freecell">
    <foundation repeat="4" x="590"/>
    <tableau repeat="8">alter</tableau>
    <cell repeat="4" w="400"/>
  </game>
</xmsol>
```
