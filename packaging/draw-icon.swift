import AppKit
import CoreText

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write(Data("Usage: swift packaging/draw-icon.swift <output.png>\n".utf8))
    exit(2)
}

// An explicit bitmap keeps the export at 1024 pixels on Retina displays too.
guard let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024,
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
), let graphics = NSGraphicsContext(bitmapImageRep: bitmap) else {
    fatalError("Cannot create icon bitmap")
}

func color(_ hex: UInt32, alpha: CGFloat = 1) -> NSColor {
    NSColor(
        srgbRed: CGFloat((hex >> 16) & 255) / 255,
        green: CGFloat((hex >> 8) & 255) / 255,
        blue: CGFloat(hex & 255) / 255, alpha: alpha
    )
}

NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = graphics
let context = graphics.cgContext
context.clear(CGRect(x: 0, y: 0, width: 1024, height: 1024))
context.setShouldAntialias(true)

let panel = NSBezierPath(
    roundedRect: NSRect(x: 64, y: 64, width: 896, height: 896),
    xRadius: 204, yRadius: 204
)
NSGraphicsContext.saveGraphicsState()
let shadow = NSShadow()
shadow.shadowColor = color(0x041012, alpha: 0.32)
shadow.shadowBlurRadius = 18
shadow.shadowOffset = NSSize(width: 0, height: -10)
shadow.set()
color(0x16292E).setFill()
panel.fill()
NSGraphicsContext.restoreGraphicsState()
NSGradient(starting: color(0x101C26), ending: color(0x254D50))!
    .draw(in: panel, angle: 72)
color(0xD6F6ED, alpha: 0.14).setStroke()
panel.lineWidth = 2
panel.stroke()

// Real cutouts preserve the film's perforated silhouette at small sizes.
let film = NSBezierPath(
    roundedRect: NSRect(x: 160, y: 312, width: 704, height: 400),
    xRadius: 36, yRadius: 36
)
film.windingRule = .evenOdd
for index in 0..<10 {
    for y: CGFloat in [334, 664] {
        film.append(NSBezierPath(
            roundedRect: NSRect(x: 190 + CGFloat(index) * 68, y: y, width: 32, height: 28),
            xRadius: 5, yRadius: 5
        ))
    }
}
NSGraphicsContext.saveGraphicsState()
let filmShadow = NSShadow()
filmShadow.shadowColor = color(0x050C0D, alpha: 0.50)
filmShadow.shadowBlurRadius = 22
filmShadow.shadowOffset = NSSize(width: 0, height: -12)
filmShadow.set()
color(0xBB9060).setFill()
film.fill()
NSGraphicsContext.restoreGraphicsState()
NSGradient(starting: color(0xB78957), ending: color(0xF0D8AD))!
    .draw(in: film, angle: 90)
color(0xFFF0CF, alpha: 0.42).setStroke()
film.lineWidth = 2
film.stroke()

let frame = NSBezierPath(
    roundedRect: NSRect(x: 184, y: 380, width: 656, height: 264),
    xRadius: 8, yRadius: 8
)
NSGradient(starting: color(0x080D11), ending: color(0x1A3033))!
    .draw(in: frame, angle: 90)
color(0xFFF0CF, alpha: 0.34).setStroke()
frame.lineWidth = 2
frame.stroke()

let frameFont = NSFont(name: "Didot-Bold", size: 174)
    ?? NSFont(name: "TimesNewRomanPS-BoldMT", size: 174)
    ?? NSFont.systemFont(ofSize: 174, weight: .semibold)
let frameWordmark = NSAttributedString(string: "Metis", attributes: [
    .font: frameFont, .foregroundColor: color(0xF9E4B9), .kern: 8
])
let frameLine = CTLineCreateWithAttributedString(frameWordmark)
context.textMatrix = .identity
let frameBounds = CTLineGetImageBounds(frameLine, context)
precondition(frameBounds.width <= 560 && frameBounds.height <= 170, "Frame wordmark exceeds its safe area")
let frameTextOrigin = CGPoint(x: 512 - frameBounds.midX, y: 512 - frameBounds.midY)
context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -2), blur: 3, color: color(0x000000, alpha: 0.8).cgColor)
context.textPosition = frameTextOrigin
CTLineDraw(frameLine, context)
context.restoreGState()

context.saveGState()
context.setTextDrawingMode(.clip)
context.textPosition = frameTextOrigin
CTLineDraw(frameLine, context)
let titleGradient = CGGradient(
    colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
    colors: [color(0xC99D60).cgColor, color(0xF8E0B0).cgColor, color(0xFFF6DC).cgColor] as CFArray,
    locations: [0, 0.48, 1]
)!
context.drawLinearGradient(
    titleGradient,
    start: CGPoint(x: 512, y: 512 - frameBounds.height / 2),
    end: CGPoint(x: 512, y: 512 + frameBounds.height / 2),
    options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
)
context.restoreGState()

NSGraphicsContext.restoreGraphicsState()
guard let png = bitmap.representation(using: .png, properties: [:]) else {
    fatalError("Cannot encode icon PNG")
}
try png.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
