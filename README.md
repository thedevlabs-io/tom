<img src="Resources/logo.svg" width="72" alt="Tom logo">

# Tom

Tom types what you say, and writes down your meetings. It runs on macOS, Windows and Linux, and works in English and Tanglish,
with the Tamil in English letters: "Naalaikku client call irukku."

What you say stays on your computer. Tom keeps the text, not the sound. It only goes online to download a model, and once a day
to ask GitHub whether there is a new version. You can turn that off.

Tom is built by [The Dev Labs](https://www.thedevlabs.io). Its speech recognition is
[TinyASR](https://github.com/dkaraush/tinyasr).

## Install it

Download Tom from the [releases](https://github.com/thedevlabs-io/tom/releases/latest). When it opens for the first time, choose
your languages. Tom downloads a small model for each from its
[publisher](https://huggingface.co/TelegramMessenger/TinyASR): English is 33 MB, Tanglish 39 MB.

### macOS

You need a Mac with Apple silicon and macOS 15 or later. Open the `.dmg` and follow "How to open Tom.txt" inside. Tom isn't
registered with Apple, so macOS blocks it until you click **Open Anyway** in System Settings.

### Windows

You need Windows 10 (version 1809) or 11. Run the file that ends in `windows-x86_64.exe`. It installs Tom for you alone and needs
no password. Tom isn't signed, so Windows warns you first: click **More info**, then **Run anyway**.

Tom sits next to the clock. Windows may hide it behind the small arrow there, from where you can drag it out.

### Linux

| Distribution | Take the file that ends in | Install it with |
|---|---|---|
| Debian 11, Ubuntu 20.04, Linux Mint 20 or later | `.deb` | `sudo apt install ./Tom-*.deb` |
| Fedora, RHEL, AlmaLinux 8 or later | `.rpm` | `sudo dnf install ./Tom-*.rpm` |
| openSUSE | `.rpm` | `sudo zypper install --allow-unsigned-rpm ./Tom-*.rpm` |
| Arch Linux | `.pkg.tar.zst` | `sudo pacman -U Tom-*.pkg.tar.zst` |
| Alpine Linux | `.apk` | `sudo apk add --allow-untrusted ./Tom-*.apk` |
| Any other | `.AppImage` | `chmod +x Tom-*.AppImage`, then open it |

There are files for `x86_64` and for `aarch64`, which are ARM computers. Tom needs PipeWire or PulseAudio. GNOME only shows
Tom's icon with the extension [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/). Without it, open
Tom again to see its window.

### Where it comes from

GitHub builds every release from the code in this repository. You can check that with the
[GitHub CLI](https://cli.github.com): `gh attestation verify <file> -R thedevlabs-io/tom`

It also tries every release on macOS 15, 26 and 27, on three versions of Windows and on eight distributions of Linux: Tom
writes down a recording there and opens its window.

### Updates

On macOS and Windows, Tom installs new versions by itself, when you haven't used it for ten minutes. On Linux it tells you about
them: delete the old download, and install the new one like the first time. Under **Settings** you can turn this off, look for a
new version yourself, and restart Tom at once to use it. Versions before 0.8.0 don't know this yet, so install 0.8.0 by hand.

Tom gets every version from the releases of this repository and compares its checksum with the one that GitHub names. On a Mac,
it also only takes a version that was signed with the same certificate as the one you have.

## Dictate

Hold a key, speak, and let go:

| | English | Tanglish |
|---|---|---|
| macOS | right ⌥ | right ⌘ |
| Windows, and Linux with X11 | right Ctrl | right Alt |
| Linux with Wayland | the key that you choose when your desktop asks | the same |

A small badge at the top right of the screen moves with your voice while Tom is listening. When you let go, the text goes
where your cursor is. It also replaces what is on the clipboard. A dictation can be up to five minutes long.

If you use an audio interface or a mixer with a Mac, plug your microphone into its first input. Tom doesn't hear the others.

On macOS and with Wayland, you press ⌘V or Ctrl+V yourself until you let Tom do that in its settings. On a Mac, Tom then needs
System & App Protection Override, which is called Accessibility before macOS 27.3.
[Apple warns](https://support.apple.com/en-us/149699) that an app with this permission can control your Mac. Tom uses it only to
press ⌘V, and works without it.

With Wayland, GNOME 48 and KDE Plasma 6 or later ask you which keys Tom may use. Other desktops, such as Sway, can only run
commands. Give them keys of your own:

```
bindsym --no-repeat Control_R exec tom press en
bindsym --release Control_R exec tom release en
```

`tom press ta` and `tom press meeting` work the same way. If your desktop can't run a command when a key is let go, pressing
it again ends the dictation.

## Record a meeting

Click **Record Meeting** in the menu or the window. You can also give it a shortcut. Tom writes down your microphone as
"You" and everything your computer plays as "Others", so it works with Teams, Google Meet, Zoom and any other app. It can't
tell the others apart.

The badge stays on the screen while Tom records. Drag it away if it covers something. The settings can add the time and a
stop button to it.

Click **Stop Recording** when you are done. Tom also stops by itself about 30 seconds after the call ends, and after 10
minutes without a word. While it records, it writes down other sounds that your computer plays too, such as a video.

If you chose a bigger model and your computer is too slow for it, Tom writes the rest after the meeting. It says "Still
writing" until then. You can already record the next meeting. If you switch the computer off before Tom has finished, the end is
missing, and the meeting says "Cut off".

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
been measured on an M4 Pro with macOS 27.3. On Windows and Linux they use the graphics card if it supports Vulkan. If not, they
use the processor, and may then write more slowly than you speak. They don't run on Alpine Linux. None of them understands Tamil
words in an English sentence. For Tanglish, TinyASR is the only one: Whisper got three of four Tamil words wrong.

If a bigger model gets stuck, Tom writes "[…]" in that place. Now and then, a model leaves out a sentence, or part of one,
without any mark. In 75 more dictations, that happened three times with Whisper, twice with Parakeet v3 and once with
Parakeet Unified. Cohere Transcribe 2 was only tried on 25 of them.

Parakeet v3 knows 25 languages and can take a short answer for another one: it wrote 2 of 100 short English sentences in
Russian letters.

## Write down a video

Tom also writes down videos and other recordings, and says when each sentence and each word begins and ends. This runs on your
computer too, and needs no other program. On an M4 Pro, a video of 12 minutes in Tanglish took 21 seconds and 300 MB of memory.

Your coding agent can ask for it. Turn on **Let coding agents transcribe** under **Settings**, copy the prompt on the page
**Agents** and give it to Claude Code, Codex or any other agent that knows [MCP](https://modelcontextprotocol.io). Then ask, for
example: "Transcribe this video with Tom, it is in Tanglish." The agent decides whether it needs the times, can save those of
every word in a file, and can choose one of the models that you have downloaded.

You can also run it yourself. On a Mac, `tom` is `/Applications/Tom.app/Contents/MacOS/Tom`:

```bash
tom --transcribe talk.mp4 ta            # the text. en is for English, ta for Tanglish
tom --transcribe talk.mp4 ta --times    # with the start and end of every sentence, in seconds
tom --transcribe talk.mp4 ta --json     # with the start and end of every word
```

Instead of the language, you can name a model: `tinyasr-en`, `cohere-2-nano`, `cohere-2`, `parakeet-unified`, `parakeet-3`,
`whisper-turbo` or `tinyasr-ta`. Without one, Tom takes the model with the most exact times, or for the text alone the one with
the fewest mistakes. This is how far off the start of a word usually was in our test:

| Model | Usual error |
|---|---|
| Cohere Transcribe 2, and 2 Nano | 0.03 s |
| TinyASR, in English and Tanglish | 0.06 s |
| Parakeet v3 | 0.06 s |
| Whisper Large v3 Turbo | 0.14 s |
| Parakeet Unified | 0.27 s, always too late |

That is good enough for captions and for finding a moment. To cut a video on the exact picture, look at the sound as well. We
compared 2,900 words in Tanglish and Tamil and 1,400 in English with the times of a
[forced alignment](https://docs.pytorch.org/audio/stable/generated/torchaudio.pipelines.MMS_FA.html), which is given the right text
and only looks for its place. 19 of 20 words in Tanglish began within 0.2 seconds of it.

Tom reads most MP4, MOV, MKV, M4A, MP3, WAV, AIFF, CAF, FLAC and OGG files. It can't read Opus, which most WebM files have, or AAC
with more than two channels. If it can't read a file, it says so. Turn that into a WAV file first.

## Let coding agents talk to you

This is an experiment, and off until you want it. Under **Settings**, download the voice, which is 65 MB. Then copy the prompt on
the page **Agents** and give it to Claude Code, Codex or any other agent that knows [MCP](https://modelcontextprotocol.io). It
connects itself with Tom. From then on, it tells you out loud when it is done, is stuck, or needs a decision.

It should sound like an assistant who looks in for a moment, so Tom only takes a sentence or two in plain English. It sends long
texts, lists, and most links and code back to the agent. You can give the agents your name and tell them how you want them to talk.
If the voice gets a word wrong, write it the way it sounds, such as "cube control" for kubectl.

The page also shows what each agent said, with its program and its model. Tom keeps the newest 200 messages on your computer. The
agents name their models themselves, and may be wrong.

Agents stay silent while any app uses the microphone, so they never talk into a call, a meeting or a dictation. To cut one off,
start a dictation. You can read later what you missed.

The voice is [Phonon 31M](https://huggingface.co/gradium/phonon-31m-en) by Gradium. It runs on your computer, and its memory is
free again before you hear it. To get rid of everything, turn the experiment off, click the bin beside it, and tell your agents to
remove the MCP server called tom. They also need it to transcribe.

## The window

Click **Open Tom** in the menu to:

- find your dictations and meetings. Tom keeps dictations for 30 days unless you change that, and meetings until you
  delete them.
- change the shortcuts. One key is enough, such as the right ⌥ or the right Ctrl key.
- download, choose or remove models, and choose a microphone.
- choose where the badge appears, a light or dark theme, and a colour.

## Memory

Tom is built to use little memory. Dictations, meetings and the window each run in a process of their own, and the system gets
that memory back when they end.

| | macOS | Linux |
|---|---|---|
| Waiting for a shortcut | 13 MB | 9 MB |
| A dictation of 4 seconds, at its peak | 81 MB | 74 MB |
| A dictation of 1 minute, at its peak | 110 MB | 101 MB |
| A meeting | 82 MB | 82 MB |
| The open window | 30 MB | 13 MB |
| Each coding agent that is connected | 2 MB | 5 MB |
| A sentence from one, while you hear it | 7 MB | 4 MB |
| Its voice, for about a second before that | 171 MB | 161 MB |

Each line is one process, and comes on top of the waiting one. The last three are only there if you let coding agents talk to
you. On Windows, Tom takes 2 MB while it waits, 7 MB for the window and 2 MB for each connected agent.

These are the figures with TinyASR. A bigger model runs in one more process, for as long as you speak or the meeting lasts,
and needs what the table above says.

Measured on an M4 Pro with macOS 27.3, in a Linux machine on that Mac, and on GitHub's Windows machines. The dictations came
from recordings, so the microphone's share is missing.

## Accuracy

We joined recordings of real speakers from [FLEURS](https://huggingface.co/datasets/google/fleurs) into 230 dictations of
about 45 seconds. With TinyASR, Tom got 8.8% of the English words wrong, and 26.2% of the Tamil words. Of 195 everyday
noises, such as coughs and typing, it took two for a word. Whisper writes something for more of them.

Mixing the two is an experiment. We had the Mac's Tamil voice say 195 common English words, each inside a Tamil
sentence, and Tom wrote 100 of them correctly.

Some words sound the same in both languages. Tom picks the one that is likelier at work, so கோடு becomes "code" and not
"kodu". To change a spelling, edit `crates/tom-core/src/known_words.txt`.

## Build it

You need [Rust](https://rustup.rs), and on a Mac also Apple's Command Line Tools and [CMake](https://cmake.org).

```bash
scripts/fetch-models.sh
cargo run -p tom                # Tom, with a folder of its own in target/home
scripts/package.sh              # the disk image for the Mac
scripts/package-linux.sh        # the packages for Linux, with Docker or Podman
scripts/package-windows.sh      # the installer for Windows, in Git Bash, with Visual Studio, Python and Inno Setup
```

macOS forgets the app's permissions after every build, unless you sign it with a certificate of your own:

```bash
TOM_SIGN_IDENTITY="Name of your certificate" scripts/build-app.sh
```

## Help

Found a bug, or miss something? [Write to us](https://www.thedevlabs.io/contact/), or open an issue here. Please send
security problems through the contact page, not as an issue.

## Licence

Tom is under the [MIT licence](LICENSE). It includes TinyASR, transcribe.cpp and other software listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
