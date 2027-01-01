/// Samples: their import from WAV files, their levels and their header.
public enum Samples
{
   private static let FOLDER = "samples"
   private static let SUFFIX = ".bin"
   private static let FIELDS = ["pitch", "loop", "loop_start", "length", "format"]

   /// Converts a WAV file.
   public static func convert(_ path: String, _ choices: WavChoices) throws -> ConvertedSample
   {
      let name = Files.name(of: path)

      do
      {
         return try WavFile(SoundFiles.read(path, shown: name)).convert(choices)
      }
      catch let error as AudioFormatError
      {
         throw DocumentError("\(name): \(error.message)")
      }
   }

   /// Imports a WAV file. Its data waits in memory until the manifest is saved.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - path: The WAV file.
   ///   - name: The sample's name.
   ///   - choices: How to convert it.
   ///   - replaces: Whether a sample of that name gets the new data.
   /// - Returns: The sample's key.
   @discardableResult
   public static func add(_ document: Document, from path: String, name: String, _ choices: WavChoices,
                          replaces: Bool = false) throws -> String
   {
      let key = AudioManifest.full_key(name, "sample")
      let old = try AudioManifest.replaced(document, key, "sample", replaces: replaces)
      let sample = try convert(path, choices)
      let file = old?.text("data") ?? SoundFiles.unique_path(document, folder: FOLDER,
                                                             stem: AudioManifest.file_stem(key), suffix: SUFFIX)
      let made = JsonObject([
         ("key", .string(key)), ("format", .string(sample.format)), ("pitch", .int(sample.pitch)),
         ("loop", .bool(sample.loop)), ("loop_start", .int(sample.loop_start)), ("length", .int(sample.length)),
         ("data", .string(file))])
      try AudioManifest.put(document, "samples", in_place_of: old, made, file: file, sample.data,
                            label: "Import \(Files.name(of: path)) as \(key)")
      return key
   }

   /// A sample's levels as playback reads them.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - key: The sample.
   ///   - limit: At most this many, or nil for all.
   public static func levels(_ document: Document, _ key: String, limit: Int? = nil) throws -> [Int]
   {
      let entry = try AudioManifest.entry(document, key)

      guard let file = entry.text("data") else
      {
         throw DocumentError("\(key): no 'data' file")
      }

      let data = try SoundFiles.read(document, file)
      let count = min(entry.integer("length") ?? 0, limit ?? Int.max)

      if entry.text("format") == AudioFormat.COMPRESSED_FORMAT
      {
         do
         {
            return try DpcmCode.decode(data, count: count)
         }
         catch
         {
            throw DocumentError("\(key): \(words(for: error))")
         }
      }

      guard data.count >= count else
      {
         throw DocumentError("\(key): \(data.count) bytes for \(count) samples")
      }

      return data.prefix(max(count, 0)).map { Int(Int8(bitPattern: $0)) }
   }

   /// Changes a field of a sample's header.
   public static func set_field(_ document: Document, _ key: String, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("\(field): a sample's fields are \(FIELDS.joined(separator: ", "))")
      }

      let entry = try AudioManifest.entry(document, key)
      try AudioManifest.edit(document, "\(field) of \(key)") { entry[field] = value }
   }
}
