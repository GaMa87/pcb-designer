// Draws an app bundle's icon as macOS shows it (for the Liquid Glass icon, the system's
// rendering of Assets.car), in the light and the dark appearance, without installing it.
// Usage: swift scripts/icon-preview.swift "target/release/bundle/PCB Designer.app" /tmp/icon
// writes /tmp/icon_light.png and /tmp/icon_dark.png (512², on white and on black).
import AppKit

let args = CommandLine.arguments
guard args.count == 3 else {
    print("usage: icon-preview.swift APP OUT_PREFIX")
    exit(1)
}
// NSWorkspace wants an absolute path: a relative one gives the generic document icon.
let app = URL(fileURLWithPath: args[1]).standardizedFileURL.path
let size = 512
let icon = NSWorkspace.shared.icon(forFile: app)
icon.size = NSSize(width: size, height: size)
for (name, appearance, background) in [
    ("light", NSAppearance.Name.aqua, NSColor.white), ("dark", .darkAqua, NSColor.black),
] {
    NSAppearance(named: appearance)!.performAsCurrentDrawingAppearance {
        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        let rect = NSRect(x: 0, y: 0, width: size, height: size)
        background.setFill()
        rect.fill()
        icon.draw(in: rect)
        NSGraphicsContext.restoreGraphicsState()
        let out = URL(fileURLWithPath: "\(args[2])_\(name).png")
        try! rep.representation(using: .png, properties: [:])!.write(to: out)
        print("wrote \(out.path)")
    }
}
