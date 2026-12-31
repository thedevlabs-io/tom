import TomCore
import Testing

struct HelperEventTests {
    @Test(arguments: [
        HelperEvent.listening, .askingForMicrophone, .microphoneAllowed, .microphoneOff, .problem("No microphone is connected."),
        .pasted("Hello there. "), .copied("Hello."), .kept("Hello."), .nothingHeard, .meetingChanged, .othersNotHeard, .warning("Check this."), .meetingSaved, .callEnded, .meetingWentQuiet,
    ])
    func survivesTheTripBetweenProcesses(event: HelperEvent) {
        #expect(HelperEvent(line: event.line) == event)
    }

    @Test(arguments: [WindowUpdate.dictationsChanged, .meetingsChanged, .comeToFront, .showModels, .notice("Saved.")])
    func survivesTheTripToTheWindow(update: WindowUpdate) {
        #expect(WindowUpdate(line: update.line) == update)
    }

    @Test func keepsAProblemOnOneLine() {
        #expect(HelperEvent.problem("one\ntwo").line == "problem: one two")
    }

    @Test func ignoresOtherOutput() {
        #expect(HelperEvent(line: "some warning from a library") == nil)
    }
}
