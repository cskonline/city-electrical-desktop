// A City Electrical asztali alkalmazás ikonja (1024×1024 PNG): kék, lekerekített négyzet fehér villámmal –
// ugyanaz a jel, mint a tervező fejlécében (planner/partials: .brand).
// Futtatás: swift tools/draw_icon.swift icons-src/app_icon.png  (utána: npm run icons)
import AppKit

let size: CGFloat = 1024
let out = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "icons-src/app_icon.png"

guard let ctx = CGContext(data: nil, width: Int(size), height: Int(size), bitsPerComponent: 8, bytesPerRow: 0,
                          space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
    fatalError("A rajzvászon nem hozható létre")
}
// felülről lefelé rajzolunk (mint az SVG)
ctx.translateBy(x: 0, y: size)
ctx.scaleBy(x: 1, y: -1)

func rgb(_ hex: UInt32) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: 1)
}

// macOS-ikonrács: 824 px-es alap, 100 px margó, ~22% sarok
let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
let tilePath = CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil)

// enyhe árnyék a négyzet alatt
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: 14), blur: 28, color: CGColor(srgbRed: 0.06, green: 0.15, blue: 0.4, alpha: 0.35))
ctx.addPath(tilePath)
ctx.setFillColor(rgb(0x2563eb))
ctx.fillPath()
ctx.restoreGState()

// függőleges színátmenet a négyzeten belül
ctx.saveGState()
ctx.addPath(tilePath)
ctx.clip()
let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [rgb(0x3b82f6), rgb(0x1d4ed8)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(gradient, start: CGPoint(x: 512, y: 100), end: CGPoint(x: 512, y: 924), options: [])
ctx.restoreGState()

// villám: a tervező 24×24-es jelének pontjai (M13 2 4 14h6l-1 8 9-12h-6l1-8z), középre nagyítva
let pts: [(CGFloat, CGFloat)] = [(13, 2), (4, 14), (10, 14), (9, 22), (18, 10), (12, 10), (13, 2)]
let scale: CGFloat = 27
let bolt = CGMutablePath()
for (i, p) in pts.enumerated() {
    let q = CGPoint(x: 512 + (p.0 - 11) * scale, y: 512 + (p.1 - 12) * scale)
    if i == 0 { bolt.move(to: q) } else { bolt.addLine(to: q) }
}
bolt.closeSubpath()
ctx.addPath(bolt)
ctx.setFillColor(rgb(0xffffff))
ctx.setLineJoin(.round)
ctx.setLineWidth(26)
ctx.setStrokeColor(rgb(0xffffff))
ctx.drawPath(using: .fillStroke)

let image = ctx.makeImage()!
let rep = NSBitmapImageRep(cgImage: image)
let url = URL(fileURLWithPath: out)
try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
try rep.representation(using: .png, properties: [:])!.write(to: url)
print("Ikon mentve: \(out)")
