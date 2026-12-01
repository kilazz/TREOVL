# Editing maps

How `lab set`, `lab copy`, `lab remove` and `lab add` change the entities of a map, what each writes, and what
the game was seen to take. The edits: a field, a position, a turn, a copy, a removal, a new entity from a
template. Every gate of a map was played on the Tower, `Maps/Tower/Tower.omp`. The scripts of a map have a page
of their own ([edit-scripts](edit-scripts.md)); what a map holds is told in [maps](maps.md).

## An entity and how it is named

An entity is a record of the entity list of a group of the map (item 21, the groups in its field 20, the
entities of a group in its field 32). The forms name it by `--entity` with its id (field 10, unique in its map)
or its script name (field 12; many entities carry none). A walk names it by its group and script name:

```powershell
thcli lab get "$game\Maps\Tower\Tower.omp" --walk "21/20/#'BASE'/32/#'PQ_BLOCKER_01'/20"
```

The fields the edits touch:

| field | what | value |
|---|---|---|
| 10 | the id | a number |
| 11 | the template, by its global id | a number |
| 12 | the script name | a text |
| 20 | the position | `x,y,z` |
| 21 | the rotation, a quaternion | `x,y,z,w` |
| 22, 23 | the navigation cell: twice x and twice z, rounded down | follows the position |
| 41 | the seed byte; no structure piece or item carries one | 0 to 255 |
| 60 | the cell of a structure piece: x / 4, z / 4, y / 3, rounded down | follows the position |
| 61 | the quarter turns of a structure piece about y, 0 to 3 | a number |

## A field of an entity: `lab set <root> <map.omp> --entity`

```text
thcli lab set <root> <map.omp> --entity <id|name> --field <path> --value <text> | --value-file <f> --out <copy> [--json]
```

```powershell
thcli lab set $game Maps/Tower/Tower.omp --entity 33554756 --field position --value "308.541779,168.083282,255.352905" --out "$work\Tower.moved.omp"
thcli lab get "$work\Tower.moved.omp" --walk "21/20/#'BASE'/32/#'PQ_BLOCKER_01'/20"
thcli lab set $game Maps/Tower/Tower.omp --entity PQ_BLOCKER_01 --field 21 --value "0,0.707106781,0,0.707106781" --out "$work\Tower.rot.omp"
thcli lab set $game Maps/Tower/Tower.omp --entity PQ_BLOCKER_01 --field 41 --value 7 --out "$work\Tower.seed.omp"
```

