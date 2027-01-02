/// The engine's audio core, for listening in the editor: players and tracks run the songs' commands, notes take
/// channels, the sampled ones are mixed into a ring and the tones are played by `ToneModel`. The numbers are the
/// engine's (src/audio), so a render gives the samples that the engine's own renderer gives.
final class SoundCore
{
   /// No channel.
   static let NONE = 0xFF

   /// The place of the first tone channel; those for samples come before.
   static let TONES_FIRST = 12

   /// The bits of a channel's status that say it sounds.
   static let CHANNEL_ON = CHANNEL_START | CHANNEL_STOP | CHANNEL_ECHO | CHANNEL_PHASE

   /// The bit of a player's status that says it is paused or done.
   static let PLAYER_PAUSED: UInt32 = 0x8000_0000

   /// The bits of a player's status that say which tracks run.
   static let PLAYER_TRACKS: UInt32 = 0xFFFF

   static let CHANNEL_START = 0x80
   static let CHANNEL_STOP = 0x40
   static let CHANNEL_DECODER = 0x20
   static let CHANNEL_LOOP = 0x10
   static let CHANNEL_ECHO = 0x04

   /// The bits that hold the envelope's phase, one of the four that follow.
   static let CHANNEL_PHASE = 0x03
   static let PHASE_ATTACK = 3
   static let PHASE_DECAY = 2
   static let PHASE_SUSTAIN = 1
   static let PHASE_RELEASE = 0

   static let TRACK_EXISTS = 0x80
   static let TRACK_START = 0x40
   static let TRACK_CHANGES = 0x0F
   static let VOLUME_SET = 0x01
   static let VOLUME_CHANGED = 0x03
   static let PITCH_SET = 0x04
   static let PITCH_CHANGED = 0x0C

   static let TEMPO_START = 150
   static let BYTE_MASK = 0xFF
   static let BYTE_BITS = 8
   static let TWICE = 2
   static let LEVEL_MAX = 255
   static let CALLS_MAX = 3

   private static let CLIP_PLAYERS = 2
   private static let TONE_CHANNELS = 4
   private static let NO_SOUND = 0xFFFF
   private static let REVERB_MASK = 0x7F

   /// A track of a player.
   final class Track
   {
      var voice = PlayedVoice()

      /// Where the calls it is in go on.
      var stack: [Int] = []

      /// Its place in the song.
      var offset = 0
      var flags = 0

      /// Ticks until its next command.
      var wait = 0
      var repeats = 0
      var hold = 0
      var start_offset = 0

      /// The command that arguments without one repeat.
      var running = 0
      var program = 0
      var gate = 0
      var key = 0
      var velocity = 0
      var key_offset = 0
      var pitch_offset = 0
      var transpose = 0
      var tune = 0
      var bend = 0
      var bend_range = 0
      var volume = 0
      var volume_scale = 0
      var pan = 0
      var right = 0
      var left = 0
      var mod = 0
      var mod_depth = 0
      var mod_type = 0
      var lfo_speed = 0
      var lfo_phase = 0
      var lfo_delay = 0
      var lfo_delay_left = 0
      var priority = 0
      var echo_volume = 0
      var echo_length = 0

      /// The newest of its channels; each knows the next one.
      var channel = NONE

      /// - Parameter offset: Its place in the song.
      init(at offset: Int = 0)
      {
         self.offset = offset
      }
   }

   /// A channel for samples or tones.
   final class Channel
   {
      var voice = PlayedVoice()
      var status = 0

      /// Its track, counted from 1 over all players, or 0.
      var track = 0
      var previous = NONE
      var next = NONE

      /// The key it sounds at, and the one of its note: those of drums differ.
      var key = 0
      var played_key = 0
      var velocity = 0
      var priority = 0
      var gate = 0
      var drum_pan = 0
      var right = 0
      var left = 0
      var attack = 0
      var decay = 0
      var sustain = 0
      var release = 0
      var echo_volume = 0
      var echo_length = 0
      var envelope = 0
      var frequency: UInt32 = 0

      // Samples only.
      var position = 0
      var count = 0
      var fraction: UInt32 = 0
      var envelope_right = 0
      var envelope_left = 0

