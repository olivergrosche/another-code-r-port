# Another Code: R Port

An unofficial native version of *Another Code: R – A Journey into Lost Memories* (Wii, 2009) for
Windows and Android. It is a static recompilation: the game's PowerPC code is translated to Rust and
compiled for your device, and the graphics commands are drawn with Vulkan. There is no emulator in it.

**There are no game files here.** You need a disc image of your own copy, and the game is
translated on your own device. This project is not connected with Nintendo or CING.

## What it adds

- Sharp pictures up to 2160 lines, and full screen
- **No Wii Remote needed.** Keyboard, gamepad and, on Android, touch: each of them alone has every button and
  the pointer. The mouse has nearly all of it
- **Puzzles without waving.** What wanted the remote turned, shaken, stood up or even something plugged
  into it can be done by dragging, with a stick or with a button. The menu shows how, for the puzzle
  you are in
- Two buttons at once, for the locks, may be pressed one after the other
- **60 pictures a second**, if you want: "Smoother motion" in the menu draws a picture between each two of the game's 30. It is off at first
- Double game speed, if you want
- The game in English, French, German, Italian or Spanish, by your system's language. The port's own menu is in English and German

On Windows a start window comes first, with the settings and the controls; it can be turned off. In the game, the settings are in the menu: `F2`, both sticks held pressed, or the ≡ button on Android.

## Status

This is a first version, and **the game has not been played to its end yet**. Expect a bug here and there.
Tried so far:

- The start, the first area, talking, saving, loading and photos
- 21 puzzles that need more than a click, and all 13 kinds of RAS lock, each started on its own and solved
- It runs at 30 pictures a second, like the original, or shows 60 with "Smoother motion"

| | Tried on |
| --- | --- |
| Windows 11 | AMD Radeon RX 7600M XT |
| Android 16 | RedMagic Astra 2 (Adreno 840, with the Turnip driver) |

Known limits:

- There is a black strip, less than a hundredth of the width, at the right edge of the picture.
- In the puzzle where Ashley lifts something heavy for Matthew, the one version that was tried always
  ended with "too heavy". It is not known whether the game means it so.
- With "Smoother motion" the game answers a little later, about one picture of its 30. It works at game speed 1× only, and at least
  two puzzles stay at 30: the one with the red and the blue lamp, and the one with the turning gears. It has not been
  tried on screens with more than 60 pictures a second on a PC. On Android it stops at 60.
- The picture stays 16:9. Other screens have bars.
- Other phones and tablets have not been tried. Graphics chips other than Adreno use the device's own driver.

Save often, and in more than one file.

## What you need

- 64-bit Windows 10 or 11, a processor with AVX2 (2013 or newer) and a graphics card with Vulkan 1.3
- About 7 GB of free space
- A disc image of the **European** version, game code `RNOP01`, as `.rvz` or `.wia`

The Japanese version does not work: its image is refused.

