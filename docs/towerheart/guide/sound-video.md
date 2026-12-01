# Sound and video

The sounds of the game are plain WAVE (and two MP3) files inside records of the packs, the dialogue lines are
loose MP3 files and the videos are BIK files. This page says where each lies and how `thcli` reads and exports
them. Nothing of the audio has to be deciphered: the work is in finding it and in the record around it.

## Where they lie

| where | form | count |
|---|---|---|
| records `(0,0,161,0)` of the packs, chunk `[NS]SFX\n` | a WAVE or MP3 file inside the record | 6 515: 5 788 sounds and 727 voices, in 120 packs |
| `Resources/MinionVoiceData_<LANGUAGE>.pvp` | packs whose sound records are the voices of the minions | 5 packs |
| `Language/<LANGUAGE>/<scene>/<scene>@<line>@<take>.mp3` | loose MP3 files, the spoken lines | 1 964 files in 39 folders (only `ENGLISH` is installed) |
| `Video/*.bik` | BIK videos | 17 files, 235 353 628 bytes |

The catalog names them by kind: `sound` (5 788), `voice` (727), `speech` (the loose MP3 lines) and `video`.
`thcli catalog $game --kind sound --search <text>` finds a sound and its pack.

How loud a sound plays and how far it carries are not in the sound record; the sound actions that name it hold
numbers matched by their values alone to the labels `SFX Volume` and `SFX Min Distance` / `SFX Max Distance` the
executable keeps, a guess (see [effects-actions](effects-actions.md)). How the game picks among the events of an
action is not known.

## Looking at a sound

`thcli sound` takes a pack and a sound record by its chunk, or by its name, or a loose MP3 file alone.

```powershell
thcli sound "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]SFX\10"
thcli sound "$game\Resources\Character Overseer.prp" FieldLoopDying
thcli sound "$game\Resources\MinionVoiceData_ENGLISH.pvp" "[MINIONVOICE_BASIC_ENG]SFX\0" --json
thcli sound "$game\Language\ENGLISH\D1_AMBIENT\D1_AMBIENT@100@10.mp3"
```

```text
sound      : FieldLoopDying  ([OVERSEER]SFX\40)
pack       : D:/Games/Overlord/Resources/Character Overseer.prp
source     : FieldLoopDying.wav
fields     : 20, 21, 100, 19, 1
container  : wav
codec      : PCM 16 bit
rate       : 44100 Hz
channels   : 1  (mono)
frames     : 179 755
duration   : 4.07608 s
loop       : 0 .. 97253
bytes      : 359 706
```

A name need not be unique in a pack (117 pairs of records of one pack share one); the chunk always is. The
application plays a sound with its waveform and its loop.

## The sound record

Three layouts, field ids in order:

| layout | records |
|---|---|
| `20, 21, 100, 19, 1` | 5 202 |
| `20, 21, 100, 101, 19, 1` | 1 286 |
| `20, 21, 100, 104, 19, 1` | 27 |

| field | holds |
|---|---|
| 20 | the chunk |
| 21 | the name (`beet_hop01`) |
| 100 | the name of the source file (`beet_hop01.wav`); its extension matches the data on every record; the name without it equals field 21 on 6 500 |
| 101 | -1 on 1 284 records, 1 on the 2 MP3 records |
| 104 | 0 on 27 records, never beside 101 |
| 19 | -1, the end of the fields |
| 1 | the payload: field 30 the size of the file, field 31 the file |

The file starts at byte 9 of field 1 and ends where the record ends, its size in field 30. There is no loop flag,
volume, priority or distance in the record.

## The audio inside

- 6 513 files are WAVE, 2 are MP3 (`mumbling` and `mumblingBG` of `CS Paladin Main.prp`). The container is read
  from the data, not from field 100.
- WAVE codecs: PCM 16 bit (5 513 files) or IMA ADPCM 4 bit (1 000; blocks of 1 024 bytes on 979).
- 6 480 are mono, 33 stereo. Rates: 48 000 Hz (4 209), 24 000 (2 208), 44 100 (79), 32 000 (13), 22 050 (4).
- A loop is a standard `smpl` chunk of the WAVE file, in 81 files: 68 hold one loop, 13 an empty chunk. Every loop
  starts at frame 0; its end is the last frame played. 59 loops run to the end of the clip, 8 stop 2 or 3 frames
  short, one is a real part: `FieldLoopDying` loops frames 0 to 97 253 of 179 755. The other chunks sound editors
  left behind (`LIST`, `fact`, `cue ` ...) are passed by.
- The longest sound is `WizardAudioTrack`, 189.59 s.

The loop of `FieldLoopDying` does not meet at a quiet point: its end jumps far from its start. The player of the
application fades the seam over about 6 ms with the frames after the end; the data is not changed.

## Voices