      // Tones only.
      var goal = 0
      var sustain_goal = 0
      var counter = 0
      var pan = 0
      var pan_mask = 0
      var control = 0
      var changes = 0
      var length = 0
      var sweep = 0
      var loaded_wave: PlayedWave?

      var is_on: Bool { status & CHANNEL_ON != 0 }
   }

   /// A player.
   final class Player
   {
      /// Its first track, and how many it has.
      let first: Int
      let count: Int
      let has_start_check: Bool
      var song: PlayedSong?
      var status = PLAYER_PAUSED
      var clock = 0
      var sound = NO_SOUND
      var priority = 0
      var tempo = 0
      var tempo_left = 0

      init(first: Int, count: Int, has_start_check: Bool)
      {
         self.first = first
         self.count = count
         self.has_start_check = has_start_check
      }
   }

   let bank: SoundBank
   let is_mono: Bool
   let channels: [Channel]
   var tones: ToneModel
   var tracks: [Track]
   var variables = Array(repeating: 0, count: SongCommands.VAR_BYTES)

   /// Frames until a tone's envelope makes an extra step.
   var envelope_frame = 0
   let mixer: SampleMixer

   private let players: [Player]
   private var has_started = false

   /// Makes a core ready to play.
   /// - Parameters:
   ///   - bank: What it plays.
   ///   - is_mono: Whether both sides get the same, whatever the manifest says.
   ///   - is_fine: Whether it mixes four times the samples, in 16 bits.
   init(_ bank: SoundBank, is_mono: Bool, is_fine: Bool)
   {
      self.bank = bank
      self.is_mono = is_mono || !bank.is_stereo
      mixer = SampleMixer(rate_index: bank.rate_index, master_volume: bank.master_volume, is_fine: is_fine)
      tones = ToneModel(is_stereo: !self.is_mono)
      channels = (0..<SoundCore.TONES_FIRST + SoundCore.TONE_CHANNELS).map { _ in Channel() }

      for index in 0..<SoundCore.TONE_CHANNELS
      {
         channels[SoundCore.TONES_FIRST + index].pan_mask = SoundCore.TONE_PAN_BASE << index
      }

      let clip_players = Array(repeating: (tracks: AudioFormat.CLIP_TRACKS / SoundCore.CLIP_PLAYERS,
                                           has_start_check: false), count: SoundCore.CLIP_PLAYERS)
      var players: [Player] = []
      var first = 0

      for player in bank.players + clip_players
      {
         players.append(Player(first: first, count: player.tracks, has_start_check: player.has_start_check))
         first += player.tracks
      }

      self.players = players
      tracks = (0..<first).map { _ in Track() }
   }

   /// Plays a sound of the song table.
   func play(sound: Int)
   {
      let (song, player) = bank.sounds[sound]
      start(players[player], song, sound)
   }

   /// The player a sound of the song table plays on.
   func player(of sound: Int) -> Int { bank.sounds[sound].player }

   /// Plays a clip. Gives the player it plays on.
   func play(clip: Int, _ options: ClipOptions) -> Int
   {
      let own = bank.players.count
      var chosen = own
      var oldest = 0

      for index in own..<players.count
      {
         if tracks[players[index].first].flags == 0 && !has_channel(index)
         {
            chosen = index
            break
         }

         if oldest < players[index].clock
         {
            (oldest, chosen) = (players[index].clock, index)
         }
      }

      start(players[chosen], options.song(bank.clips[clip]), clip)
      return chosen
   }

   /// Whether a player has ended; a clip has when its first track has no channel left.
   func has_ended(_ player: Int) -> Bool
   {
      if player >= bank.players.count
      {
         return !has_channel(player)
      }

      return !is_playing(players[player])
   }

   /// Whether a player has tracks that have not run their end; a clip only counts while it is heard.
   func has_tracks(_ player: Int) -> Bool
   {
      if player >= bank.players.count
      {
         return has_channel(player)
      }

      return tracks(of: players[player]).contains { $0.flags & SoundCore.TRACK_EXISTS != 0 }
   }

