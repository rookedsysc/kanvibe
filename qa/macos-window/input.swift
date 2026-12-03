import AppKit
import Carbon
import ApplicationServices
import CoreGraphics
import Foundation

let args = Array(CommandLine.arguments.dropFirst())
func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data((text + "\n").utf8))
    exit(2)
}

func inputID(_ source: TISInputSource) -> String {
    guard let id = TISGetInputSourceProperty(source, kTISPropertyInputSourceID) else { return "" }
    return Unmanaged<CFString>.fromOpaque(id).takeUnretainedValue() as String
}

func attribute(_ element: AXUIElement, _ key: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &value) == .success else { return nil }
    return value
}

func closeItem(_ pid: Int32) -> AXUIElement? {
    let app = AXUIElementCreateApplication(pid)
    guard let value = attribute(app, "AXMenuBar") else { return nil }
    let bar = value as! AXUIElement
    let children = attribute(bar, "AXChildren") as? [AXUIElement] ?? []
    for child in children where attribute(child, "AXTitle") as? String == "Window" {
        let menus = attribute(child, "AXChildren") as? [AXUIElement] ?? []
        for menu in menus {
            let items = attribute(menu, "AXChildren") as? [AXUIElement] ?? []
            if let item = items.first(where: { attribute($0, "AXTitle") as? String == "Close Window" }) { return item }
        }
    }
    return nil
}

switch args.first {
case "watch-menu":
    guard args.count == 2, let pid = Int32(args[1]), let original = closeItem(pid) else { fail("Window > Close Window not found") }
    while readLine() != nil {
        guard let current = closeItem(pid) else { fail("Close Window item disappeared") }
        let key = attribute(current, "AXMenuItemCmdChar") as? String ?? ""
        let state: [String:Any] = [
            "codes": key.unicodeScalars.map { Int($0.value) },
            "modifiers": (attribute(current, "AXMenuItemCmdModifiers") as? NSNumber)?.intValue ?? -1,
            "glyph": (attribute(current, "AXMenuItemCmdGlyph") as? NSNumber)?.intValue ?? -1,
            "sameItem": CFEqual(original, current)
        ]
        let json = try! JSONSerialization.data(withJSONObject: state)
        FileHandle.standardOutput.write(json)
        FileHandle.standardOutput.write(Data([10]))
    }
case "list":
    guard args.count == 2, let pid = Int(args[1]),
          let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String:Any]] else { fail("window list unavailable") }
    let ids = list.compactMap { row -> Int? in
        guard row[kCGWindowOwnerPID as String] as? Int == pid,
              row[kCGWindowLayer as String] as? Int == 0,
              let rect = row[kCGWindowBounds as String] as? [String:Any],
              ((rect["Width"] as? NSNumber)?.intValue ?? 0) > 250 else { return nil }
        return row[kCGWindowNumber as String] as? Int
    }
    print(ids.map(String.init).joined(separator: " "))
case "activate":
    guard args.count == 2, let pid = Int32(args[1]), let app = NSRunningApplication(processIdentifier:pid),
          app.activate(options: [.activateAllWindows, .activateIgnoringOtherApps]) else { fail("cannot activate application") }
case "permissions":
    print("eventPosting=\(CGPreflightPostEventAccess()) capture=\(CGPreflightScreenCaptureAccess()) accessibility=\(AXIsProcessTrusted())")
case "source":
    print(inputID(TISCopyCurrentKeyboardInputSource().takeRetainedValue()))
case "select-source":
    guard args.count == 2 else { fail("missing input source") }
    let filter = [kTISPropertyInputSourceID as String: args[1]] as CFDictionary
    let sources = TISCreateInputSourceList(filter, true).takeRetainedValue() as NSArray
    guard let entry = sources.firstObject else { fail("input source unavailable: "+args[1]) }
    let input = entry as! TISInputSource
    let all = TISCreateInputSourceList(nil, true).takeRetainedValue() as NSArray
    for candidate in all {
        let source = candidate as! TISInputSource
        if inputID(source) == "com.apple.inputmethod.Korean" {
            print("parent enable status", TISEnableInputSource(source))
        }
    }
    // Selection can be delivered by the input-method process after TISSelectInputSource returns.
    let enable = TISEnableInputSource(input)
    let select = TISSelectInputSource(input)
    for _ in 0..<30 {
        RunLoop.current.run(until: Date(timeIntervalSinceNow:0.1))
        if inputID(TISCopyCurrentKeyboardInputSource().takeRetainedValue()) == args[1] { exit(0) }
    }
    let current = inputID(TISCopyCurrentKeyboardInputSource().takeRetainedValue())
    fail("TIS selection failed: enable \(enable), select \(select), current \(current)")
case "key":
    guard (2...3).contains(args.count), let key = UInt16(args[1]), CGPreflightPostEventAccess() else { fail("native key-post permission unavailable") }
    let flags: CGEventFlags
    switch args.count == 3 ? args[2] : "command-shift" {
    case "command-option": flags = [.maskCommand, .maskAlternate]
    case "none": flags = []
    case "command-shift": flags = [.maskCommand, .maskShift]
    default: fail("unknown native shortcut modifiers")
    }
    for down in [true,false] {
        guard let event = CGEvent(keyboardEventSource:nil, virtualKey:key, keyDown:down) else { fail("key event unavailable") }
        event.flags = flags
        event.post(tap:.cghidEventTap)
        usleep(35000)
    }
default: fail("unknown native QA action")
}
