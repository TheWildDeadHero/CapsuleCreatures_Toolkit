import AppKit

// The delegate lives as long as the process: NSApplication holds it weakly.
let delegate = MainActor.assumeIsolated { AppDelegate() }

MainActor.assumeIsolated
{
   NSApplication.shared.setActivationPolicy(.regular)
   NSApplication.shared.delegate = delegate
}

NSApplication.shared.run()
