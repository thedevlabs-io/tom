import CoreGraphics
import Foundation
import TomCore
import TomWindow

// Writing to a process that has just ended must not end this one too.
signal(SIGPIPE, SIG_IGN)

let arguments = Array(CommandLine.arguments.dropFirst())
let language = arguments.last.flatMap(Language.init)

switch (arguments.first, language) {
case ("--dictate", let language?):
    Helper.requireStartedByTom()
    Dictation.run(language, isBesideMeeting: arguments.contains("--beside-meeting"))
case ("--meeting", let language?):
    Helper.requireStartedByTom()
    MeetingRecording.run(language)
case ("--window", _):
    runWindow()
case ("--can-paste", _):
    exit(CGPreflightPostEventAccess() ? 0 : 1)
case ("--file", let language?) where arguments.count == 3:
    FileTranscription.run(URL(filePath: arguments[1]), language)
case ("--file", _):
    FileHandle.standardError.write(Data("Usage: Tom --file recording.wav en|ta\n".utf8))
    exit(64)
default:
    MenuBarApp.run()
}
