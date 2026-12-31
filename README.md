<img src="Resources/logo.svg" width="72" alt="TOM logo">

# TOM

TOM types what you say on your Mac, and writes down your meetings. It works in English and Tanglish, with the Tamil in
English letters: "Naalaikku client call irukku."

What you say stays on your Mac. TOM keeps the text, not the sound, and only goes online to download a language. The speech
recognition is [tinyasr](https://github.com/dkaraush/tinyasr).

## Install it

You need a Mac with Apple silicon and macOS 15 or later. TOM has only been tested on macOS 27.3.

Open `TOM-<version>.dmg` and follow "How to open TOM.txt" inside. TOM isn't registered with Apple, so macOS blocks it
until you click **Open Anyway** in System Settings.

When TOM opens for the first time, choose your languages. TOM downloads them from their
[publisher](https://huggingface.co/TelegramMessenger/TinyASR): English is 33 MB, Tanglish 39 MB.

## Dictate

- Hold the **right ⌥** and speak English.
- Hold the **right ⌘** and speak Tanglish.

A pill at the bottom of the screen moves with your voice while TOM is listening. When you let go, the text replaces what is on the clipboard,
and you press ⌘V to paste it. A dictation can be up to five minutes long.

TOM can press ⌘V for you. Turn that on in its settings, then allow TOM under System & App Protection Override, which is
called Accessibility before macOS 27. [Apple warns](https://support.apple.com/en-us/149699) that an app with this
permission can control your Mac. TOM uses it only to press ⌘V, and works without it.

## Record a meeting

Click **Record Meeting** in the menu or the window. You can also give it a shortcut. TOM writes down your microphone as "You" and
everything your Mac plays as "Others", so it works with Teams, Google Meet, Zoom and any other app. It can't tell the
others apart.

Click again to stop. TOM also stops by itself about 30 seconds after the call ends, and after 10 minutes without a word. While it records, it writes down
other sounds that your Mac plays too, such as a video.

Tell the others that you're recording. In some places the law requires it.

## The window

Click **Open TOM** in the menu to find your dictations and meetings, change the shortcuts, download or remove languages, and
choose a microphone and how long dictations are kept. One key is enough for a shortcut, such as the right ⌥, fn or F5. They are kept for 30 days unless you change that. Meetings stay until you delete them.

## Memory

TOM is built to use little memory. Dictations, meetings and the window each run in a process of their own, and macOS gets
that memory back when they end.

| | Memory |
|---|---|
| Waiting for a shortcut | 15 MB |
| A 4 second dictation, at its peak | 82 MB more |
| A 1 minute dictation, at its peak | 131 MB more |
| A meeting | 119 to 171 MB more |
| The open window | 34 MB more |

Measured on an M4 Pro with macOS 27.3. The dictations and the meeting came from recordings, so the microphone's share is
missing.

## Accuracy

An independent test joined recordings of real speakers from [FLEURS](https://huggingface.co/datasets/google/fleurs) into 230
dictations of about 45 seconds. TOM got 9.3% of the English words wrong, and 26.1% of the Tamil words.

Mixing the two is an experiment. We had the Mac's Tamil voice say 195 common English words, each inside a Tamil
sentence, and TOM wrote 103 of them correctly.

Some words sound the same in both languages. TOM picks the one that is likelier at work, so கோடு becomes "code" and not
"kodu". To change a spelling, edit `Sources/TomCore/KnownWords.swift`.

## Build it

You need Apple's Command Line Tools or Xcode, and [Rust](https://rustup.rs).

```bash
scripts/build-engine.sh
scripts/fetch-models.sh
scripts/build-app.sh
open build/TOM.app
```

`scripts/package.sh` makes the disk image to share.

macOS forgets the app's permissions after every build, unless you sign it with your own certificate:

```bash
TOM_SIGN_IDENTITY="Name of your certificate" scripts/build-app.sh
```

## Licence

TOM is under the [MIT licence](LICENSE). It includes tinyasr and its speech models, under Apache 2.0, and other software
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
