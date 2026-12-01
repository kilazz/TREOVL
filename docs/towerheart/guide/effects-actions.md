# Effects and actions

An effect is a record of particle types that spawn each other and play sounds; a sound action is a record of
events that each name one sound record. Numbers beside the sound are read as its volume and distances (a guess).
This page says how both are stored, how the templates of the game name them and how `thcli effect` and
`thcli action` show them.

## Where they lie

| record | class | where | count |
|---|---|---|---|
| effect | `(52,0,115,0)` | the namespaces of the packs | 2 576 in 78 packs |
| particle type | `(4,0,115,0)` | inside an effect | 14 799 |
| event | `(8,0,115,0)` | inside a particle type, or inside a sound action | 12 404 in effects, 8 561 in actions |
| sound action | `(176,0,0,4)` | the namespaces of the packs | 1 984 in 101 packs |
| effect link | `(86,7,70,0)` | in the fields of templates | 11 652 |
| sound action link | `(88,7,70,0)` | in the fields of templates | 3 074 |
| the particle map | item 86 of `System.psp` | the cells of the one particle sheet | 95 cells |
| target priority sets | item 71 of `System.psp` | a priority per kind of target | 7 sets |
| action slots | item 78 of `System.psp` | actions and effects of the system pack, by id | 57 slots |

The packs with the most effects are `FXlibrary.prp` (692), `ParticlePack.prp` (681) and `System.psp` (596). The
system pack holds 311 sound actions; a character pack holds its own (`Character Beetle.prp`: 41).

The chunk of both is `[<namespace number>]<group>\<index>`, such as `[15]0\5`. Field 22 is a global id,
`(pack id << 22) | index`; the templates name an effect or an action by that id with a copy of its name, the
scripts an action by the id alone; nothing names one by its chunk. Field 23 is the byte 1 on every effect and
action; not proven: it means "enabled".

## Looking at effects

`thcli effect` takes a pack, or the game root standing for its `System.psp`. Without a name it lists the effects
of the namespaces of the pack, one line each; with a name or a chunk it prints that effect: each particle type
with its fields, the events that spawn other types or play a sound, and the cell of the particle map its sprite is
cut from. The map lies in the system pack: for another pack, `--root` reaches it.

```powershell
thcli effect $game
thcli effect $game Char_Water_Splash
thcli effect "$game\Resources\FXlibrary.prp" "Fire Flies Elf" --root $game
thcli effect $game "[15]0\5" --json
```

```text
[15]0\5            Char_Water_Splash                                92   9 types  10 events
```

```text
effect     : [15]0\5  Char_Water_Splash  (global id 92, flag 1)
types      : 9, next id 12; events 10

  type 5  Walk_Fine Splash Bit  image 40 (u 0.000976562..0.124023 v 0.812988..0.874512)  colour #808080..#ffffff  events 0
       23 lifetime?                    0.8
       25 velocity?                    (0 -7 0)
       29 sizeMin?                     0.4
       52 imageMin                     40
```

A field shows its id, its name and its value; a name followed by `?` is a guess (the JSON says `confidence`), a
field without a name is not known. `imageMin` and `imageMax` carry no `?`: that the field is a cell is a fact,
which of the two is the minimum is a guess (see the table below). A line of the list gives the chunk, the name,
the global id and the counts.

## The effect record

| field | holds |
|---|---|
| 20 / 21 / 22 | chunk / name (1 528 distinct names) / global id |
| 1 | a list: the next free id of a type, then the particle types; 182 effects hold none |

The others hold 1 to 37 particle types. The next id is above every id in use (the editor counts on, holes are
types deleted).

### Particle types

The editor of the game names the properties of a particle type (`Time (s)`, `Size Min`, `Move Mode`, `Image Min`,
`Color Min` ...); the executable keeps that table, but not in the order of the field ids, so most names are matched
by their values alone.

