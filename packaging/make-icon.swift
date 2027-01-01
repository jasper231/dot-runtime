import AppKit
let root = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
let sizes: [(Int, String)] = [(16,"16x16"),(32,"16x16@2x"),(32,"32x32"),(64,"32x32@2x"),(128,"128x128"),(256,"128x128@2x"),(256,"256x256"),(512,"256x256@2x"),(512,"512x512"),(1024,"512x512@2x")]
for (n, name) in sizes {
    let size = CGFloat(n)
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: n, pixelsHigh: n, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    NSColor.clear.setFill()
    NSBezierPath(rect: NSRect(x:0,y:0,width:size,height:size)).fill()
    let inset = size * 0.085
    let rect = NSRect(x:inset, y:inset, width:size-2*inset, height:size-2*inset)
    let tile = NSBezierPath(roundedRect: rect, xRadius:size*0.18, yRadius:size*0.18)
    NSColor.white.setFill(); tile.fill()
    NSColor(white:0.88,alpha:1).setStroke()
    tile.lineWidth = max(0.5,size*0.0025); tile.stroke()
    let font = NSFont(name: "HelveticaNeue-Bold", size: size * 0.40) ?? NSFont.boldSystemFont(ofSize: size * 0.40)
    let attrs: [NSAttributedString.Key: Any] = [.font:font,.foregroundColor:NSColor.black,.kern:-size*0.019]
    let text = NSAttributedString(string:"DR",attributes:attrs)
    let bounds = text.size()
    text.draw(at:NSPoint(x:(size-bounds.width)/2, y:(size-bounds.height)/2+size*0.014))
    NSGraphicsContext.restoreGraphicsState()
    try bitmap.representation(using:.png, properties:[:])!.write(to:root.appendingPathComponent("icon_\(name).png"))
}
