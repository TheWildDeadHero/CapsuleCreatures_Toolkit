/// The plugins' commands: a form for the chosen one, and what it prints.
final class PluginCommandsPanel: PluginRunPanel
{
   static let COMMANDS = "commands"
   private static let LIST_WIDTH = 260.0
   private static let TITLE = "Run command"

   /// The choice that leaves an argument out.
   private static let LEFT_OUT = "(not given)"

   private var picked: String?

   /// What was filled in, by the command and the argument's title.
   private var values: [String: [String: String]] = [:]

   private var command: PluginCommand?
   {
      let all = plugins.registry.commands
      return all.first { $0.shown == picked } ?? all.first
   }

   private func run(_ command: PluginCommand)
   {
      attempt(PluginCommandsPanel.TITLE)
      {
         let words = try command.words(values[command.shown] ?? [:], project: plugins.document.path)
         try runs.start(try plugins.tools().command(command.shown, words))
      }
   }

   private func field(_ command: PluginCommand, _ argument: PluginCommand.Argument) -> Node
   {
      let value = values[command.shown]?[argument.title] ?? ""
      let set: (String) -> Void = { [weak self] in
         self?.values[command.shown, default: [:]][argument.title] = $0
         self?.refresh()
      }

      if !argument.takes_value
      {
         return .check(argument.title, !value.isEmpty) { set($0 ? PluginCommand.ON : "") }
      }

      if !argument.choices.isEmpty, !argument.takes_several, !argument.repeats
      {
         return .choice(argument.title, [PluginCommandsPanel.LEFT_OUT] + argument.choices,
                        value.isEmpty ? PluginCommandsPanel.LEFT_OUT : value)
         {
            set($0 == PluginCommandsPanel.LEFT_OUT ? "" : $0)
         }
      }

      let is_list = argument.takes_several || argument.repeats
      let hint = is_list ? "several, with spaces between; quote those with spaces" : ""
      return .row(.text(argument.title + (argument.is_required ? " (needed)" : ""), value,
                        placeholder: argument.missing ?? hint, set).with(fills: true),
                  .button("File...")
                  { [weak self] in
                     if let path = self?.host.open_file(FileQuestion(argument.title, []))
                     {
                        set(argument.takes_several || argument.repeats ? ShellWords.join([path]) : path)
                     }
                  }.with(tip: "Fill in a file's path"))
   }

   private func form(_ command: PluginCommand) -> Node
   {
      let fields = command.arguments.map { argument in
         argument.help.isEmpty ? field(command, argument) : field(command, argument).with(tip: argument.help)
      }
      return .column(
         .label(command.shown, .heading),
         .label(command.help),
         .scroll(.column(fields)).with(fills: true),
         .row(.button("Run", is_primary: true) { [weak self] in self?.run(command) }
                 .with(tip: "The game is saved first; what the command changes is read again")))
   }

   override func view() -> Node
   {
      if let waiting_view
      {
         return waiting_view
      }

      guard let command else
      {
         return .column(.label("No plugin of this game has a command", .heading))
      }

      let registry = plugins.registry
      let entries = registry.commands.map { command in
         ListEntry(command.shown, command.name,
                   detail: registry.plugins.first { $0.id == command.plugin }?.title ?? command.plugin,
                         tip: command.help)
      }
      let list = EntryList(entries, selected: command.shown) { [weak self] in
         self?.picked = $0
         self?.refresh()
      }

      return .column(
         .split(is_horizontal: true,
                Node(.list(list)).with(key: PluginCommandsPanel.COMMANDS, width: PluginCommandsPanel.LIST_WIDTH),
                form(command).with(key: command.shown, fills: true)).with(fills: true),
         log_view)
   }
}
