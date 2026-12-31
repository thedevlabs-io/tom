@testable import TomCore
import Testing

struct PermissionsTests {
    @Test func survivesTheTripBetweenProcesses() {
        for microphone in [Permissions.Microphone.allowed, .notAsked, .refused] {
            for canPaste in [true, false] {
                let permissions = Permissions(microphone: microphone, canPaste: canPaste)
                #expect(Permissions(code: permissions.code) == permissions)
            }
        }
        #expect(Permissions(code: 0) == nil && Permissions(code: 1) == nil)
    }
}
