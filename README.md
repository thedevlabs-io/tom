# Tom

Tom types what you say on your Mac. Hold a shortcut, speak, and let go. It writes English and Tanglish, with the
Tamil in English letters: "Naalaikku client call irukku."

Your voice stays on your Mac, and Tom doesn't save it. The speech recognition is
[tinyasr](https://github.com/dkaraush/tinyasr).

## Memory

Tom is built to use little memory. A dictation runs in a process of its own, and macOS gets that memory back when the
dictation ends.

| | Memory |
|---|---|
| Waiting for a shortcut | 14 MB |
| A 4 second dictation, at its peak | 88 MB more |
| A 1 minute dictation, at its peak | 137 MB more |

Measured on an M4 Pro with macOS 27.3.

## Use it

- Hold **⌃⇧Space** and speak English.
- Hold **⌃⇧T** and speak Tanglish.

The microphone in the menu bar turns red when Tom is listening. When you let go, the text goes to the clipboard, and
you press ⌘V to paste it.

Tom can press ⌘V for you. Choose **Let Tom Paste for You…** in its menu, then allow Tom under System & App Protection
Override. [Apple warns](https://support.apple.com/en-us/149699) that an app with this permission can control your Mac.
Tom uses it only to press ⌘V, and works without it.

A dictation can be up to five minutes long. The text appears when you let go, not while you speak.

## Accuracy

English is the stronger of the two. tinyasr's authors report 7.8% wrong words on a standard English test.

Tanglish is an experiment. We had the Mac's Tamil voice say 195 common English words, each inside a Tamil sentence, and
Tom wrote 103 of them correctly. Pure Tamil comes out better than mixed speech.

To correct a spelling, add it to `Sources/TomCore/KnownWords.swift`.

## Build it

You need a Mac with Apple silicon, Apple's Command Line Tools or Xcode, and [Rust](https://rustup.rs). Tom has only
been tested on macOS 27.3.

```bash
scripts/build-engine.sh
scripts/fetch-models.sh
scripts/build-app.sh
open build/Tom.app
```

macOS forgets the app's permissions after every build, unless you sign it with your own certificate:

```bash
TOM_SIGN_IDENTITY="Name of your certificate" scripts/build-app.sh
```

## Licence

Tom is under the [MIT licence](LICENSE). tinyasr and its speech models are under Apache 2.0, and the
[Silero](https://github.com/snakers4/silero-vad) voice detector is under MIT.
