import AVFoundation
import AppKit
import TurquoiseCore

/// The Mac's sound, for the Audio page.
final class SpeakerHost: SoundHost
{
   /// Why a sound can't be played.
   private static let NO_SOUND = "this Mac has no sound output"

   func play(_ wav: [UInt8]) throws -> PlayingSound
   {
      let player = try AVAudioPlayer(data: Data(wav))

      guard player.play() else
      {
         throw DocumentError(SpeakerHost.NO_SOUND)
      }

      return SpeakerSound(player)
   }

   func open_outside(_ path: String)
   {
      MainActor.assumeIsolated { _ = NSWorkspace.shared.open(URL(fileURLWithPath: path)) }
   }

   func background(_ work: @escaping () -> Void, then done: @escaping () -> Void)
   {
      let item = DispatchWorkItem(block: work)
      item.notify(queue: .main, execute: done)
      DispatchQueue.global(qos: .userInitiated).async(execute: item)
   }
}

/// A sound that plays from memory.
private final class SpeakerSound: PlayingSound
{
   private let player: AVAudioPlayer

   init(_ player: AVAudioPlayer)
   {
      self.player = player
   }

   var position: Double? { player.isPlaying ? player.currentTime : nil }

   func stop() { player.stop() }
}
