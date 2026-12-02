# Lua 5.0.3

The sources of Lua 5.0.3 as released on lua.org, unmodified: the core and
`lauxlib`, without the standard libraries, the interpreter and `luac`.
License: MIT, see `COPYRIGHT`.

It is the compiler of the game's scripts: `th_script` links it to compile an
edited script into the byte code the game runs, and the tests compare what it
writes with what the game stores, so the decompiler is checked against the
compiler that made the scripts. The files are kept as upstream ships them:
this directory is excluded from formatting.
