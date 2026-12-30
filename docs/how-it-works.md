# What was found out about the game

Addresses are those of the `main.dol` of the European disc, revision 0 (`RNOP01`). The replaced functions are
in [`port/ac.cfg`](../port/ac.cfg).

## The program

- A `main.dol` and 42 REL modules (version 3): the map, the title and one for each puzzle or chapter. They are
  linked and translated ahead of time and recognised by their number when the game loads them
  (`OSLink` `801e728c`, `OSUnlink` `801e74d0`). RVL SDK of 24 February 2009, IOS 53, NW4R, THP films.
- `debugmenu.rel` and `test01.rel` belong to another `main.dol` and are left out.
- **Two halves.** For its anti-aliasing the game draws the upper 230 and the lower 228 lines one after the other.
  The port draws both into one taller buffer and shows them as one picture.
- **Disc reads must not be done at once.** The film player (`8010d158`) starts a read and only then notes
  that one is running. If the answer came first, it waited for ever.

## Pictures the game reads itself

- **What is under the pointer.** Close to an object, the game draws a picture in which every thing has a colour of its
  own, copies it to memory (`800297c4`) and reads the pixel under the pointer (`8002b990`). The port brings that copy
  back two or three pictures late, without waiting for the graphics card. Puzzles 042 and 059 need it fresh.
- Photos and the small pictures of the save files are read the same way.
- **The blur** when the view moves close to something copies each half on its own and reads both as one texture. They are joined
  on the graphics card.

## Puzzles

`8054c478` is the number of the running puzzle (0x64 for none), `[803db124]` its object, with its state at +8 and its
variant at +0x13710. Its result is at `8049aac0` + 0x30 × number: 0 solved, 1 wrong, 2 left, 3 never tried.

`port/app/src/puzzles.rs` says what each puzzle wants of the remote's movement and what to do instead. Some of what
was found:

- Several puzzles count the pictures in which something is dragged, or let go of it if it moves too fast. There the port slows
  the pointer down while A is held.
- Puzzle 071 asks whether something is plugged into the remote. The port says so when the game waits for it.
- Puzzle 055 wants three buttons at once.

## The locks (RAS)

`800c3c6c` waits for the next sign of a lock. Its commands are the entries of the table at `80333d6c`.

- A slanted sign only counts if the remote begins to lean steadily from rest, between 45 and 90 degrees.
- A round sign wants one or two full turns and is then lit for half a turn. The port holds the remote still there.
- Two buttons at once have to come within a few pictures. The port hands them over together.

## Testing without hands

`--hidden --mute` keeps the window off the screen and silent. `--seconds N` ends the program by
itself and writes a picture every second to `data/shots`. `--press "20:A,31:0.5/0.7"` presses buttons
at those seconds (`port/app/src/script.rs`), and with `AC_STEUER=FILE` the program reads steps from a
file while it runs (`port/app/src/steer.rs`).
