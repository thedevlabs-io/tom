<img src="Resources/logo.svg" width="72" alt="Tom logo">

# Tom

Tom types what you say on your Mac, and writes down your meetings. It works in English and Tanglish, with the Tamil in
English letters: "Naalaikku client call irukku."

What you say stays on your Mac. Tom keeps the text, not the sound, and only goes online to download a model.

Tom is built by [The Dev Labs](https://www.thedevlabs.io). Its speech recognition is
[tinyasr](https://github.com/dkaraush/tinyasr).

## Install it

You need a Mac with Apple silicon and macOS 15 or later. Every release writes down a test sentence on macOS 15, 26 and 27,
but the shortcuts, the microphone and meetings have only been tried on macOS 27.3.

1. Download the newest `.dmg` from the [releases](https://github.com/thedevlabs-io/tom/releases/latest).
2. Open it and follow "How to open Tom.txt" inside. Tom isn't registered with Apple, so macOS blocks it until you click
   **Open Anyway** in System Settings.
3. When Tom opens for the first time, choose your languages. Tom downloads a small model for each from its
   [publisher](https://huggingface.co/TelegramMessenger/TinyASR): English is 33 MB, Tanglish 39 MB.

GitHub builds every release from the code in this repository. You can check that with the
[GitHub CLI](https://cli.github.com): `gh attestation verify Tom-0.6.0.dmg -R thedevlabs-io/tom`

## Dictate

- Hold the **right ⌥** and speak English.
- Hold the **right ⌘** and speak Tanglish.

A small badge at the top right of the screen moves with your voice while Tom is listening. When you let go, the text
replaces what is on the clipboard, and you press ⌘V to paste it. A dictation can be up to five minutes long.

Tom can press ⌘V for you. Turn that on in its settings, then allow Tom under System & App Protection Override, which is
called Accessibility before macOS 27.3. [Apple warns](https://support.apple.com/en-us/149699) that an app with this
permission can control your Mac. Tom uses it only to press ⌘V, and works without it.

## Record a meeting

Click **Record Meeting** in the menu or the window. You can also give it a shortcut. Tom writes down your microphone as
"You" and everything your Mac plays as "Others", so it works with Teams, Google Meet, Zoom and any other app. It can't tell
the others apart.

The badge stays on the screen while Tom records. Drag it away if it covers something. The settings can add the time and a
stop button to it.

Click **Stop Recording** when you are done. Tom also stops by itself about 30 seconds after the call ends, and after 10
minutes without a word. While it records, it writes down other sounds that your Mac plays too, such as a video.

Tell the others that you're recording. In some places the law requires it.

## Teach it your words

Point at a dictation or at something said in a meeting, and click the pencil to correct it. If Tom had
misheard a name, or had written a word that doesn't exist, it often offers to write it your way from then on.

The same words are under **Vocabulary** in the window, where you can add your own. In English, every
model but Cohere also listens for them: TinyASR for the 32 newest, Whisper for about the 60 newest. In a test with five of
the Mac's voices, that raised the names and words that TinyASR wrote correctly from 50 to 99 of 125. Whisper was the best at
it, with 117. The two Cohere models got 87 and 92 right without it.

## Choose a model

A model turns your voice into text. Tom starts with TinyASR, which is small and quick. For English, the page **Models** offers
bigger ones, which make fewer mistakes but need more memory while you speak:

| Model | Download | Words wrong | Memory |
|---|---|---|---|
| TinyASR, the lightest | 33 MB | 8.8% | 0.1 GB |
| Cohere Transcribe 2 Nano, the best balance | 386 MB | 5.8% | 0.6 GB |
| Cohere Transcribe 2, the most accurate | 1.4 GB | 4.9% | 1.7 GB |
| Parakeet Unified | 477 MB | 7.0% | 0.7 GB |
| Parakeet v3 | 485 MB | 7.1% | 0.8 GB |
| Whisper Large v3 Turbo, the best with a vocabulary, but slower | 620 MB | 6.1% | 0.9 GB |

The words come from 104 dictations of about 45 seconds, joined from recordings of real speakers. The bigger models have only
been tried on an M4 Pro with macOS 27.3. None of them understands Tamil words in an English sentence. For Tanglish, TinyASR
is the only one: Whisper got three of four Tamil words wrong.

If a bigger model gets stuck, Tom writes "[…]" in that place. Now and then, a model leaves out a sentence, or part of one,
without any mark. In 75 more dictations, that happened three times with Whisper, twice with Parakeet v3 and once with
Parakeet Unified. Cohere Transcribe 2 was only tried on 25 of them.

Parakeet v3 knows 25 languages and can take a short answer for another one: it wrote 2 of 100 short English sentences in
Russian letters.

## The window

Click **Open Tom** in the menu to:

- find your dictations and meetings. Tom keeps dictations for 30 days unless you change that, and meetings until you
  delete them.
- change the shortcuts. One key is enough, such as the right ⌥ or fn.
- download, choose or remove models, and choose a microphone.
- choose where the badge appears, a light or dark theme, and a colour.

## Memory

Tom is built to use little memory. Dictations, meetings and the window each run in a process of their own, and macOS gets
that memory back when they end.

| | Memory |
|---|---|
| Waiting for a shortcut | 15 MB, or 25 MB once its menu has been open |
| A dictation of 4 seconds, at its peak | 82 to 94 MB more |
| A dictation of 1 minute, at its peak | 122 to 135 MB more |
| A meeting | 140 to 187 MB more |
| The open window | 30 to 45 MB more |

These are the figures with TinyASR. A bigger model runs in one more process, for as long as you speak or the meeting lasts,
and needs what the table above says.

Measured on an M4 Pro with macOS 27.3. The badge was on the screen, but the speech came from recordings, so the microphone's
share is missing.

## Accuracy

We joined recordings of real speakers from [FLEURS](https://huggingface.co/datasets/google/fleurs) into 230 dictations of
about 45 seconds. With TinyASR, Tom got 8.8% of the English words wrong, and 26.2% of the Tamil words. Of 195 everyday
noises, such as coughs and typing, it took two for a word. Whisper writes something for more of them.

Mixing the two is an experiment. We had the Mac's Tamil voice say 195 common English words, each inside a Tamil
sentence, and Tom wrote 100 of them correctly.

Some words sound the same in both languages. Tom picks the one that is likelier at work, so கோடு becomes "code" and not
"kodu". To change a spelling, edit `Sources/TomCore/KnownWords.swift`.

## Build it

You need Apple's Command Line Tools or Xcode, [Rust](https://rustup.rs) and [CMake](https://cmake.org).

```bash
scripts/build-engine.sh
scripts/fetch-models.sh
scripts/build-app.sh
open build/Tom.app
```

`scripts/package.sh` makes the disk image to share.

macOS forgets the app's permissions after every build, unless you sign it with a certificate of your own:

```bash
TOM_SIGN_IDENTITY="Name of your certificate" scripts/build-app.sh
```

## Help

Found a bug, or miss something? [Write to us](https://www.thedevlabs.io/contact/), or open an issue here. Please send
security problems through the contact page, not as an issue.

## Licence

Tom is under the [MIT licence](LICENSE). It includes tinyasr, transcribe.cpp and other software listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
