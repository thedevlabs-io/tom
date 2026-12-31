// Draws Resources/TOM.icns. Usage: swift scripts/draw-icon.swift
import AppKit

let size = 1024.0
let bars: [(height: Double, color: NSColor)] = [
    (0.20, .white), (0.40, .white), (0.62, NSColor(red: 1, green: 0.45, blue: 0.35, alpha: 1)), (0.40, .white), (0.20, .white),
]

let icon = NSImage(size: NSSize(width: size, height: size), flipped: false) { _ in
    // Apple's grid for Mac icons: 824 points wide on a canvas of 1024.
    let tile = NSRect(x: 100, y: 100, width: 824, height: 824)
    let shape = NSBezierPath(roundedRect: tile, xRadius: 185, yRadius: 185)
    NSGradient(starting: NSColor(red: 0.20, green: 0.22, blue: 0.45, alpha: 1), ending: NSColor(red: 0.08, green: 0.09, blue: 0.20, alpha: 1))?
        .draw(in: shape, angle: -90)

    let width = 74.0, gap = 46.0
    let left = (size - Double(bars.count) * width - Double(bars.count - 1) * gap) / 2
    for (index, bar) in bars.enumerated() {
        let height = bar.height * tile.height
        let frame = NSRect(x: left + Double(index) * (width + gap), y: (size - height) / 2, width: width, height: height)
        bar.color.setFill()
        NSBezierPath(roundedRect: frame, xRadius: width / 2, yRadius: width / 2).fill()
    }
    return true
}

let folder = FileManager.default.temporaryDirectory.appending(path: "TOM-\(UUID().uuidString).iconset")
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = points * scale
        guard let image = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
        ) else { fatalError("Can’t draw \(pixels) pixels") }
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: image)
        icon.draw(in: NSRect(x: 0, y: 0, width: pixels, height: pixels))
        let name = "icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"
        try image.representation(using: .png, properties: [:])?.write(to: folder.appending(path: name))
    }
}
let tool = try Process.run(URL(filePath: "/usr/bin/iconutil"), arguments: ["-c", "icns", folder.path, "-o", "Resources/TOM.icns"])
tool.waitUntilExit()
exit(tool.terminationStatus)