   /// Runs one frame.
   /// - Parameter output: Gets the frame's samples, left and right in turn.
   func run_frame(_ output: UnsafeMutableBufferPointer<Int16>) throws
   {
      if has_started
      {
         mixer.next_segment()
      }

      has_started = true

      for player in players
      {
         try run_player(player)
      }

      run_tones()
      mixer.mix(channels[..<bank.channels])
      mixer.play_out(&tones, output)
   }

   /// What each player, track and channel does now.
   func state() -> SoundFrame
   {
      let used = channels.indices.filter { $0 < bank.channels || $0 >= SoundCore.TONES_FIRST }
      return SoundFrame(
         players: players.map {
            PlayerState(sound: $0.sound, status: $0.status, clock: $0.clock, priority: $0.priority)
         },
         tracks: tracks.map {
            TrackState(key: $0.key, velocity: $0.velocity, volume: $0.volume, program: $0.program, offset: $0.offset,
                       is_running: $0.flags & SoundCore.TRACK_EXISTS != 0)
         },
         channels: used.map {
            let channel = channels[$0]
            return ChannelState(index: $0, status: channel.status, track: channel.track, key: channel.key,
                                velocity: channel.velocity, priority: channel.priority, level: channel.envelope)
         })
   }

   /// Each track's player and its number there.
   func owners() -> [(player: Int, track: Int)]
   {
      return players.enumerated().flatMap { index, player in (0..<player.count).map { (index, $0) } }
   }

   /// A player's tracks.
   func tracks(of player: Player) -> ArraySlice<Track>
   {
      return tracks[player.first..<player.first + player.count]
   }

   /// A track's channels, the newest first. They are read up front, so that one can be taken away meanwhile.
   func channels(of track: Track) -> [Channel]
   {
      var found: [Channel] = []
      var index = track.channel

      while index != SoundCore.NONE
      {
         found.append(channels[index])
         index = channels[index].next
      }

      return found
   }

   /// Takes a channel from its track.
   func unlink(_ channel: Channel)
   {
      if channel.track == 0
      {
         return
      }

      if channel.previous != SoundCore.NONE
      {
         channels[channel.previous].next = channel.next
      }
      else
      {
         tracks[channel.track - 1].channel = channel.next
      }

      if channel.next != SoundCore.NONE
      {
         channels[channel.next].previous = channel.previous
      }

      channel.track = 0
   }

   private func is_playing(_ player: Player) -> Bool
   {
      return player.status & SoundCore.PLAYER_TRACKS != 0 && player.status & SoundCore.PLAYER_PAUSED == 0
   }

   private func has_channel(_ player: Int) -> Bool
   {
      let first = players[player].first
      let channel = tracks[first].channel
      return channel != SoundCore.NONE && channels[channel].track == first + 1
   }

   private func start(_ player: Player, _ song: PlayedSong, _ sound: Int)
   {
      let is_waiting = player.song != nil && tracks[player.first].flags & SoundCore.TRACK_START != 0

      if player.has_start_check && (is_waiting || is_playing(player)) && player.priority > song.priority
      {
         return
      }

      player.status = 0
      player.song = song
      player.sound = sound
      player.priority = song.priority
      player.clock = 0
      player.tempo = SoundCore.TEMPO_START
      player.tempo_left = 0

      for (index, track) in tracks(of: player).enumerated()
      {
         silence(track)
         track.flags = 0

         if index < song.tracks.count
         {
            track.flags = SoundCore.TRACK_EXISTS | SoundCore.TRACK_START
            track.channel = SoundCore.NONE
            track.offset = song.tracks[index]
         }
      }

      mixer.reverb = song.reverb.map { $0 & SoundCore.REVERB_MASK } ?? mixer.reverb
   }

   /// Stops a track's channels at once.
   private func silence(_ track: Track)
   {
      if track.flags & SoundCore.TRACK_EXISTS == 0
      {
         return
      }

      for channel in channels(of: track)
      {
         if channel.status != 0 && channel.voice.kind.is_tone
         {
            stop_tone(channel.voice.kind)
         }

         channel.status = 0
         channel.track = 0
      }

      track.channel = SoundCore.NONE
   }
}
