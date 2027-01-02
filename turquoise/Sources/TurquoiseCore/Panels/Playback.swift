import Foundation

/// Runs a preview at the console's frame rate.
final class Playback
{
   private var started: Double?
   private var waiting: WaitingWork?

   var is_running: Bool { started != nil }

   /// The display frames since it started; 0 while it stands.
   var frame: Int { started.map { DisplayClock.frames(after: ProcessInfo.processInfo.systemUptime - $0) } ?? 0 }

   /// Starts from the first frame.
   /// - Parameter show: called for each frame.
   func start(_ host: PanelHost, _ show: @escaping () -> Void)
   {
      stop()
      started = ProcessInfo.processInfo.systemUptime
      step(host, show)
   }

   private func step(_ host: PanelHost, _ show: @escaping () -> Void)
   {
      waiting = host.later(DisplayClock.FRAME_SECONDS)
      { [weak self] in
         if self?.is_running == true
         {
            self?.step(host, show)
            show()
         }
      }
   }

   func stop()
   {
      waiting?.cancel()
      (waiting, started) = (nil, nil)
   }
}
