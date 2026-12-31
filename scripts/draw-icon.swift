// Draws Resources/Tom.icns from Resources/logo.svg. Usage: swift scripts/draw-icon.swift
import AppKit

guard let logo = NSImage(contentsOfFile: "Resources/logo.svg") else { fatalError("Run this from the project folder") }
let folder = FileManager.default.temporaryDirectory.appending(path: "Tom-\(UUID().uuidString).iconset")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

for points in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = points * scale
        guard let image = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
        ) else { fatalError("Can’t draw \(pixels) pixels") }
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: image)
        // Apple's grid for Mac icons leaves a margin of 100 on a canvas of 1024.
        let margin = Double(pixels) * 100 / 1024
        logo.draw(in: NSRect(x: 0, y: 0, width: pixels, height: pixels).insetBy(dx: margin, dy: margin))
        let name = "icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"
        try image.representation(using: .png, properties: [:])?.write(to: folder.appending(path: name))
    }
}
let tool = try Process.run(URL(filePath: "/usr/bin/iconutil"), arguments: ["-c", "icns", folder.path, "-o", "Resources/Tom.icns"])
tool.waitUntilExit()
exit(tool.terminationStatus)
