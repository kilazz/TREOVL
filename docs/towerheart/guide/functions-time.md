# Timers, time and random numbers

5 functions of the game's scripts: enable a map timer, session time, random number. 3 labelled fact, 2 guess; [the index](functions.md) says how to read an entry.

A timer is a record of map item 30; its hook starts scripts. It is the main way to delay an action or to repeat it.

| function | label | calls |
|---|---|---|
| [GetRandomNumber](#GetRandomNumber) | fact | 76 |
| [GetRandomNumberRound](#GetRandomNumberRound) | fact | 120 |
| [GetSessionTime](#GetSessionTime) | guess | 12 |
| [GetWorldTime](#GetWorldTime) | guess | 4 |
| [SetTimerEnabled](#SetTimerEnabled) | fact | 1331 |

<a id="GetRandomNumber"></a>
### GetRandomNumber

`GetRandomNumber(low, high)` · **fact**

Returns a random fractional number between the bounds. Why the label: the result is compared with fractions (`< 0.6` with bounds 0 and 1) and rounded by `math.floor`.

- `low`: lower bound. Seen: `0` 50, `1` 17, `7` 2, `12` 2, 9 values in all.
- `high`: upper bound. Seen: `1` 42, `100` 5, `3` 3, `12` 2, 17 values in all.

Returns a number. Called 76 times in 63 scripts of 21 files.

A call of the game: `GetRandomNumber(0,3)` (`ElfMain.omp`, script `_mm_elves_immune_announce`).

See also: `GetRandomNumberRound`, `math.random`.

<a id="GetRandomNumberRound"></a>
### GetRandomNumberRound

`GetRandomNumberRound(low, high)` · **fact**

Returns a random whole number between the bounds, inclusive. Why the label: in 116 calls the result indexes a table from 1 to `table.getn(table)`; it is compared with whole numbers 1–5.

- `low`: lower bound. Seen: `1` 120.
- `high`: upper bound. Seen: `7` 3, `4` 1.

Returns a whole number. Called 120 times in 56 scripts of 10 files.

A call of the game: `GetRandomNumberRound(1, 4)` (`Tower_Dungeon.omp`, script `Song - OnEnd CS`).

See also: `GetRandomNumber`.

<a id="GetSessionTime"></a>
### GetSessionTime

`GetSessionTime()` · **guess**

Returns the time of the current game session in seconds. Why the label: from the name; called only on two-player maps, the result is compared with 12 and 61.

Returns a number. Called 12 times in 8 scripts of 4 files.

A call of the game: `GetSessionTime()` (`2P_Deathtrap.omp`, script `TimerEveryMinute`).

See also: `GetWorldTime`.

<a id="GetWorldTime"></a>
### GetWorldTime

`GetWorldTime()` · **guess**

Returns the world time in seconds. Why the label: from the name; four calls in one script, the result is compared with 26, 50, 74, 1502.

Returns a number. Called 4 times in 1 script of 1 file.

A call of the game: `GetWorldTime()` (`2P_RockyRace.omp`, script `Patrol`).

See also: `GetSessionTime`.

<a id="SetTimerEnabled"></a>
### SetTimerEnabled

`SetTimerEnabled(timer[, enabled])` · **fact**

Turns a map timer on or off; a timer that is on runs scripts through hook 23/30. Without the second parameter it turns the timer on. Why the label: the first parameter is a record item 30 of the same map in 1259 of 1320 literal strings; 886 hooks sit on map timers.

- `timer`: name of a map timer. Seen: `"GNARL1"` 15, `"TIMER_SECOND_TICK"` 12, `"CONTINUE3"` 10, `"CONTINUE4"` 10, 642 values in all.
- `enabled` (optional): `true` or `false`. Seen: `true` 703, `false` 608.

No script uses what it returns. Called 1331 times in 938 scripts of 36 files.

A call of the game: `SetTimerEnabled("GNARL4")` (`SlaveCamp.omp`, script `b_timerGnarl4_on`).

See also: `GetSessionTime`.
