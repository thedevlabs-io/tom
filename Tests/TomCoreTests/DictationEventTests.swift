import TomCore
import Testing

struct DictationEventTests {
    @Test(arguments: [
        DictationEvent.listening, .pasted, .copied, .nothingHeard, .askingForMicrophone, .microphoneOff,
        .problem("No microphone is connected."),
    ])
    func survivesTheTripBetweenProcesses(event: DictationEvent) {
        #expect(DictationEvent(line: event.line) == event)
    }

    @Test func keepsAProblemOnOneLine() {
        #expect(DictationEvent.problem("one\ntwo").line == "problem: one two")
    }

    @Test func ignoresOtherOutput() {
        #expect(DictationEvent(line: "some warning from a library") == nil)
    }
}
