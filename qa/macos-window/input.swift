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

switch args.first {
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
    guard args.count == 2, let key = UInt16(args[1]), CGPreflightPostEventAccess() else { fail("native key-post permission unavailable") }
    for down in [true,false] {
        guard let event = CGEvent(keyboardEventSource:nil, virtualKey:key, keyDown:down) else { fail("key event unavailable") }
        event.flags = [.maskCommand,.maskShift]
        event.post(tap:.cghidEventTap)
        usleep(35000)
    }
default: fail("unknown native QA action")
}
