# Changelog

All notable changes to Tom are documented here. This project follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.8.0] - 2027-01-02

Tom now writes down videos and updates itself. Older versions don't know about updates yet, so
install this one yourself.

### Added

- **Tom writes down videos and other recordings,** and says when each sentence and each word
  begins and ends. Let your coding agent ask for it, with a new switch under Settings, or run
  `tom --transcribe`. The agent chooses a model and whether it needs the times.
- **Tom updates itself** on macOS and Windows, when you haven't used it for ten minutes. On
  Linux it tells you about new versions. You can turn that off under Settings, look for a new
  version yourself, and see there and in the menu when one is waiting.

## [0.7.0] - 2027-01-01

Tom now also runs on Windows and Linux.

### Added

- **Windows.** Tom sits next to the clock. Hold the right Ctrl key and speak English, or the
  right Alt key and speak Tanglish. Tom types the text for you.
- **Linux.** There are packages for Debian, Ubuntu, Fedora, openSUSE, Arch and Alpine Linux, and
  an AppImage for others. Tom works with X11 and Wayland.
- **Coding agents can talk to you.** This is an experiment, and off until you download its voice
  under Settings. Claude Code, Codex and other agents then tell you in a sentence when they are
  done or need you. You choose how they talk and how they say a name, and the page Agents shows
  which agent said what.
- **The version** is at the bottom of the sidebar.

### Changed

- **Tom is a new program inside.** It is now written in Rust instead of Swift, and does the
  same things as before. Your dictations, meetings, words, models and settings stay.
- The sidebar no longer shows the keys. You find them under Shortcuts.

### Fixed

- If Tom can't record the others during a meeting, it keeps trying. Until now, they could be
  missing from then on.

### Known issues

- On a Mac, Tom only hears the first input of an audio interface or a mixer, as in 0.6.0. Plug
  your microphone in there.

## [0.6.0] - 2027-01-01

The first public version.

### Added

- **Dictate in any app.** Hold the right ⌥ and speak English, or the right ⌘ and speak
  Tanglish: Tamil mixed with English, written in English letters. You can choose other keys,
  or press once to start and once to stop.
- **Record meetings.** Tom writes down your microphone and what your Mac plays, so it works
  with Teams, Google Meet, Zoom and any other app. It keeps the text, not the sound.
- **Choose a model.** Tom starts with TinyASR, which is small and quick. For English you can
  download bigger ones that make fewer mistakes. The list shows how many each one made in our
  test, and how much memory it needs. They only run while you speak.
- **Correct what Tom wrote.** If it had misheard a name, or had written a word that doesn't
  exist, Tom often offers to remember the right one.
- **A vocabulary** for names and words that Tom gets wrong. In English, every model but
  Cohere also listens for them.
- **A small badge** floats on the screen while Tom records. You choose where. For meetings it
  can also show the time and a stop button.
- **Light and dark themes,** and eight colours.
- **Everything stays on your Mac.** Tom only goes online to download a model.
