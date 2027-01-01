# Agent notes

## What this is

Tom is an app for macOS, Windows and Linux that turns speech into text, with [TinyASR](https://github.com/dkaraush/tinyasr)
or a bigger model that the user chooses. It takes dictations and writes down meetings, in English and Tanglish, with the Tamil
in English letters. It lives in the menu bar or next to the clock. **Low memory use is the point of the app**, so measure
before and after a change, on a Mac with `scripts/measure.sh`.

## Where things are

- `crates/tom-core`: everything that needs no microphone, window or system. Most tests are here.
- `crates/tom-system`: what Tom needs from the system. `mac`, `windows` and `linux` have the same functions. Code that two
  systems share is beside these folders.
- `crates/tom-window`: the window, drawn with [egui](https://github.com/emilk/egui) and a painter of our own, which needs no
  graphics processor.
- `crates/tom`: the program.
- `crates/tom-engine`: a second program for the bigger models.
- `third-party/tinyasr`: a copy of TinyASR's source. Don't change it. `scripts/vendor-tinyasr.sh` fetches it again.

## How it works

The same program runs in several ways, each in its own process. `crates/tom/src/main.rs` picks one:

- **No arguments:** the waiting app (`waiting_app.rs`). It is always running, so it never loads a model, opens the microphone
  or shows a window.
- **`--dictate en|ta`:** one dictation (`dictation.rs`). It saves the text, pastes it and exits. `--beside-meeting` leaves
  room for the badge of the meeting.
- **`--meeting en|ta`:** one meeting (`meeting_recording.rs`). It records the microphone and everything the computer plays,
  and saves each sentence as soon as it is recognised. A slow model may need long after the stop, and the next meeting can
  start meanwhile.
- **`--window`:** the window. Closing it ends the process.
- **`--mcp`:** the connection to one coding agent (`agent_connection.rs`), as the agent's MCP server. The agent starts it and
  keeps it open, and there may be many, so it never loads the voice.
- **`--speak <id>`:** one message of an agent (`speech.rs`). `--say <text>` says any text while agents may speak, to hear how the
  voice reads it.
- **`--voice`:** turns a text into sound for the one that speaks (`voice.rs`), and has ended before the sound begins.
- **`--transcribe <file> en|ta|<model>`:** writes down a video or another recording (`media_transcription.rs`). `--times` adds the
  times of the sentences, and `--json` those of the words. `--mcp` starts it for an agent, with a line for every percent.
- **`--update` and `--install-update`:** look for a new version, download it and put it in place (`update_process.rs`).

Dictations and meetings show a small badge (`badge.rs`). It must never take the focus, or the text is pasted into nothing. The
window changes the settings in its own process, and tells the waiting app about it. That passes the news on to a meeting.

The waiting app starts the others and talks to them through their standard input and output, one line per message
(`helper_event.rs`). Dictations and meetings stop when their input closes, and then say `writing` after every piece that their
model has done. The waiting app ends one that doesn't say so within half a minute, because its microphone may still be on, and
later one that says nothing for an hour. Don't use something that any program can send to, such as distributed
notifications: any app could then make Tom record.

Recording has its own process because only the end of a process gives all of its memory back.

On a Mac, `--dictate` and `--meeting` refuse to run unless Tom started them (`helper::require_started_by_tom`), so that other
programs can't simply use the microphone through Tom's permission. It won't stop a program that is written to get around it.
The hardened runtime and `Resources/Tom.entitlements` are there for the same reason.

`recogniser.rs` uses the model that the user chose for the language (`Settings::usable_model`). TinyASR runs inside the
dictation or meeting process (`tiny_asr.rs`). The bigger models need
[transcribe.cpp](https://github.com/handy-computer/transcribe.cpp), which can crash or run out of memory, so they run in
`tom-engine`. `engine_process.rs` starts it, sends it the sound (`engine_pipe.rs`), and starts another one if it dies or hangs.
On one core of a processor, Whisper needs 40 s for 10 s of sound, so the time limit is for each run of the model and not for a
piece of sound. It is five minutes, because two meetings at once take twice as long on a slow computer. In a meeting, a piece
that fails twice becomes "[…]", and Tom goes on recording.
Four habits of these models need care in `engine.rs`:

- They write invented sentences when nobody speaks, so a voice detector comes first.
- They sometimes repeat themselves until they run out of room. Then the engine tries both halves of the sound, and writes
  "[…]" for a part that still fails.
- Whisper and Parakeet sometimes skip a whole sentence and report no error. `missed_speech.rs` compares the words with the
  voice, and then the engine tries both halves too.
- Whisper only says when a sentence starts and ends. `word_times.rs` works out the times of its words, which
  `piece_recogniser.rs` needs to join two pieces.

`tom --file recording.wav en|ta` prints the text of a recording. It runs the same code as a live dictation, so use it to test
without a microphone. With the id of a model, such as `cohere-2-nano`, it uses that one.

`--transcribe` is for long recordings, and its times have to be right:

- `section_cutter.rs` cuts the recording into sections of about a minute, and four of them are written at once, with one copy of
  the model. The bigger models take one at a time, because each run uses the whole graphics processor. Only one recording is
  written down at a time on a computer, whoever asks.
- `media_file.rs` reads the sound with [Symphonia](https://github.com/pdeljanov/Symphonia), and `resampler.rs` turns it into 16 kHz.
  Symphonia doesn't know about cuts in a video, or the silence that most encoders put before the sound, 44 ms on an iPhone. Players
  leave both out. So `video_index.rs` reads them from the index of the file, and `media_timeline.rs` puts the sound where a player
  has it. It also fills gaps and leaves out overlaps, which clips have that were joined without encoding them again. But it only
  believes a time that the next three seconds agree with: many recorders note down a clock that jitters, and following every time
  cut words out of their sound.
- `video_index.rs` also hides the pictures from Symphonia, which would read every byte of them, and tells it how long a download
  that stopped early should have been. Otherwise, it wouldn't read such a file at all.
- When more than about a second is damaged or cut off, the answer has to say so. `next_part` in `media_file.rs` then fails, but only
  after everything that could be read.
- TinyASR assumes that it writes every word 0.32 s after hearing it. In Tamil that is too much, and the words came 0.2 s too early.
  `tiny_asr.rs` sets the right number, only for `--transcribe`. Dictations and meetings don't show times that exact.
- `time_error` in `speech_model.rs` is how far off a model usually is, and decides which one Tom takes when nobody chose. Measure it
  for a new model.

The waiting app starts `--update` once a day, and `--install-update` when nobody has used Tom for ten minutes (`updater.rs`). On a
Mac, that process copies and checks the new app while the old Tom still runs. Then it waits until the old one has ended, exchanges
the two and opens the new one. It only takes an app that fulfils the designated requirement of the running one, so it has to be
signed with the same certificate. On Windows, it runs the installer. On Linux, Tom only tells the user, because packages need their
password. `TOM_RELEASES` is the address of another list of releases, but only together with `TOM_HOME`.

If an update fails after the old Tom has ended, that one is opened again with `--update-failed=` and the reason, tells the user, and
waits a day.

**Old versions depend on what newer ones look like**, and nobody can change them any more. So these must stay as they are: the files
of a release, with `Tom.app` at the top of the disk image, its bundle identifier and its signature; the arguments after an update and
those in `Tom.iss`; and `--speak`, `--transcribe` and the file of the messages, because on a Mac the connection of an agent outlives
an update. On Windows, the old version waits for the installer, which has to close it before it changes a file, and may only end
with 0 if everything worked.

Agents don't need the waiting app. It only looks whether any are connected on Windows, where the installer ends them. Their processes
read the settings again for every message, and leave a list of messages for the window, which looks for a new one every second.
Everybody waits for a lock before speaking. Nothing is said while an app uses the microphone: a call would hear it, and a dictation
or a meeting would write it down.

The voice is Phonon (`voice_files.rs`). It decodes its sound in the same thread. With the second thread that it has for this, the
peak was 90 MB higher. `word_pieces.rs` replaces the `tokenizers` crate, which would have added 2.4 MB to the program. Compare the
two on a lot of text before you change it. The crates of the voice only have fast code for Intel and AMD if it is turned on for
the whole program, which would then not start on older processors. So there, it takes a few seconds until the voice begins.

In `tom-core`:

- `agent_talk.rs` holds what agents are told, and refuses what nobody wants to listen to. `agent_transcription.rs` does the same for
  recordings. Agents read those texts in every conversation, so keep them short. `agent_server.rs` speaks their protocol, in its
  versions with and without a handshake.
- `piece_recogniser.rs` hears long speech in pieces, and `piece_cutter.rs` cuts them, between sentences if it can. TinyASR's
  memory grows with the length of the audio it gets: a clip of 52 seconds peaked at 218 MB whole and at 131 MB in pieces.
- `meeting_track.rs` gives the sentences of one side their times. Sound can arrive late, but never too early.
  `meeting_text.rs` puts both sides in order and leaves out what the microphone picked up from the speakers.
- `call_watcher.rs` notices when a call ends, and `silence_watcher.rs` when nobody has spoken for ten minutes. A model can be far
  behind, so sound that still waits for it never counts as silence. Try a change of that rule with the simulation in its tests.
- `tanglish.rs` writes Tamil in English letters. `known_words.txt` lists words with a fixed spelling, mostly English words that
  TinyASR writes in Tamil letters. `tamil_spelling.rs` spells the rest by sound.
- `volume.rs` makes quiet speech louder. TinyASR doesn't do that itself, and at 25 dB below the test recordings it got 56% of
  the English words wrong, against 7% now.
- `vocabulary.rs` replaces the mistakes that the user listed, and `correction.rs` finds new ones in what the user corrected.
  `dictionary.rs` knows ordinary words, so that "Will" in the vocabulary doesn't change every "will". `hints.rs`, in the
  program, tells TinyASR which words to listen for. Measure before you change `lean`: a little more, and TinyASR writes words
  that nobody said.
- `storage.rs` says where the files are, and replaces them in one step, one process at a time. The lines of a meeting are never
  changed. What the user corrected is in a file beside them, because the recording may still be adding lines.
- `speech_model.rs` lists the models, each with a fixed version and a checksum. The window downloads them (`models.rs`), and
  `file_download.rs` continues a download that was interrupted. Only the voice detectors come with the app. Before you add a
  model, run it through the pipeline with `--file`, also with quiet speech and noise, and write down its mistakes and memory.

## Look

The window has the look of The Dev Labs, like the VS Code extensions: the colours, the corners and the Geist typeface are in
`theme.rs`, the building blocks in `components.rs`. Don't use egui's own buttons and lists.

- The user chooses the accent colour. It only marks what is active, so buttons and text stay neutral.
- The logo is `Resources/logo.svg`. The window replaces its orange with the chosen colour. `scripts/build-icons.py` turns it and
  the icons of the window into `shapes.rs`, and `cargo run -p tom-window --example draw_icons` draws the app's icons from that.
- `Resources/thedevlabs.svg` is the mark of The Dev Labs, as on their website. Its colour stays.
- `TOM_PICTURES=<folder> cargo test -p tom-window` saves a picture of every page.

## Things to know

- **Set `TOM_HOME` whenever you try Tom.** It gives the copy a folder of its own. Without it, you change somebody's real
  dictations, and close the Tom that they are using. Cargo sets it for `cargo run` and `cargo test`.
- **Don't give TinyASR other build options.** Its sums come out a little differently, and so do some texts.
  `rust-toolchain.toml` fixes the compiler for the same reason.
- A shortcut can be one modifier key. `lone_keys.rs` waits a moment, to tell ⌘C from a held ⌘.
- TinyASR takes one language per recording, which is why each language has its own shortcut. The Tamil model also knows
  English. The English model doesn't know Tamil.
- TinyASR sometimes finds no words in clear speech, mostly Tamil. `tiny_asr.rs` then tries a simpler search.
- Windows and Linux record each output on its own, and a call may be on another one than the usual. `system_sound.rs` records
  all that are in use, and adds them up.
- Alt alone opens the menu of many apps, and would take the focus away from where the text goes. So Tom presses a key that
  doesn't exist while the user holds Alt (`Keys::take_menu_key`). On Linux, it first looks whether the key really is Alt: others
  have the Compose key there. On GNOME and KDE, a Tom that reads the keyboards itself can't press any.
- The dictated text stays on the clipboard. Putting the old contents back lost text when a paste failed, and copying a large
  picture took hundreds of megabytes.
- The first use of a bigger model takes a few seconds, because the graphics processor needs its code prepared. The window does
  that right after the download (`engine_process::prepare`).

### macOS

- Don't animate the badge. Any animation makes macOS redraw the screen without a pause, and during a meeting that took a
  quarter of a processor core. It changes in steps instead.
- macOS ties permissions and the login item to the app's signature. Without `TOM_SIGN_IDENTITY`, every build loses them, and
  macOS refuses the new build until the user removes the old entry from the list in System Settings. Releases are signed with a
  self-signed certificate called Tom, which is valid until December 2046. Never replace it: everyone would have to allow
  everything again, and no installed Tom would take an update any more. It is in the login keychain of the maintainer, and in the
  secrets of the GitHub environment `release`, which only tags starting with v can use.
- Since macOS 27.3, pressing ⌘V for the user needs System & App Protection Override. macOS gives a process the same answer
  about permissions for as long as it lives, so Tom starts a new one (`--permissions`) to ask.
- Without permission to record system audio, macOS delivers silence and no error. A meeting warns when other apps play sound
  and it hears none.
- Tom 0.6 kept its settings in the preferences of macOS. `earlier_settings.rs` copies them at the first start.

### Windows

- The installer isn't signed, so Windows warns people about it.
- Which number Windows gives a key depends on the layout, so `shortcuts.rs` remembers it when a key goes down.
- Windows draws nothing of a minimised window. What happens outside the window comes as an event of its own (`run.rs`).
- Look up microphones on a thread of their own. They need another kind of COM than a window, and the window then doesn't open.
- The engine for the bigger models comes ready-made, and needs three files of Microsoft's C++ runtime beside it. There is none
  for ARM, so on such computers Windows translates the whole app.

### Linux

- On X11, Tom sees every key. On Wayland it can't, so `shortcuts/mod.rs` picks one of three ways: it reads the keyboards
  itself, if the user is in the group `input`; it asks the desktop to watch some keys; or the user lets the desktop run
  `tom press en`. The window says which one it is.
- Desktops report a held key in their own ways. GNOME repeats it, and says nothing when Super is let go first. `held_key.rs`
  makes one press and one release of that.
- Pasting is Shift+Insert, because that also works in terminals. On Wayland the user has to allow it.
- The badge uses X11 on Wayland too. There, an app can't place a window itself.
- Build the packages with `scripts/package-linux.sh`, which uses an old distribution. What is built on a new one doesn't run
  on older ones.

## Commands

```bash
scripts/check.sh                  # style, lints and tests, as GitHub runs them
scripts/build-app.sh              # build/Tom.app, on a Mac. Needs CMake.
scripts/package.sh                # the app and dist/Tom-<version>.dmg
scripts/package-linux.sh          # all packages for Linux. Needs Docker or Podman.
scripts/package-windows.sh        # the installer, in Git Bash
scripts/smoke-test-mac.sh dist/Tom-<version>.dmg
scripts/smoke-test-update-mac.sh build/Tom.app    # Tom updates itself from a small server. The one above also does this.
scripts/smoke-test-linux.sh debian:13
scripts/smoke-test-windows.ps1
```

GitHub's Windows machines have no sound card, so the last one doesn't dictate there. With one, add `-HasSound`.

## Release

1. In a pull request, raise the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and give the version its
   own heading in `CHANGELOG.md`.
2. After the merge, tag the commit on `main`: `git tag v0.7.0 && git push origin v0.7.0`.

GitHub Actions then builds all packages, tries them on every system in `.github/workflows/ci.yml`, and publishes them with the
text from the changelog. It stops if the tag isn't the version of the app.

**Tom installs a release by itself on everybody's computer within about a day.** It finds the files by their names,
`Tom-<version>.dmg` and `Tom-<version>-windows-x86_64.exe`, so these must stay as they are.