`.iso`, `.wbfs` and `.ciso` images are encrypted. [Dolphin](https://dolphin-emu.org) converts them
to `.rvz` ("Convert File"). Or put your console's common key into the folder `data` as
`common-key.bin`; it is not included here.

## Playing on Windows

1. Download the zip from the [releases](https://github.com/olivergrosche/another-code-r-port/releases),
   unpack it into a folder of its own and start `anothercode.exe`.
2. Choose your disc image, or drop it on the window.
3. Wait some minutes. The game's files are copied and its code is built for your PC. If you have
   no Rust compiler 1.100 or newer of the `x86_64-pc-windows-gnu` kind, one is downloaded from rust-lang.org (140 MB) and removed
   afterwards.

Later starts show the start window; Enter or A on a gamepad starts the game (there it must be one that Windows takes for an Xbox gamepad). Everything of yours is in the folder `data` next to the
program: the game, your saves (`nand`), the settings (`optionen.ini`) and `log.txt`. `data/code` and
`data/game` come from your game: do not share them.

| | Keyboard | Mouse | Gamepad (Xbox names) |
| --- | --- | --- | --- |
| Pointer | arrow keys | move | right stick; the left one too where there is nowhere to walk |
| Choose (A) | Space, Enter, E | left | A, RB, RT |
| Back (B) | Escape, Backspace | right | B |
| Walk | W, A, S, D | hold an arrow at the edge | left stick, D-pad |
| Tilt | Ctrl + W, A, S, D | hold the middle button and move | LT + left stick |
| Shake | F | middle and right button | LB |
| DAS (+) | Tab | symbol at the lower right | Menu |
| − | Q | | View |
| 1, 2 | 1, 2 | side buttons | X, Y |
| D-pad | W, A, S, D | | D-pad |
| The port's menu | F2 | | both sticks, held for a second |

The mouse alone has no − and no D-pad. A few of the locks want them, so keep the keyboard near.

**Touch** (Android): tap and drag on the picture; a finger that lies there is a held A. To walk, hold an arrow.
The other buttons only appear where a puzzle or a lock needs them. Tilt is held and drawn to a side.

**A new version**: close the game and copy the files from the new zip over the old ones. The folder `data`, with your game and your saves, stays.

## Playing on Android

You need an arm64 device of about 2021 or newer (Cortex-A78, ARMv8.2) with Android 12 or newer and Vulkan 1.3, and about 7 GB of
free space in addition to the image.

1. Copy your disc image to the device, preferably into the `Download` folder.
2. Download the `.apk` from the [releases](https://github.com/olivergrosche/another-code-r-port/releases) on the device and install it. Android
   will ask you to allow your browser to install apps.
3. Start the app and choose the image. The app copies the game files and builds the game on your device. To do this it downloads the
   Rust compiler from rust-lang.org (150 MB), which it removes afterwards. On the tablet we tested, this took about two minutes. Please keep the app open until it is done.
   You can then delete the image from the device.

Later starts go straight into the game. After an app update, the game may have to be built again.
Your saves are in `Android/data/io.super7.anothercode/files/nand`. **Android deletes them if you uninstall the app.**

## Building

You need [Rust](https://rustup.rs) 1.100 or newer and a C compiler: MinGW-w64 `gcc` on the path for the
`x86_64-pc-windows-gnu` toolchain, which was used here, or the Visual Studio Build Tools for `-msvc`.

```sh
git clone https://github.com/olivergrosche/another-code-r-port
cd another-code-r-port/port
cargo build --release
```

The program is `port/target/release/anothercode.exe`. Copy it into a folder of its own before you start
it: it keeps the game and your saves next to itself, and `cargo clean` would delete them. For Android, see
[port/android/README.md](port/android/README.md).

## How it is made

| Folder | What is in it |
| --- | --- |
| `port/ac.cfg` | The addresses of the game's functions that the port replaces |
| `port/code` | Translates the game's program and its modules and builds the library with them |
| `port/app` | The program: start, controls, help for the puzzles, speaker, menu |
| `port/android` | The Android app around it |
| `recomp-wii` | The recompiler and what replaces the console, with changes for this game |
| `docs/how-it-works.md` | What was found out about the game |

Most comments in `port` are in German.

## Thanks and licence

This port stands on the work of others:

- [recomp-wii](https://github.com/adriadam10/recomp-wii) and
  [lo12-recomp](https://github.com/adriadam10/lo12-recomp) by adriadam10: the recompiler, the
  runtime and the example this port follows. The folder `recomp-wii` is version 0.2.0 (`a7fa39b`)
  with [our changes](docs/changes-to-recomp-wii.md).
- [FaceShip](https://github.com/tangerineturtle1/Faceship) by tangerineturtle1, which recomp-wii comes from
- [wiikit](https://github.com/vs-sr-dev/wiikit), [Dolphin](https://dolphin-emu.org) and
  [libadrenotools](https://github.com/bylaws/libadrenotools)
- The app icon is "key-round" from [Lucide](https://lucide.dev), recoloured
  ([ISC and MIT licence](docs/licences/lucide.txt))
- The start window is set in Alegreya Sans by Juan Pablo del Peral ([licence](docs/licences/alegreya-sans.txt)), the title in Delius by Natalia Raices
  ([licence](docs/licences/delius.txt)).
  Its picture is drawn by code and shows nothing from the game

The port was largely written by an AI (Claude), directed and play-tested by a human.

Licence: [GPL-3.0-or-later](LICENSE).