| field | holds | status |
|---|---|---|
| 1 | the id of the type in its effect; events point at it | fact |
| 2, 20 | the name (`Starter` on 1 449 types, any case); 20 repeats 2 | fact |
| 50 | the events of the type | fact |
| 52, 59 | a cell of the particle map, 0 to 94, -1 for none (6 values outside) | the range is a fact; that they are `Image Min` / `Image Max` is a guess |
| 58, 69 | a colour, bytes R, G, B | the colour is a fact; `Color Min` / `Color Max` a guess |
| 21, 24 / 25, 26 / 27, 28 | position, velocity, acceleration, each with a spread | guess |
| 23, 34 | the lifetime and its spread (`Time (s)`, `Time (+-)`) | guess |
| 29, 30 | `Size Min`, `Size Max` | guess |
| 32 | `Move Mode`, 0 to 9 | guess |
| 42 to 47 | angle, angular velocity, angular acceleration, each with a spread (radians) | guess |
| 55 | `Particle Type`, 12 to 17 | guess |
| 56, 57 | `Fade Min`, `Fade Max` | guess |
| 64, 70 | `Far Cull Distance` (40 on most), `Max Cull Distance` (100 on most) | guess |
| 31, 35 to 41, 51, 53, 60 to 63, 65 to 68, 71, 72 | numbers | not matched |

How a particle moves over time is computed by the engine; the files hold only these settings, and the tool does
not play an effect.

### Events

An event of a particle type spawns another type of the same effect (field 50, its id; -1 for none) or plays a
sound. 714 of the ids point at no type, left behind by types deleted in the editor; the tool shows them as they
are.

| field | holds | status |
|---|---|---|
| 1, 2, 20 | id, name (`Event1`, `Spawn Ground` ...), the name again | fact |
| 50 | the id of the type it spawns, -1 none | fact |
| 70 | a sound: `{20 chunk, 21 name}` of a sound record (in every action event, in 4 effect events) | fact |
| 23 | `Start (s)` | guess |
| 54 | `Particles` | guess |
| 61 / 62 | `SFX Frequency` in Hz (-1 none) / its spread; both whole numbers | the type is a fact, the names a guess |
| 63 / 64 | `SFX Volume` / its spread | guess |
| 65 / 66 | `SFX Min Distance` / `SFX Max Distance` | guess |
| 69 | `SFX Priority`, -30 000 to 30 000 in steps of 10 000 | guess |
| 72, 74, 76, 77 | fade time, linear falloff, low pass filter distances | guess |

## The particle map

Every sprite of the game is cut from one sheet: `[PARTICLES]TX\0` "particle_sheet15 copy" of
`System Content1.prp`, 512 x 1024, BGRA, 11 levels. Item 86 of `System.psp` holds its cells: the magic `CPT_`,
then 95 cells of 16 bytes, each the left u, the lower v, the right u, the upper v (v grows downwards), half a texel
inside the edges. 32 cells are 32 texels, 56 are 64, 4 are 128 and 3 are a quarter of the sheet. Item 87, `CPTX`,
holds 88 cells of another layout, for the console build. All 21 406 cell numbers of the particle types that are
not -1 but six lie in 0 to 94.

```powershell
thcli texture "$game\Resources\System Content1.prp" "[PARTICLES]TX\0" "$work\particle-sheet.tga"
```

The particles are drawn by the programs `ParticleT` and `Particle`: the picture of the cell times the colour of
the vertex, the size, turn and colour worked out by the engine before it draws. A heat haze (`HeatDistortion`)
uses `[SYSTEM]TX\17`.

The crowns of trees are not effects: they are meshes of leaf cards (see [models](models.md)). No effect record
describes a crown.

## Sound actions

```powershell
thcli action $game
thcli action $game Overlord_Hit
thcli action "$game\Resources\Character Beetle.prp" "Beetle Walk"
thcli action "$game\Resources\Character Beetle.prp" "[3735]0\2" --root $game --json
```

```text
action     : [3735]0\2  Beetle Walk  (global id 121634819, flag 1)
events     : 3, next id 4; max simultaneous 8; next delay 0.1 s +- 0.05

  event 1  Event1  sound [FIRE_BEETLE]SFX\14  beetwalk01  (Resources/Character Beetle.prp)
           61 soundFrequency?              35000
           63 soundVolume?                 0.9
           65 soundMinDistance?            1.5
           66 soundMaxDistance?            40
```

Each event line gives its sound record and the pack that holds it. The sound is looked up in the pack of the
action, then in the installation (found above the pack, or given by `--root`): 4 451 of the 8 561 action events
name a sound of another pack. `Send Minion Voice` of `System.psp` names 34 lines of
`MinionVoiceData_ENGLISH.pvp` and 8 cries of `System Content2.prp`, none of its own pack. A sound no pack holds
is said so.

