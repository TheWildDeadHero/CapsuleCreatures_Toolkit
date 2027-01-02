/// A command of a plugin, run as `capsule-studio GROUP NAME`, with what a form needs to fill it in.
struct PluginCommand
{
   struct Argument
   {
      /// Its name in the command's help.
      let name: String

      /// What it is given with, such as "--out"; none: it goes by its place.
      let flags: [String]
      let help: String

      /// Whether it takes a value; else it is there or not.
      let takes_value: Bool

      /// Whether it takes several values, and whether it is given once for each.
      let takes_several: Bool
      let repeats: Bool
      let is_required: Bool

      /// The values it takes; none: any.
      let choices: [String]

      /// The value it has when it is left out, or nil.
      let missing: String?

      /// What it is called in a form.
      var title: String { flags.last ?? name }

      init(_ data: JsonObject)
      {
         name = data.text("name") ?? ""
         flags = data.texts("flags")
         help = data.text("help") ?? ""
         takes_value = data["takes_value"].flag != false
         takes_several = data["takes_several"].flag == true
         repeats = data["repeats"].flag == true
         is_required = data["is_required"].flag == true
         choices = data.texts("choices")
         missing = data.text("default")
      }
   }

   /// What a ticked argument without a value has in a form.
   static let ON = "on"

   private static let PROJECT = "--project"

   let plugin: String
   let group: String
   let name: String
   let help: String
   let arguments: [Argument]

   var shown: String { "\(group) \(name)" }

   init(_ data: JsonObject)
   {
      plugin = data.text("plugin") ?? ""
      group = data.text("group") ?? ""
      name = data.text("name") ?? ""
      help = data.text("help") ?? ""
      arguments = data.objects("arguments").map(Argument.init)
   }

   /// The words of the command line after the program's name.
   /// - Parameter values: what was filled in, by the arguments' titles; several values are written as a shell reads
   /// them.
   func words(_ values: [String: String], project: String) throws -> [String]
   {
      var places: [String] = []
      var flagged: [String] = []

      for argument in arguments
      {
         let value = values[argument.title] ?? ""

         guard !value.isEmpty else
         {
            if argument.is_required
            {
               throw DocumentError("\(shown): \(argument.title) is needed")
            }

            continue
         }

         let given = argument.takes_several || argument.repeats ? try ShellWords.split(value) : [value]

         guard let flag = argument.flags.last else
         {
            places += given
            continue
         }

         if !argument.takes_value
         {
            flagged.append(flag)
         }
         else if argument.repeats || given.count == 1
         {
            // One word, so a value that starts with "-" is not read as a flag.
            flagged += given.flatMap { flag.hasPrefix("--") ? ["\(flag)=\($0)"] : [flag, $0] }
         }
         else
         {
            flagged += [flag] + given
         }
      }

      // What goes by its place comes last, after "--", for the same reason.
      return [PluginCommand.PROJECT, project, group, name] + flagged + (places.isEmpty ? [] : ["--"] + places)
   }
}
