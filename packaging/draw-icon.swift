import AppKit
let image=NSImage(size:NSSize(width:1024,height:1024))
image.lockFocus()
let panel=NSBezierPath(roundedRect:NSRect(x:64,y:64,width:896,height:896),xRadius:205,yRadius:205)
NSGradient(starting:NSColor(srgbRed:0.08,green:0.16,blue:0.23,alpha:1),ending:NSColor(srgbRed:0.13,green:0.37,blue:0.37,alpha:1))!.draw(in:panel,angle:60)
let p=NSBezierPath();p.move(to:NSPoint(x:261,y:329));p.line(to:NSPoint(x:261,y:695));p.line(to:NSPoint(x:512,y:463));p.line(to:NSPoint(x:763,y:695));p.line(to:NSPoint(x:763,y:329));p.lineWidth=62;p.lineJoinStyle = .round;p.lineCapStyle = .round
NSColor(srgbRed:0.61,green:0.91,blue:0.83,alpha:1).setStroke();p.stroke()
image.unlockFocus();let d=NSBitmapImageRep(data:image.tiffRepresentation!)!.representation(using:.png,properties:[:])!;try d.write(to:URL(fileURLWithPath:CommandLine.arguments[1]))
