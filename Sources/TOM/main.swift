import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())
let language = arguments.last.flatMap(Language.init)

switch (arguments.first, language) {
case ("--dictate", let language?):
    Dictation.run(language)
case ("--welcome", _):
    Welcome.run()
case ("--file", let language?) where arguments.count == 3:
    FileTranscription.run(URL(filePath: arguments[1]), language)
case ("--file", _):
    FileHandle.standardError.write(Data("Usage: TOM --file recording.wav en|ta\n".utf8))
    exit(64)
default:
    MenuBarApp.run()
}