The five `.pvp` packs hold the voices of the minions, one pack per language: 163 records in `ENGLISH`, 141 each in
`FRENCH`, `GERMAN`, `ITALIAN` and `SPANISH`, all PCM 16 bit, mono, 24 kHz. Every one keeps the namespace
`[MINIONVOICE_BASIC_ENG]`, also the translated ones; 186 names of lines in all, 118 of them in all five packs. The
minion lines the actions of `System.psp` name lie in `MinionVoiceData_ENGLISH.pvp`.

## Dialogue lines

The spoken lines of the story are loose MP3 files, all 48 kHz mono, about 8 710 s in all. The name is
`<scene>@<line>@<take>`; `line` and `take` are not always numbers (the take is a tag such as `JES` or `ALT` in
`Tower_Titles`), and the folder may differ in case from the scene of the name. The folder name is the key that
ties a line to its text in the string tables; see [texts](texts.md). The `.8ld` files beside them are those string
tables, ciphered, not audio.

## Video

The 17 videos in `Video/` are the attract mode, the intro, the endings, the titles, the start loop and the
loading loop. All are 1280 x 720, without alpha.

```powershell
thcli video "$game\Video\Attract.bik"
thcli video "$game\Video\New_Game.bik" --json
thcli video "$game\Video\Attract.bik" --frame 100 "$work\attract-100.tga"
```

`thcli video` prints the size, the frame rate, the frames, the duration and the audio track (its rate and
channels); `--frame` writes one decoded frame as a TGA picture, the first frame being 0.

The first 44 bytes of a file are a header the tool reads without decoding:

| offset | holds |
|---|---|
| 0 | `BIK` and a version letter (`i` on all 17) |
| 4 | the file size minus 8 |
| 8 | the frame count (again at 16) |
| 12 | the size of the largest frame |
| 20, 24 | width, height |
| 28, 32 | the frame rate as a fraction |
| 36 | video flags: 0 on all |
| 40 | the number of audio tracks: 1, or 0 on `Loading_Loop.bik` |

The frame rate is not 30: `10 000 000 / 333 333` on 15 files, `5 000 000 / 166 833` (29.97) on `New_Game.bik`,
`25 / 1` on `Title_amBX.bik`. The rate and channels of the sound are only in its track: 44 100 Hz on 10 files and
48 000 on 6, stereo but on `Attract.bik`. A sound packet covers several frames (in `Attract.bik` only 885 of 1 178
frames carry samples). The 17 files hold 7 762 frames, 260.17 s.

| file | frames | seconds | sound |
|---|---|---|---|
| `Attract` | 1 178 | 39.267 | 44 100 x 1 |
| `Ending_C10` ... `Ending_C60` | 182 to 438 | 6.067 to 14.600 | 44 100 x 2 |
| `Ending_Jester`, `Ending_Rose`, `Ending_Velvet` | 560, 423, 562 | 18.667, 14.100, 18.733 | 44 100 x 2 |
| `Loading_Loop` | 240 | 8.000 | none |
| `New_Game` | 1 109 | 37.004 | 48 000 x 2 |
| `Start_Loop` | 661 | 22.033 | 48 000 x 2 |
| `Title_Developer`, `Title_Game`, `Title_Publisher` | 158, 676, 150 | 5.267, 22.533, 5.000 | 48 000 x 2 |
| `Title_amBX` | 210 | 8.400 | 48 000 x 2 |

## Export

```powershell
thcli export $game --out "$work\sounds" --kind sound --search beetdeath01
thcli export $game --out "$work\sounds-stored" --kind sound --search FieldLoopDying --audio-format stored
thcli export $game --out "$work\voices" --kind voice --search Attack01 --layout flat
thcli export $game --out "$work\lines" --kind speech --search D1_AMBIENT@100@10
thcli export $game --out "$work\video" --kind video --search Title_Publisher
```

- `--audio-format wav` (the default) writes PCM 16 bit, the ADPCM and MP3 decoded, a loop as one `smpl` chunk in
  front of the data; `stored` writes the file as the record holds it, the extension from its data. A sound file is
  named by field 21; two of one name get a suffix.
- `--video-format png-sequence` (the default) writes `<name>_0000.png` upwards and `<name>.wav` of the sound
  track, the sound placed by its time with silence in the gaps; a cancelled run keeps the pictures and writes no
  sound. `mp4` writes one MP4 file (MPEG-4 part 2 pictures, AAC sound) where the build carries the encoders, and
  says so where it does not. `Title_Publisher` has 150 frames (`thcli video "$game\Video\Title_Publisher.bik"`);
  the export above writes them as pictures in about ten seconds on one machine.

## What is not known

- What fields 101 and 104 of a sound record mean. Not proven: 101 names the data format (-1 WAVE, 1 MP3), though
  5 229 WAVE records lack it with no pattern of pack, codec or rate; 104 marks sounds played as a stream (all 27
  are 48 kHz PCM, long ambience loops and cutscene tracks among them).
- The executable keeps no table of property names for the sound record.
