import TomCore
import Testing

struct HelperEventTests {
    @Test(arguments: [
        HelperEvent.listening, .askingForMicrophone, .microphoneOff, .problem("No microphone is connected."),
        .pasted, .copied, .nothingHeard, .meetingChanged, .othersNotHeard, .warning("Check this."), .meetingSaved, .callEnded,
    ])
    func survivesTheTripBetweenProcesses(event: HelperEvent) {
        #expect(HelperEvent(line: event.line) == event)
    }

    @Test func keepsAProblemOnOneLine() {
        #expect(HelperEvent.problem("one\ntwo").line == "problem: one two")
    }

    @Test func ignoresOtherOutput() {
        #expect(HelperEvent(line: "some warning from a library") == nil)
    }
}
