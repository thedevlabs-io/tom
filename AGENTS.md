# Agent notes

## What this is

Tom is a menu bar app for macOS that turns speech into text with
[tinyasr](https://github.com/dkaraush/tinyasr). It writes English and Tanglish, and it writes Tamil in English
letters. **Low memory use is the point of the app**, so measure before and after a change with `scripts/measure.sh`.

## How it works

The same executable runs in three ways. `Sources/Tom/main.swift` picks one:

- **No arguments:** the menu bar app (`MenuBarApp.swift`). It never loads a model, opens the microphone or shows a
  window.
- **`--dictate en|ta`:** one dictation (`Dictation.swift`). It records until its standard input closes, pastes the
  text and exits. It reports back with one `DictationEvent` per line on standard output.
- **`--welcome`:** the message on first launch (`Welcome.swift`).

Dictations have their own process because tinyasr keeps most of its memory after `tinyasr_free`. In a test, one
process grew from 85 MB to 115 MB over ten dictations.

`--file recording.wav en|ta` transcribes a 16 kHz mono recording and prints the text. It runs the same code as a live
dictation, so use it to test without a microphone.

`Sources/TomCore` has the logic that needs no Mac frameworks, and the unit tests cover it:

- `PieceCutter.swift` cuts long speech at its quietest point. tinyasr's memory grows with the length of the audio it
  gets: a 52 second clip peaked at 236 MB whole and at 123 MB in pieces.
- `Transcript.swift` joins tinyasr's words into text.
- `Tanglish.swift` writes Tamil in English letters. `KnownWords.swift` lists words with a fixed spelling, mostly
  English words that tinyasr writes in Tamil letters. `TamilSpelling.swift` spells the rest by sound.

## Things to know

- tinyasr takes one language per recording, which is why each language has its own shortcut.
- The Tamil model also knows English. The English model does not know Tamil.
- macOS ties permissions to the app's signature. Without `TOM_SIGN_IDENTITY`, every build loses them.
- Since macOS 27.3, pressing ⌘V for the user needs System & App Protection Override. `CGPreflightPostEventAccess`
  keeps its first answer for as long as a process lives, so the dictation process asks, not the menu bar app.

## Commands

```bash
scripts/build-engine.sh    # tinyasr, needs Rust
scripts/fetch-models.sh    # speech models, 84 MB
scripts/build-app.sh       # build/Tom.app
swift test
```
