import CoreAudio

/// Reads what Core Audio knows about devices, taps and the apps that use them.
extension AudioObjectID {
    public static let system = AudioObjectID(kAudioObjectSystemObject)

    public func value<Value>(_ selector: AudioObjectPropertySelector, or initial: Value) -> Value? {
        var value = initial
        var size = UInt32(MemoryLayout<Value>.size)
        var address = Self.address(selector)
        let status = withUnsafeMutablePointer(to: &value) { AudioObjectGetPropertyData(self, &address, 0, nil, &size, $0) }
        return status == noErr ? value : nil
    }

    public func text(_ selector: AudioObjectPropertySelector) -> String? {
        let empty: Unmanaged<CFString>? = nil
        return value(selector, or: empty)??.takeRetainedValue() as String?
    }

    public func objects(_ selector: AudioObjectPropertySelector) -> [AudioObjectID] {
        var address = Self.address(selector)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(self, &address, 0, nil, &size) == noErr else { return [] }
        var objects = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
        guard AudioObjectGetPropertyData(self, &address, 0, nil, &size, &objects) == noErr else { return [] }
        return Array(objects.prefix(Int(size) / MemoryLayout<AudioObjectID>.size))
    }

    public static func address(
        _ selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal
    ) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain)
    }
}

public struct InputDevice: Identifiable, Equatable, Sendable {
    /// Stays the same when the device is unplugged and plugged in again.
    public let id: String
    public let name: String

    public static var all: [InputDevice] {
        AudioObjectID.system.objects(kAudioHardwarePropertyDevices).filter(hasInput).compactMap { device in
            guard let id = device.text(kAudioDevicePropertyDeviceUID), let name = device.text(kAudioObjectPropertyName) else {
                return nil
            }
            return InputDevice(id: id, name: name)
        }
    }

    private static func hasInput(_ device: AudioObjectID) -> Bool {
        var address = AudioObjectID.address(kAudioDevicePropertyStreams, scope: kAudioObjectPropertyScopeInput)
        var size: UInt32 = 0
        return AudioObjectGetPropertyDataSize(device, &address, 0, nil, &size) == noErr && size > 0
    }
}
