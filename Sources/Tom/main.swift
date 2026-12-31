import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())
let language = arguments.last.flatMap(Language.init) ?? .english

switch arguments.first {
case "--dictate":
    Dictation.run(language)
case "--welcome":
    Welcome.run()
case "--file" where arguments.count == 3:
    FileTranscription.run(URL(filePath: arguments[1]), language)
default:
    MenuBarApp.run()
}
