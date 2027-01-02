/// Shows and changes the build settings of a project manifest. Every change is one undo step.
enum BuildSettingEdits
{
   /// One setting of the open project.
   struct Row
   {
      let setting: BuildSetting

      /// The value that counts: the given one, else the engine's.
      let value: Int

      /// Whether the manifest gives it.
      let is_given: Bool

      /// Why the given value is refused, or nil.
      let error: String?

      var shown: String { setting.show(value) }
   }

   /// The ROM wait states the engine's costs are counted with: the first access and the following ones.
   private static let EXPECTED_WAITS: (Json, Json) = (3, 1)

   private static func build(_ project: Document) throws -> JsonObject
   {
      guard let build = project.data.get(BuildSettings.KEY, missing: [:]).object else
      {
         throw DocumentError("\"build\" must be an object; fix project.json by hand")
      }

      return build
   }

   /// Every setting. One with a refused value has the engine's value and the reason, so it can be corrected.
   static func rows(_ project: Document) throws -> [Row]
   {
      let build = try build(project)

      return BuildSettings.ALL.map { setting in
         guard build.has(setting.key) else
         {
            return Row(setting: setting, value: setting.default_value, is_given: false, error: nil)
         }

         do
         {
            return Row(setting: setting, value: try setting.parse(build[setting.key]), is_given: true, error: nil)
         }
         catch
         {
            return Row(setting: setting, value: setting.default_value, is_given: true, error: words(for: error))
         }
      }
   }

   /// What the build would refuse, and warnings about values it takes.
   static func problems(_ project: Document) -> [(is_error: Bool, text: String)]
   {
      let values: [String: Int]

      do
      {
         values = try BuildSettings.parse(project.data[BuildSettings.KEY])
      }
      catch
      {
         return [(true, words(for: error))]
      }

      let waits = values[BuildSettings.WAIT_STATES] ??
                  BuildSettings.setting(BuildSettings.WAIT_STATES)?.default_value ?? 0
      let (first, second) = (WaitStates.choice("ws0_first", in: waits), WaitStates.choice("ws0_second", in: waits))
      var found: [(Bool, String)] = []

      if (first, second) != EXPECTED_WAITS
      {
         found.append((false, "ROM wait states are \(first.words)/\(second.words): the VRAM queue's cost table " +
                              "assumes 3/1, so ROM uploads may take longer than it estimates"))
      }

      if WaitStates.choice("prefetch", in: waits) != "on"
      {
         found.append((false, "the prefetch buffer is off: code in ROM runs noticeably slower"))
      }

      return found
   }

   /// Sets a setting.
   static func set(_ project: Document, _ key: String, _ raw: Json) throws
   {
      guard let setting = BuildSettings.setting(key) else
      {
         throw DocumentError("unknown build setting \(JsonText.repr(key)) (known: " +
                             "\(BuildSettings.ALL.map(\.key).joined(separator: ", ")))")
      }

      let stored = setting.stored(try setting.parse(raw))
      _ = try build(project)

      try project.edit("Set \(key)")
      {
         project.data.child_or_new(BuildSettings.KEY)[key] = stored
      }
   }

   /// Takes a setting out, so the engine's own value counts.
   static func clear(_ project: Document, _ key: String) throws
   {
      guard BuildSettings.setting(key) != nil else
      {
         throw DocumentError("unknown build setting \(JsonText.repr(key))")
      }

      guard try build(project).has(key) else
      {
         return
      }

      try project.edit("Use the default \(key)")
      {
         let build = project.data.child_or_new(BuildSettings.KEY)
         build.remove(key)

         if build.count == 0
         {
            project.data.remove(BuildSettings.KEY)
         }
      }
   }

   /// Changes parts of the wait states and keeps the others.
   static func set_waits(_ project: Document, _ changes: [(String, Json)]) throws
   {
      let current = try rows(project).first { $0.setting.key == BuildSettings.WAIT_STATES }?.value ?? 0
      try set(project, BuildSettings.WAIT_STATES, .int(WaitStates.change(current, changes)))
   }
}
