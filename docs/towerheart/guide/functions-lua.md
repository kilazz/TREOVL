# The Lua standard library

7 functions of the game's scripts: math and table, called through a table field. 7 labelled fact, 0 guess; [the index](functions.md) says how to read an entry.

The names of these functions stand in `Overlord.exe` among the names of the Lua libraries (see [What of Lua the scripts use](functions-language.md)).

| function | label | calls |
|---|---|---|
| [math.cos](#math.cos) | fact | 16 |
| [math.floor](#math.floor) | fact | 25 |
| [math.mod](#math.mod) | fact | 4 |
| [math.random](#math.random) | fact | 10 |
| [math.sin](#math.sin) | fact | 16 |
| [table.getn](#table.getn) | fact | 138 |
| [table.insert](#table.insert) | fact | 78 |

<a id="math.cos"></a>
### math.cos

`math.cos(x)` · **fact** · the standard library of Lua

Cosine. Scripts use it to place characters in a circle. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the math library.

- `x`: angle in radians.

Returns a number. Called 16 times in 13 scripts of 2 files.

A call of the game: `math.cos(Part * i)` (`Tower_Spawnpit.omp`, cutscene `F2_STATE`, event `Circle_01`).

See also: `math.sin`.

<a id="math.floor"></a>
### math.floor

`math.floor(x)` · **fact** · the standard library of Lua

Rounds down. Most often wraps `GetRandomNumber`. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the math library.

- `x`: a number.

Returns a whole number. Called 25 times in 17 scripts of 9 files.

A call of the game: `math.floor(x/10)` (`2P_Plunder.omp`, script `Overlord_Dies`).

See also: `GetRandomNumber`.

<a id="math.mod"></a>
### math.mod

`math.mod(x, y)` · **fact** · the standard library of Lua

Remainder of a division. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the math library.

- `x`: dividend.
- `y`: divisor. Seen: `100` 2, `10` 2.

Returns a number. Called 4 times in 2 scripts of 2 files.

A call of the game: `math.mod(x,10)` (`2P_Plunder.omp`, script `Overlord_Dies`).

<a id="math.random"></a>
### math.random

`math.random([low][, high])` · **fact** · the standard library of Lua

A random number: without parameters from 0 to 1, with two a whole number between them. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the math library.

- `low` (optional): lower bound. Seen: `1` 6.
- `high` (optional): upper bound. Seen: `2` 6.

Returns a number. Called 10 times in 10 scripts of 4 files.

A call of the game: `math.random()` (`SlaveCamp.omp`, script `c_slaves_escape_move2`).

See also: `GetRandomNumber`.

<a id="math.sin"></a>
### math.sin

`math.sin(x)` · **fact** · the standard library of Lua

Sine. Scripts use it to place characters in a circle. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the math library.

- `x`: angle in radians.

Returns a number. Called 16 times in 13 scripts of 2 files.

A call of the game: `math.sin(Part * i)` (`Tower_Spawnpit.omp`, cutscene `F2_STATE`, event `Circle_01`).

See also: `math.cos`.

<a id="table.getn"></a>
### table.getn

`table.getn(t)` · **fact** · the standard library of Lua

Number of elements of a table. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the table library.

- `t`: a table.

Returns a number. Called 138 times in 53 scripts of 9 files.

A call of the game: `table.getn(TAG)` (`Exp - MP Env Rocky Race.prp`, template `MP Coop CU5 noprint`, field 94).

<a id="table.insert"></a>
### table.insert

`table.insert(t, value)` · **fact** · the standard library of Lua

Adds a value to the end of a table. Why the label: a standard function of Lua 5.0; the name stands in `Overlord.exe` among the names of the table library.

- `t`: a table.
- `value`: a value. Seen: `224` 2, `225` 2, `226` 2, `227` 2, 71 values in all.

No script uses what it returns. Called 78 times in 1 script of 1 file.

A call of the game: `table.insert(AnnIDList, 224)` (`Tower.omp`, script `VO - Announce Spool`).