| field | holds | status |
|---|---|---|
| 1 | one zero byte (an effect has a list here) | fact |
| 20 / 21 / 22 | chunk / name / global id | fact |
| 40 | the next free id of an event, the events (1 to 42 an action, one action has none), then 20, 21, 22 | fact |
| 40/20 | 1 to 16 on 572 actions: `MaxSimultaneous` | guess |
| 40/21, 40/22 | `NextDelay (s)` and its spread | guess |

The fields of an event are those of the table above. The game's choice among the events of an action (at random,
shuffled or in turn) is not in the files. The sound window of the application lists the events of an action and
plays them: *Play variant* draws one event evenly, *Play all* plays them in order with the delay between them;
both rules are the tool's, and volume and pitch are shown, not applied.

## How templates and scripts name them

| link | holds | where |
|---|---|---|
| effect link `(86,7,70,0)` | the global id and name of an effect, a bone name (4 334 links), an offset | characters (field 117, 10 402 links), objects, destructibles, items, lights |
| sound action link `(88,7,70,0)` | the global id and name of an action | template fields such as 117, 203, 202, 41; 3 066 of 3 074 find their action, 8 point at actions deleted |
| camera shake link `(94,7,70,0)` | `Cam Shake` and seven numbers, no record | 22 links |
| weapon level effect link `(110,7,70,0)` | an effect by id and name, a level name (`Green Lev1`) | field 96 of templates of kind 33 in `System.psp`, 144 links |

The name in a link is a copy: 2 892 of the 3 066 action links that find their record carry its name, and the tool
finds a record by the id. Outside the links, no map, script or template names an effect or an action by its
chunk or its name. The scripts name an action by its id in `PlaySound2D(<global id>)`: 60 calls, 7 ids (1553
"Bought Interface SFX" 45 times in the scripts of `Tower.omp`); see [functions](functions.md).

### The action slots

Item 78 of `System.psp` holds 57 slots, each the global id and name of a record of the system pack (54 actions
such as 279 `Recall Minion`, 300 `Set Rally Flag`, the minion and spell selections, the speech of the minions; 3
effects, `Fire_Small_Outside` and `Cursor` twice), and 12 numbers. Not proven: each slot binds an event of the
engine to its record; which event a slot stands for is not known, the executable names none.

```powershell
thcli action $game --slots
```

## Target priorities

Item 71 of `System.psp` holds 7 target priority sets: for each colour of minion, the Overlord and the others, a
number, its priority as a target by the names of the executable; a column left out means "never".

```powershell
thcli action $game --priorities
```

| id | name | brown | red | green | blue | others | Overlord |
|---|---|---|---|---|---|---|---|
| 4 | Default Target | 1000 | 900 | 800 | 600 | 0 | 700 |
| 5 | Zombies - Overlord, then Minions | 10 | 10 | 10 | 10 | 0 | 100 |
| 6 | Wisp - Minions (BRG) Only | 1 | 1 | 1 | - | 0 | - |
| 7 | Fallen Knight - Minions, then Overlord | 100 | 100 | 100 | 100 | 0 | 10 |
| 8 | Cut Scene Rolling Beast - NPCs Only | - | - | - | - | 1 | - |
| 9 | (its name) Overlord, then Minions | 1 | 1 | 1 | 1 | 0 | 50 |
| 10 | (its name) Overlord Only [Chase] | - | - | - | - | 0 | 100 |

The names of the columns are those of the executable (`Brown/Red/Green/Blue/Overlord Priority`); the column
"others" (field 25) is read from the sets alone. 46 behaviour records of characters name a set (field 32 of
their chase or guard behaviour): the wisp 6, the zombie 5, the fallen knight 7, Khan and the rock giant boss 9,
the dwarf war machine 10, the other 24 the default 4. No template names set 8.

## Export

```powershell
thcli export $game --out "$work\actions" --kind action --search Overlord_Hit --layout flat
thcli export $game --out "$work\effects" --kind effect --search Char_Water_Splash --layout flat
```

An action goes out as a JSON document of its events, each with its sound (chunk, name, the pack that holds it)
and its fields. An effect goes out as the bytes of its record, as the pack stores them.

## What is not known

- The meaning of the particle type and event fields matched by value alone (the guesses above), which of a
  pair is the minimum and which the maximum, and the fields not matched at all. Only the game run with a changed
  number could settle them.
- The byte 23 of effects and actions; the numbers of item 71 (fields 40 and 46, maybe distances) and of item 78.
- How the game picks among the events of an action, and how `MaxSimultaneous` and `NextDelay` work.
- Whether each action slot stands for an event of the engine, and which.
