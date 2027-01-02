/// A sound number.
public struct SoundRow
{
   /// The number.
   public let number: Int

   /// Its song, or nil for an empty one.
   public let song: String?

   /// The player it plays on.
   public let player: String

   /// That player's number, or nil when there is none of that name.
   public let player_index: Int?

   /// Its name, or nil.
   public let name: String?

   /// Its song's priority.
   public let priority: Int

   /// Whether the player refuses songs with a lower priority than the playing one.
   public let has_start_check: Bool
}

/// The song table, which gives songs their sound numbers, the players and the mixer.
public enum SoundTable
{
   private static let MIXER_FIELDS = ["rate", "channels", "master_volume", "dac_bits", "output"]
   private static let NAME_KIND = "sound"

   /// The players, in the order they run in.
   public static func players(_ document: Document) -> [JsonObject] { document.data.objects("players") }

   /// The players' names.
   public static func player_names(_ document: Document) -> [String?] { players(document).map { $0.text("name") } }

   /// The song table.
   public static func sounds(_ document: Document) -> [SoundRow]
   {
      let players = players(document)
      let names = player_names(document)
      let priorities = Dictionary(document.data.objects("songs").map {
         ($0.text("key"), $0.integer("priority") ?? 0)
      }) { $1 }

      return (document.data.array("song_table")?.items ?? []).enumerated().map { index, value in
         let row = value.object ?? JsonObject()
         let song = row.text("song")
         let player = names.firstIndex(of: row.text("player"))
         return SoundRow(number: index, song: song, player: row.text("player") ?? "None", player_index: player,
                         name: row.text("name"), priority: song == nil ? 0 : priorities[song] ?? 0,
                         has_start_check: player.map { players[$0]["start_check"].flag == true } ?? false)
      }
   }

   /// A sound's number, from the number, its name or its song.
   public static func find(_ document: Document, _ text: String) throws -> Int
   {
      let rows = sounds(document)

      if !text.isEmpty && text.utf8.allSatisfy({ UInt8(ascii: "0")...UInt8(ascii: "9") ~= $0 })
      {
         guard let number = Int(text), number < rows.count else
         {
            throw DocumentError("sound \(text): the table has \(rows.count) entries")
         }

         return number
      }

      guard let row = rows.first(where: { $0.name == text }) ?? rows.first(where: { $0.song == text }) else
      {
         throw DocumentError("no sound \(JsonText.repr(text)) in the song table")
      }

      return row.number
   }

   /// Changes a sound's row.
   public static func change(_ document: Document, _ number: Int, _ change: (JsonObject) -> Void) throws
   {
      let table = document.data.array("song_table") ?? JsonArray()

      guard table.items.indices.contains(number) else
      {
         throw DocumentError("sound \(number): the table has \(table.count) entries")
      }

      try AudioManifest.edit(document, "Sound \(number)") { table[number].object.map(change) }
   }

   /// Gives a sound another song; nil empties it.
   public static func set_song(_ document: Document, _ number: Int, _ song: String?) throws
   {
      try change(document, number) { $0["song"] = .optional(song) }
   }

   /// Moves a sound to another player.
   public static func set_player(_ document: Document, of number: Int, _ player: String) throws
   {
      try change(document, number) { $0["player"] = .string(player) }
   }

   /// Names a sound; nil removes the name.
   public static func set_name(_ document: Document, _ number: Int, _ name: String?) throws
   {
      try change(document, number) { put_name($0, name) }
   }

   /// Gives a sound a song, a player and a name in one step; nil is none.
   public static func set(_ document: Document, _ number: Int, song: String?, player: String,
                          name: String?) throws
   {
      try change(document, number) {
         $0["song"] = .optional(song)
         $0["player"] = .string(player)
         put_name($0, name)
      }
   }

   /// Adds a sound at the end of the table and gives its number.
   @discardableResult
   public static func add(_ document: Document, song: String?, player: String, name: String? = nil) throws -> Int
   {
      let number = document.data.array("song_table")?.count ?? 0
      try AudioManifest.edit(document, "Add sound \(number)") {
         document.data.array_or_new("song_table").append(row(song, player, name))
      }
      return number
   }

   /// Removes the last sound. The others keep their numbers, which games use.
   public static func remove(_ document: Document, _ number: Int) throws
   {
      guard number >= 0, number == (document.data.array("song_table")?.count ?? 0) - 1 else
      {
         throw DocumentError("only the last sound can be removed (the numbers of the others would change); "
                             + "set an entry's song to none to empty it")
      }

      try AudioManifest.edit(document, "Remove sound \(number)") {
         document.data.array("song_table")?.items.removeLast()
      }
   }

   /// Changes a player; a new name goes into the song table too. What is nil stays.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - index: The player's number.
   ///   - name: Its new name.
   ///   - tracks: Its number of tracks.
   ///   - start_check: Whether it refuses lower priorities.
   public static func change_player(_ document: Document, _ index: Int, name: String? = nil, tracks: Int? = nil,
                                    start_check: Bool? = nil) throws
   {
      let players = players(document)

      guard players.indices.contains(index) else
      {
         throw DocumentError("player \(index): there are \(players.count)")
      }

      let player = players[index]
      let old = player.text("name")
      let new_name = name == old ? nil : name
      try new_name.map { try check_player_name(document, $0) }

      try AudioManifest.edit(document, "Player \(old ?? "None")") {
         if let new_name
         {
            player["name"] = .string(new_name)

            for row in document.data.objects("song_table") where row.text("player") == old
            {
               row["player"] = .string(new_name)
            }
         }

         if let tracks
         {
            player["tracks"] = .int(tracks)
         }

         if let start_check
         {
            player["start_check"] = .bool(start_check)
         }
      }
   }

   /// Adds a player and gives its number.
   @discardableResult
   public static func add_player(_ document: Document, name: String, tracks: Int, start_check: Bool) throws -> Int
   {
      try check_player_name(document, name)
      let index = players(document).count
      try AudioManifest.edit(document, "Add player \(name)") {
         document.data.array_or_new("players").append(
            ["name": .string(name), "tracks": .int(tracks), "start_check": .bool(start_check)])
      }
      return index
   }

   /// The tracks of all players with those of the clips.
   public static func track_total(_ document: Document) -> Int
   {
      // A wrong manifest may hold any number, so the sum may overflow.
      return players(document).reduce(AudioFormat.CLIP_TRACKS) { $0 &+ ($1.integer("tracks") ?? 0) }
   }

   /// Changes the mixer.
   public static func set_mixer(_ document: Document, _ field: String, _ value: Json) throws
   {
      guard MIXER_FIELDS.contains(field) else
      {
         throw DocumentError("\(field): the mixer's settings are \(MIXER_FIELDS.joined(separator: ", "))")
      }

      try AudioManifest.edit(document, "Mixer \(field)") { document.data.child_or_new("mixer")[field] = value }
   }

   /// A row of the table.
   static func row(_ song: String?, _ player: String, _ name: String?) -> Json
   {
      let made = JsonObject([("song", .optional(song)), ("player", .string(player))])
      put_name(made, name)
      return .object(made)
   }

   private static func check_player_name(_ document: Document, _ name: String) throws
   {
      if player_names(document).contains(name)
      {
         throw DocumentError("a player is called \(JsonText.repr(name)) already")
      }
   }

   private static func put_name(_ row: JsonObject, _ name: String?)
   {
      if let name, !name.isEmpty
      {
         row["name"] = .string(AudioManifest.full_key(name, NAME_KIND))
      }
      else
      {
         row.remove("name")
      }
   }
}
