# What the tool does not do

- It does not write to the game. Packs, maps and media are opened for reading, and every export goes
  to the folder you name; the installation is never modified, patched or repacked.
- It does not contain the game. No model, picture, sound, map or text of *Overlord* is shipped in the
  archive or the repository; the tool needs an installation you own and reads it in place.
- It is not the publisher's. TowerHeart is not made, endorsed or supported by the publisher or the
  developer of *Overlord*, and the name of the game belongs to its owner. No file of the game is in the
  repository or in the archive: the pictures of `media/` are frames of the tool's window over a copy of
  the game, and the tool reads the copy the user has.
- It edits values and places, not structures. One field of a record or of a map entity is set at a
  time; an entity of a map is moved, copied or taken out in the viewport, a record of a pack only on
  the command line (`thcli lab copy`, `thcli lab remove`); new kinds of records are not made, a script is
  compiled only into the record that already holds one, what refers to a removed entity is left as it is, and an edited file is written
  into a mod folder outside the game, never over a file of the installation. The Format Lab shows
  bytes and names fields; it does not change them.
- It does not export every format it can read back: a record of a kind no exporter handles is written
  as the bytes the pack stores, and the report says so.
- It does not run the game's logic. Scripts are decompiled and listed, never executed. The Cutscenes panel
  plays the tracks of a cutscene on a clock, its cameras and lines; the Lua of an event is shown, not run,
  so the actors stand still.
- It does not need a network connection and sends nothing anywhere.
