# TOM

TOM types what you say on your Mac. Hold a shortcut, speak, and let go. It writes English and Tanglish, with the
Tamil in English letters: "Naalaikku client call irukku."

Your voice stays on your Mac, and TOM doesn't save it. The speech recognition is
[tinyasr](https://github.com/dkaraush/tinyasr).

## Memory

TOM is built to use little memory. A dictation runs in a process of its own, and macOS gets that memory back when the
dictation ends.

| | Memory |
|---|---|
| Waiting for a shortcut | 14 MB |
| A 4 second dictation, at its peak | 82 MB more |
| A 1 minute dictation, at its peak | 131 MB more |
| A 5 minute dictation, at its peak | 158 MB more |

Measured on an M4 Pro with macOS 27.3. The dictations came from recordings, so the microphone's share is missing.

## Use it

- Hold **⌃⇧Space** and speak English.
- Hold **⌃⇧T** and speak Tanglish.

The microphone in the menu bar turns red when TOM is listening. When you let go, the text replaces what is on the
clipboard, and you press ⌘V to paste it.

TOM can press ⌘V for you. Choose **Let TOM Paste for You…** in its menu, then allow TOM under System & App Protection
Override. [Apple warns](https://support.apple.com/en-us/149699) that an app with this permission can control your Mac.
TOM uses it only to press ⌘V, and works without it.

A dictation can be up to five minutes long. The text appears when you let go, not while you speak.

## Accuracy

We joined recordings of real speakers from the [FLEURS](https://huggingface.co/datasets/google/fleurs) test into
dictations of about 45 seconds. TOM got 6.8% of the English words wrong, and 22.6% of the Tamil words.

Mixing the two is an experiment. We had the Mac's Tamil voice say 195 common English words, each inside a Tamil
sentence, and TOM wrote 103 of them correctly.

Some words sound the same in both languages. TOM picks the one that is likelier at work, so கோடு becomes "code" and not
"kodu". To change a spelling, edit `Sources/TomCore/KnownWords.swift`.

## Build it

You need a Mac with Apple silicon, Apple's Command Line Tools or Xcode, and [Rust](https://rustup.rs). TOM has only
been tested on macOS 27.3.

```bash
scripts/build-engine.sh
scripts/fetch-models.sh
scripts/build-app.sh
open build/TOM.app
```

macOS forgets the app's permissions after every build, unless you sign it with your own certificate:

```bash
TOM_SIGN_IDENTITY="Name of your certificate" scripts/build-app.sh
```

## Licence

TOM is under the [MIT licence](LICENSE). tinyasr and its speech models are under Apache 2.0, and the
[Silero](https://github.com/snakers4/silero-vad) voice detector is under MIT.
