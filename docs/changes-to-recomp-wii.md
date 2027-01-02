# Changes to recomp-wii

The folder `recomp-wii` is [adriadam10/recomp-wii](https://github.com/adriadam10/recomp-wii) 0.2.0
(commit `a7fa39b`), changed in December 2026 and January 2027:

- `recomp`: relocatable modules (REL) are linked and translated ahead of time
- `hw`: a FIFO of the graphics chip's own, apart from the processor's; HID2 for every thread; a late
  sound buffer is waited for instead of being played as silence; a disc read is never answered before
  the game has noted that it began
- `gx`, `render`: a picture drawn in two halves, one below the other, is put together; two copies made one
  below the other are joined on the graphics card; copies the game reads itself are brought to its memory,
  late and without waiting where that will do; a copy of the picture leaves a mark in memory, so that data the
  game loads again over it is not overwritten by the old copy
- `library`: compiles the game's library for arm64 Android too, with the NDK's libraries; and on Android itself, with
  the Rust compiler that is made for musl, started by musl's loader
- `input`, `render`: a game played by pointing (mouse, stick, arrow keys and fingers move the pointer); tilt and
  horizon as the console's library reports them; touch controls for a game without Galaxy's pictures, of which
  only those the game needs are shown; a menu button; a test window beside the screen
- `hw`: the graphics commands run on a thread of their own, as the console's graphics processor runs beside its processor, and what the
  game writes to the command pipe is gathered (`WII_GX_THREAD=0`: as before). The game's thread waits for it where the console's would.
  The pixel engine's two interrupt flags read as 0, as on the console: a handler that wrote back what it read lost the other interrupt
  `settle_graphics` has everything run that waits, before a hook announces a copy that the game reads itself
- `render`: frames between the game's own for a game of 30 a second: given up only when the game waits for the drawing, each a fixed step
  after the last, none where a film fills the screen's rate. Flat pieces in the other half of the picture, or of another button at the same
  place, are not taken for the ones before; a camera that jumps from standing still is a cut
- Left out: nothing but `.git` and `target`; `CLAUDE.md`, a link to `AGENTS.md` there, is a copy here

To see them all: `git diff --no-index` between a clone of the original at that commit and this folder.
