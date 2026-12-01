# Music and sound

5 functions of the game's scripts: song, music volume, sound by id. 1 labelled fact, 4 guess; [the index](functions.md) says how to read an entry.

A song name is a string of the form `Name.mp3`. Such names stand only in scripts and in field 50 of the start state of maps; no file or record with such a name exists in the installation (searched over all files).

| function | label | calls |
|---|---|---|
| [FadeMusicVolume](#FadeMusicVolume) | guess | 4 |
| [PlayCharacterMultiMedia](#PlayCharacterMultiMedia) | guess | 6 |
| [PlaySong](#PlaySong) | guess | 178 |
| [PlaySound2D](#PlaySound2D) | fact | 60 |
| [StopSong](#StopSong) | guess | 40 |

<a id="FadeMusicVolume"></a>
### FadeMusicVolume

`FadeMusicVolume(volume, seconds)` · **guess**

Changes the music volume smoothly. Why the label: from the name; the first parameter is 0.3–1, the second 1–7.5.

- `volume`: volume 0–1. Seen: `0.3` 1, `0.5` 1, `1` 1, `0.75` 1.
- `seconds`: time of the change. Seen: `1` 2, `7.5` 1, `3` 1.

No script uses what it returns. Called 4 times in 4 scripts of 2 files.

A call of the game: `FadeMusicVolume(.75, 3)` (`Tower_Dungeon.omp`, script `Song - OnEnd CS`).

See also: `PlaySong`, `StopSong`.

<a id="PlayCharacterMultiMedia"></a>
### PlayCharacterMultiMedia

`PlayCharacterMultiMedia(character, index, value)` · **guess**

Plays an effect with a sound on a character, by number. Why the label: from the name; 6 calls on a two-player map, the parameter is the Overlords `P1_OL` and `P2_OL`.

- `character`: script name of a map character. Seen: `"P1_OL"` 3, `"P2_OL"` 3.
- `index`: number 0–2. Seen: `0` 2, `2` 2, `1` 2.
- `value`: `0.5` in all calls. Seen: `0.5` 6.

No script uses what it returns. Called 6 times in 3 scripts of 1 file.

A call of the game: `PlayCharacterMultiMedia("P1_OL", 0, 0.5)` (`2P_Deathtrap.omp`, script `Heal`).

<a id="PlaySong"></a>
### PlaySong

`PlaySong(song[, seconds][, flag])` · **guess**

Starts music by song name. Why the label: from the name; the same names stand in field 50 of the maps' start state, but no file or record of that name exists.

- `song`: song name of the form `Name.mp3`. Seen: `"Combat_MainTheme.mp3"` 15, `"Wither.mp3"` 11, `"Paladin_Threat.mp3"` 8, `"dwarf_dark.mp3"` 7, 61 values in all.
- `seconds` (optional): a number 0–8: the time of the transition. Seen: `1` 29, `0` 28, `0.5` 18, `5` 12, 11 values in all.
- `flag` (optional): `true` or `false`: repeat (guess). Seen: `true` 67, `false` 44.

No script uses what it returns. Called 178 times in 162 scripts of 28 files.

A call of the game: `PlaySong("Wither")` (`HellsKitchen.omp`, script `KILLKING`).

See also: `StopSong`, `FadeMusicVolume`.

<a id="PlaySound2D"></a>
### PlaySound2D

`PlaySound2D(id)` · **fact**

Plays a sound not tied to a place on the map. Why the label: the parameter is the global identifier of a sound action record in the packs in all 60 calls; that the sound is tied to no place is from the name.

- `id`: global identifier of a sound action. Seen: `1553` 45, `419430531` 4, `419430532` 4, `419430533` 4, 7 values in all.

No script uses what it returns. Called 60 times in 56 scripts of 6 files.

A call of the game: `PlaySound2D(1553)` (`Tower.omp`, cutscene `BUYABLE_CS`, event `Script - Bought Interface SFX`).

<a id="StopSong"></a>
### StopSong

`StopSong(seconds)` · **guess**

Stops the music with a fade. Why the label: from the name; the parameter is a number 1–10.

- `seconds`: time of the fade. Seen: `3` 9, `4` 8, `5` 8, `10` 5, 11 values in all.

No script uses what it returns. Called 40 times in 40 scripts of 17 files.

A call of the game: `StopSong(2)` (`Tower.omp`, script `CS Wizard - OnEnd - Destroy Chars`).

See also: `PlaySong`.
