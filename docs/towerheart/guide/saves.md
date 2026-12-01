# Save slots

A save slot `slotN.osg.tzf` is a zlib stream around one record of the game's list format; its meta table holds
the numbers and flags the scripts read by name. This page gives the layout, what a slot holds and does not hold,
and how the tool reads it: only to lay a map at the stage a player has reached. The tool never writes a slot.

## Where they are

A profile of a player keeps one file per slot, `slot1.osg.tzf` to `slot6.osg.tzf`, and `SaveInfo.osi.tzf`,
the list of the slots. None of them is among the files of the installation that `thcli scan $game --list`
lists, so the lines of this page that read one take a path you give.

## The file

| bytes | content |
|---|---|
| 0 to 3 | the length of the inflated bytes, a little endian u32 (a slot of 662 bytes on disk inflates to 1 180) |
| 4 on | a zlib stream: a two byte head, deflate data, an Adler-32 checksum |

The inflated bytes:

| bytes | content |
|---|---|
| 0 to 3 | a big endian u32, 1 |
| 4 to 7 | `OSG` and a zero byte in a slot, `OSI` and a zero byte in `SaveInfo.osi.tzf` |
| 8 on | a record `(0,70,0,55)`: four class bytes and a list of the game's format (see [records](records.md)) |

The headers of the lists are little endian, as in the packs and the maps. The values inside them are big
endian: the counts, the lengths of the strings, the int32 values. Field 5555 of the record is one byte 1, as in
the console packs (see [installation](installation.md)).

`thcli info <slot>` prints its first bytes: the length, then `78` and the second byte of the zlib head.

## The meta table

Field 20 of the record holds a list whose own field 20 is the meta table of the profile:

| field | content |
|---|---|
| 20 | the names: a count, then each name as a length and its bytes |
| 22 | the values: `{22 count, 23 the values}`, one big endian int32 per name, in the order of the names |
| 23 | `{22 count, 23 0 to count - 1}`: an index, the identity on every slot read |
| 24 | one byte, 0 |

Six slots of one profile, the first made at the start of the game, held 5, 79, 79, 87, 91 and 91 names. The
names are those the scripts give `SetMetaInt`, `GetMetaInt` and `GetMetaBool`:

- the meta ints of the tower: `Buy_Butress`, `Buy_Spire`, `Buy_FireBowl`, `Buy_Walkway`, `Buy_Throne`,
  `Buy_Statue_Throne`, `Buy_Statue_Walkway`, `Buy_Spikes` (-1 when nothing is bought), `TOWER_MANA`,
  `TOWER_HEALTH`, `TOWER_COMMAND`, `COMMAND_PILLAR`, `TO_WORLDSTONE`;
- the layers of the maps by `<map id>@<group>`, as the map states name them: `TOWER@TO_MISTRESS1`,
  `TOWER@TO_CRANE`, `TOWER@TO_FORGE1` to `3`, the `_EMPTY` and `_PRESENT` layers, `SPAWNINGPIT@TO_REDS` and the
  other minion layers. The values are those the rows of the map states use: 1 on, 0 off, -1 as they are. A layer
  is a meta int: a script writes `SetMetaInt("TOWER@TO_JEWEL", 1)`, and over the 37 maps 556 of the 804 sites
  of `GetMetaInt` read a layer (see [maps](maps.md));
- flags that `GetMetaBool` reads: `Tutorial_Conquered`, `D4_SUB5_MAP1_CONQUERED`, `D5_D3_CONQUERED`,
  `Tower_Ann_Forge_TUT_Played`, `title`.

Slots 5 and 6 of that profile differed in two values only: slot 5 had `TOWER@TO_MISTRESS1` 1 and
`TOWER@TO_MISTRESS2` -1, slot 6 the reverse.

## What a slot does not hold

A search of the inflated bytes finds no map state by its name (`S00_Broken` to `S03_Fixed`, `Jewel`), no name of
a stage script, and no banner. The strings of a slot are the meta names above, a creature name (`Fire Beetle`),
an entry point name of the form of the dungeon enemy types of `System.psp` (`DUNGEON_OEP_01`) and the names of
field 57 below.

Field 57 of the record holds records `(87,0,46,0)` `{10 name, 11 level}`: on the fifth slot `FIRE` 1
and 2, `HOLD`, `MINION`, `SHIELD` 1 and 2. Not proven: these are the upgrades of the forge, by their names, and
the layers `TO_FIRE1` and their kin follow them.

The flags `Buy_R_PQ01` to `Buy_V_PQ05` that `GetMetaBool` reads were in none of the slots read: nothing of the
private quarters was bought. What `GetMetaBool` gives for a name the table lacks is not in the files; the scripts
that read such a flag before they set it treat it as false.

A slot holds, at two places, a pair of float32 that follows Default Hit Points of `System.psp` (70/85): 150 and
150 in a slot made with the installed pack, 150 and 300 in a slot of a new game started with the field set to
300, the bytes around the pair the same (gate 4, 2026-11-14). A save loaded later keeps its own pair. Which number
of the pair is the hit points and which the mana is not known (see [system-pack](system-pack.md)).

## How the tool uses a slot

The tool reads the meta table and gives it to a stage of a map: the numbers `GetMetaInt` reads at a site, and
the flags `GetMetaBool` reads (0 false, any other number true). A name the table lacks stays not known. On the
command line:

- `thcli map <file.omp> --stage <script>[,<script>] --save-slot <slot>`: the map laid at that stage with the meta
  ints of the slot; the summary prints them in a line `meta ints`;
- `--ints <name>=<n>[,<name>=<n>]` gives ints by hand, over those of the slot;
- `thcli export ... --map-save-slot <slot>` does the same for the maps an export writes;
- in the application, *Slot...* under *Meta ints* of the Map panel reads a slot.

The ints given by hand show what a slot would give, without one:

```powershell
thcli map "$game\Maps\Tower\Tower.omp" --stage "_S03_Fixed" --ints "TOWER@TO_FORGE1=1,Buy_Throne=3"
```

```text
stage      : _S03_Fixed: 50 entities set, 0 sites read at run time, 0 piece names the map lacks
meta ints  : Buy_Throne=3, TOWER@TO_FORGE1=1; 0 sites a test they leave open may pass by; not given: none
```

The tool refuses a file that:

- states a length past 1 MiB (the six slots read inflate to 1 to 4 KB);
- inflates to another length than it states;
- has deflate data that runs to its last byte, with no checksum behind it;
- does not start with the version 1 and `OSG` (so `SaveInfo.osi.tzf` is refused by its magic);
- has a table whose names and values do not pair up.

The checksum is read where the deflate data ends, not at the end of the file: `SaveInfo.osi.tzf` holds 16 more
bytes behind its stream.

## What is settled and what is not known

Settled: the layout of the file, the meta table and the meaning of its names and values as the scripts use them.

Not known:

- The layout of the rest of the record: where the game keeps anything beyond the meta table, field 57 and the pair
  of floats.
- Which number of the pair is the hit points and which the mana.
- What `GetMetaBool` gives for a name the table lacks.
- `SaveInfo.osi.tzf` beyond its magic.
