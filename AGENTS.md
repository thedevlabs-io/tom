# Agent notes

## What this is

Tom is a menu bar app for macOS that turns speech into text, with [tinyasr](https://github.com/dkaraush/tinyasr) or a bigger
model that the user chooses. It takes dictations and writes down meetings, in English and Tanglish, with the Tamil in English
letters. **Low memory use is the point of the app**, so measure before and after a change with `scripts/measure.sh`.

## How it works

The same executable runs in several ways, each in its own process. `Sources/Tom/main.swift` picks one:

- **No arguments:** the menu bar app (`MenuBarApp.swift`, `StatusItem.swift`). It is always running, so it never loads a
  model, opens the microphone or shows a window.
- **`--dictate en|ta`:** one dictation (`Dictation.swift`). It saves the text, pastes it and exits. `--beside-meeting`
  leaves room for the badge of the meeting.
- **`--meeting en|ta`:** one meeting (`MeetingRecording.swift`). It records the microphone and, through a Core Audio tap
  (`SystemSound.swift`), everything the Mac plays. It saves each sentence as soon as it is recognised.
- **`--window`:** the window (`Sources/TomWindow`). Closing it ends the process.
- **`--engine`:** one of the bigger models (`Engine.swift`), for a dictation, a meeting or a recording.

Dictations and meetings show a small badge (`DictationBadge.swift`, `MeetingBadge.swift`), which needs a running
`NSApplication`. The badge must never take the focus, or the text is pasted into nothing. The window changes the settings in
its own process, so the badge and the menu bar icon watch for that (`Settings.whenLookChanges`).

The menu bar app starts the others and talks to them through their standard input and output, one line per message
(`HelperEvent.swift`). Dictations and meetings stop when their input closes. Don't use distributed notifications for this:
any app could then make Tom record.

Recording has its own process because tinyasr keeps most of its memory after `tinyasr_free`. In a test, one process grew
from 85 MB to 115 MB over ten dictations.

`--dictate` and `--meeting` refuse to run unless Tom started them (`Helper.requireStartedByTom`), so that other programs
can't simply use the microphone through Tom's permission. It won't stop a program that is written to get around it. The
hardened runtime and `Resources/Tom.entitlements` are there for the same reason.

`Recogniser.swift` uses the model that the user chose for the language (`Settings.usableModel`). tinyasr runs inside the
dictation or meeting process (`TinyASR.swift`). The bigger models need
[transcribe.cpp](https://github.com/handy-computer/transcribe.cpp), which can crash or run out of memory, so they get a
process of their own. `EngineProcess.swift` starts it, sends it the sound (`EnginePipe.swift`), and starts another one if it
dies or hangs. Four habits of these models need care in `Engine.swift`:

- They write invented sentences when nobody speaks, so a voice detector comes first.
- They sometimes repeat themselves until they run out of room. Then the engine tries both halves of the sound, and writes
  "[…]" for a part that still fails.
- Whisper and Parakeet sometimes skip a whole sentence and report no error. `MissedSpeech.swift` compares the words with the
  voice, and then the engine tries both halves too.
- Whisper only says when a sentence starts and ends. `WordTimes.swift` works out the times of its words, which
  `PieceRecogniser.swift` needs to join two pieces.

`--file recording.wav en|ta` transcribes a 16 kHz mono recording and prints the text. It runs the same code as a live
dictation, so use it to test without a microphone. With the id of a model, such as `cohere-2-nano`, it uses that one.

`Sources/TomCore` has everything that can be tested without a microphone or a window:

- `PieceRecogniser.swift` hears long speech in pieces, and `PieceCutter.swift` cuts them, between sentences if it can.
  tinyasr's memory grows with the length of the audio it gets: a 52 second clip peaked at 218 MB whole and at 131 MB in
  pieces.
- `MeetingTrack.swift` gives the sentences of one side their times. `MeetingText.swift` puts both sides in order and
  leaves out what the microphone picked up from the speakers.
- `CallWatcher.swift` notices when a call ends.
- `Tanglish.swift` writes Tamil in English letters. `KnownWords.swift` lists words with a fixed spelling, mostly
  English words that tinyasr writes in Tamil letters. `TamilSpelling.swift` spells the rest by sound.
- `Volume.swift` makes quiet speech louder. tinyasr doesn't do that itself, and at 25 dB below the test recordings it got
  56% of the English words wrong, against 7% now.
- `Vocabulary.swift` replaces the mistakes that the user listed, and `Correction.swift` finds new ones in what the user
  corrected. `OrdinaryWords.swift` asks the Mac's dictionary, so that "Will" in the vocabulary doesn't change every "will".
  `Hints.swift` tells tinyasr which words to listen for. Measure before you change `lean`: a little more, and tinyasr writes
  words that nobody said.
- `DictationHistory.swift` and `MeetingStore.swift` keep the text in `~/Library/Application Support/Tom`. The lines of a
  meeting are never changed. What the user corrected is in a file beside them, because the recording may still be adding
  lines.
- `SpeechModel.swift` lists the models, each with a fixed version and a checksum. The window downloads them
  (`ModelsModel.swift`), and `FileDownload.swift` continues a download that was interrupted. Only the voice detectors come
  with the app. Before you add one, run it through the pipeline with `--file`, also with quiet speech and noise, and write
  down its mistakes and memory.

## Look

The window has the look of The Dev Labs, like the VS Code extensions: the colours, the corners and the Geist typeface are in
`Theme.swift`, the building blocks in `Components.swift`. Don't use standard forms and lists.

- The user chooses the accent colour. It only marks what is active, so buttons and text stay neutral. Views take it from
  their environment (`@Environment(\.accent)`).
- The logo is `Resources/logo.svg`. `scripts/draw-icon.swift` makes the app icon from it, and `MenuBarGlyph.swift` draws it
  for the menu bar. The window replaces its orange with the chosen colour.
- `Resources/thedevlabs.svg` is the mark of The Dev Labs, as on their website. Its colour stays.

## Things to know

- A shortcut can be one modifier key. macOS tells apps about those without a permission, but not about other keys, so
  `ModifierKeys.swift` counts other key presses to notice that ⌘ was part of ⌘C. All other shortcuts are Carbon hot keys.
- Don't animate the badge. Any animation makes macOS redraw the screen without a pause, and during a meeting that took a
  quarter of a processor core. It changes in steps instead (`withoutAnimation`).
- The first use of a bigger model on a Mac takes about 5 seconds, because macOS prepares the code for the graphics
  processor. `EngineProcess.prepare` does that right after the download.
- tinyasr takes one language per recording, which is why each language has its own shortcut.
- tinyasr sometimes finds no words in clear speech, mostly Tamil. `Recogniser.swift` then tries a simpler search.
- The dictated text stays on the clipboard. Putting the old contents back lost text when a paste failed, and copying a
  large picture took hundreds of megabytes.
- The Tamil model also knows English. The English model does not know Tamil.
- macOS ties permissions and the login item to the app's signature. Without `TOM_SIGN_IDENTITY`, every build loses them,
  and macOS refuses the new build until the user removes the old entry from the list in System Settings. Releases are
  signed with a self-signed certificate called Tom, which is valid until December 2046. Never replace it: everyone would
  have to allow everything again. It is in the login keychain of the maintainer, and in the secrets of the GitHub
  environment `release`, which only tags starting with v can use.
- Since macOS 27.3, pressing ⌘V for the user needs System & App Protection Override. macOS gives a process the same answer
  about permissions for as long as it lives, so `Permissions.swift` starts a new one (`--permissions`) to ask.
- Without permission to record system audio, macOS delivers silence and no error. `MeetingRecording` warns when other
  apps play sound and it hears none.
- SwiftUI's `@State` needs Xcode since macOS 27's SDK. The window uses `ObservableObject` instead, so that Apple's
  Command Line Tools are enough.

## Commands

```bash
scripts/build-engine.sh    # tinyasr and transcribe.cpp, needs Rust and CMake. The headers it copies are in Git.
scripts/fetch-models.sh    # the voice detectors, 3 MB
scripts/build-app.sh       # build/Tom.app
scripts/package.sh         # both: the app and dist/Tom-<version>.dmg
scripts/smoke-test.sh dist/Tom-<version>.dmg
swift test
```

## Release

1. In a pull request, raise the version and the build number in `Resources/Info.plist`, and give the version its own heading
   in `CHANGELOG.md`.
2. After the merge, tag the commit on `main`: `git tag v0.6.0 && git push origin v0.6.0`.

GitHub Actions then builds the disk image, tries it on every macOS that Tom supports, and publishes it with the text from the
changelog. It stops if the tag isn't the version of the app.
