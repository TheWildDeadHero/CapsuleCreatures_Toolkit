import Foundation

/// A sound that plays.
public protocol PlayingSound: AnyObject
{
   /// Seconds played so far, or nil once it has ended.
   var position: Double? { get }

   /// Stops it.
   func stop()
}

/// What the Audio page asks of the computer to be heard. Tests give it `SilentSounds`.
public protocol SoundHost: AnyObject
{
   /// Plays a WAV file held in memory. Throws when the computer has no sound.
   func play(_ wav: [UInt8]) throws -> PlayingSound

   /// Opens a file or folder in the program the system has for it.
   func open_outside(_ path: String)

   /// Runs work beside the window, then tells it on the window's thread.
   func background(_ work: @escaping () -> Void, then done: @escaping () -> Void)
}

/// A computer without sound: it keeps what it should have played. Work runs at once.
public final class SilentSounds: SoundHost
{
   /// A sound whose time a test sets.
   public final class Sound: PlayingSound
   {
      public var position: Double? = 0

      public func stop() { position = nil }
   }

   /// The WAV files played and the paths opened, oldest first.
   public private(set) var played: [[UInt8]] = []
   public private(set) var opened: [String] = []

   /// What plays now.
   public private(set) var playing: Sound?

   public init() {}

   public func play(_ wav: [UInt8]) throws -> PlayingSound
   {
      let sound = Sound()
      played.append(wav)
      playing = sound
      return sound
   }

   public func open_outside(_ path: String) { opened.append(path) }

   public func background(_ work: @escaping () -> Void, then done: @escaping () -> Void)
   {
      work()
      done()
   }
}

/// The time of a sound that can't be heard, so that the playhead runs all the same.
final class SilentTime: PlayingSound
{
   private let start = Date()
   private let length: Double
   private var is_stopped = false

   init(length: Double)
   {
      self.length = length
   }

   var position: Double?
   {
      let seconds = Date().timeIntervalSince(start)
      return is_stopped || seconds >= length ? nil : seconds
   }

   func stop() { is_stopped = true }
}