It writes a copy of the map. A new position sets the navigation cell 22 / 23 where the record carries it
(`recomputed : 22 609 -> 617`), and the cell 60 of a structure piece. A field the record lacks is put in at the
place every record of its family stores it (the fourth line above prints "put in : the record lacked the field;
it went in at place 10, behind field 40" for the seed of the rubble); a field the family never carries is
refused (a seed on a structure piece or an item). A list typed field is refused.

**Seen in the game, gate 1 (2026-10-08):** the stair rubble `PQ_BLOCKER_01` (entity 33554756) moved 4 units
along x into the walkway in front of the throne: on a new game the rubble stood moved, and the Tower loaded
without a fault. That file left the navigation cell as it was (the game did not object; 137 entities of the
installed maps carry a stale pair); the tool now sets the cell with the position, as it did for the copy of gate
2 and the torch of gate 3. The post load script of the Tower (item 36) holds `Destroy("PQ_BLOCKER_01")` behind the
flags of the mistresses; a later save was not played with either file.

**Not played in the game:** a rotation of an object or a prop, a seed, any field put into an entity but the turn
of a structure piece below.

## A structure piece

A structure piece (the walls, floors and fixtures of a map, kind 80) turns by field 61, its quarter turns about
y; a rotation set on a piece that carries no field 21 is written there ("written as : field 61"), on one that
carries it both are set, and a turn that is no whole quarter turn about y is refused. The piece turns about its
position, which is the corner of its block, not the middle of its model:

```powershell
thcli lab set $game Maps/Tower/Tower.omp --entity 33554446 --field 61 --value 1 --out "$work\Tower.turned.omp"
thcli lab set $game Maps/Tower/Tower.omp --entity BLOCK_025 --field rotation --value "0,0.707106781,0,0.707106781" --out "$work\Tower.turned2.omp"
```

Both lines write the same change: the throne `ThroneRoom_ThroneBroken_025` (entity 33554446) given one quarter
turn, the file of the same size. To turn a piece in place its position has to move too (p' = c + R (p - c) about
the middle c of its model), as two requests of one batch of a recipe ([mods](mods.md)).

**Seen in the game, gate 3 (2026-10-29):** the throne with field 21 put in and 61 set to 1, and again with 61
alone: both times the Tower loaded and the throne was gone from the room. Its mesh lies 57 units from the corner
of its block, so a quarter turn swung it out of the room, as the viewer of the tool shows it. So the game turns
a structure piece by field 61; whether it reads field 21 of a piece at all is not known.

## A copy of an entity: `lab copy <root> <map.omp> --entity`

```text
thcli lab copy <root> <map.omp> --entity <id|name> [--position <x,y,z>] [--id <id>] [--keep-name] --out <copy> [--json]
```

```powershell
thcli lab copy $game Maps/Tower/Tower.omp --entity 33554756 --position "306.541779,168.083282,255.352905" --out "$work\Tower.copy.omp"
```

It writes a copy of the map with the entity copied at the end of the list of its group:

- the id: the next free id of the map, one above the highest id of its records (here 33560316), or `--id`; an id
  in use is refused. The entities, spawn groups, cameras, cutscenes, bodies and scripts of a map draw their ids
  from one sequence, and no field stores the next one;
- the position given (the place of the original unless given), with the navigation cell or the cell of a
  structure piece following it;
- no script name unless `--keep-name`: a second entity with the name of the first would answer to the scripts
  that name the first;
- every other field as stored.

**Seen in the game, gate 2 (2026-10-25):** the rubble copied two units along x (2 165 278 to 2 165 359 bytes,
the list of `BASE` 563 to 564 entities): on a new game two piles of rubble stood by the fire statues. **Not
played in the game:** a copy that keeps its script name, a copy of a structure piece.

## An entity taken out: `lab remove <root> <map.omp> --entity`

```text
thcli lab remove <root> <map.omp> --entity <id|name> --out <copy> [--json]
```

```powershell
thcli lab remove $game Maps/Tower/Tower.omp --entity 33554446 --out "$work\Tower.removed.omp"
```

It writes a copy of the map without the entity; the entities behind it in its list take their numbers again.
What refers to the entity by id or by name is listed and left as it is: for the throne, 16 references (11
scripts of item 25, the chunk of item 36, 4 script events of the cutscene body `BUYABLE_CS`). The game's own
maps leave such references dangling too.

**Seen in the game, gate 2 (2026-10-25):** the rubble, the throne and its base `ThroneRoom_ThroneBaseBroken_024`
taken out in one recipe (1 039 entities left, 2 164 640 bytes): the Tower loaded, the rubble and the throne were
gone, and the dangling names in 11 scripts and the chunk of item 36 did not stop the load. Where the throne
stood the Overlord still could not walk; where the rubble stood the way was free. The four invisible blockers
beside the throne taken out as well left the way blocked. Not proven: the game walks on the meshes of the
structure pieces present, and the throne base was the floor there, so the spot has no floor and acts as a wall.
A removal meant to clear a way may need a floor there.

## A new entity from a template: `lab add`

```text
thcli lab add <root> <map.omp> --template <global id|name> --position <x,y,z> [--group <name>] [--rotation <yaw,pitch,roll>] [--seed <0..255>] [--id <id>] --out <copy> [--json]
```

```powershell
thcli lab add $game Maps/Tower/Tower.omp --template "Forge Torch" --position "310.5,168,262" --out "$work\Tower.torch.omp"
```

It writes a copy of the map with a new entity at the end of the entity list of a group (`BASE` unless `--group`
names one; a group the map lacks is refused). The template is named by its global id or its name (an ambiguous
name lists the ids). The record:

- the class bytes from the class of the template (one entity class per template class; a template class no
  entity of the game was placed from is refused);
- the id, the template, the position, the navigation cell, the rotation (`--rotation` in degrees, the identity
  otherwise; on a structure piece the quarter turns 61 and the cell 60) from the request;
- every other field that more than half of the entities of its class carry, with the value at least half of them
  hold. For the torch: `10 11 20 21 22 23 24 40 42`, 73 bytes, the fields of the nine torches of the forge in
  their order.

Refused: a spawner (its field 42 names the entity it belongs to), a logic entity, a point light (every one
carries its own light block), and the classes of fewer than four records or with a field every record carries
that nothing fills: 27 of the 59 entity classes of the game, 32 classes (75 709 of the 89 782 entities) have a
rule.

**Seen in the game, gate 3 (2026-10-29):** the `Forge Torch` (template 163579186 of `Structures Tower -
Rooms.prp`) placed at (310.5, 168, 262), entity 33560316, the map 2 165 278 to 2 165 359 bytes: on a new game
the torch stood on the walkway, and the game loaded and played. **Not played in the game:** another family
than objects (a structure piece, a prop, an item, a zone), a rotation or a seed given, a group other than `BASE`,
a map other than the Tower.

## Stages, structure states and meta ints

These are no values a form sets. The state of a structure piece (which model of the list of its template it
shows) is set while the game runs, by the `SetState` calls of the scripts of the map; the meta ints those
scripts read are set by `SetMetaInt` and kept in the saves. The tool reads a map at a stage, at a state or with
ints given (`map --stage`, `--ints`, `--save-slot`, and the same options of `export`; see [maps](maps.md)). To
change what a piece shows, change the script that sets it ([edit-scripts](edit-scripts.md)) or the list of
states of its template by a walk ([edit-records](edit-records.md)); neither is played in the game for a state.
The scripts name the pieces they set by their script names, so a copy without its name and an entity placed from
a template are reached by no `SetState` of the map.

## In a recipe

The same edits are lines of `mod recipe --set` ([mods](mods.md)): `entity=<id> <field> <value>`, `copy
entity=<id> [position=<x,y,z>] [id=<id>] [keep-name]`, `remove entity=<id>`, `add template=<global id>
position=<x,y,z> [group=<name>] [id=<id>] [rotation=<x,y,z,w>] [seed=<n>]` (the rotation of a recipe is the
quaternion, not degrees). The recipe keeps the id each copy and each new entity took, so a replay gives the same
ids.

## What is settled and what is not

- Settled (gates 1 to 3): the game loads a map with an entity moved, copied, taken out, placed from a template,
  and a structure piece turned by field 61; the lists numbered again and the recomputed cells are taken;
  dangling script names of a removed entity do not stop the load.
- Not known: whether the game reads field 21 of a structure piece; what the 16 byte tail and the head of a map
  are read for (the writer copies both); what of a map changes on a save made before the edit, beyond the gates,
  which were played on a new game (the scripts of gates 5 and 9 on a loaded save).
