/// The statements the block editor offers to insert.
public enum LogicPalette
{
   /// A statement to insert.
   public struct Entry
   {
      public let group: String
      public let label: String

      /// Its code, or nil when the battle has no name for it.
      public let text: String?
   }

   private typealias Template = (label: String, text: String)

   /// The statements by group; {LIST} stands for the first name of a list.
   private static let GROUPS: [(name: String, templates: [Template])] = [
      ("Control", [
         ("if", "if holder.alive {}"),
         ("if / else", "if holder.alive {} else {}"),
         ("chance", "chance 1/2 {}"),
         ("odds", "if odds(1, 2) {}"),
         ("repeat", "repeat 2 max 2 {}"),
         ("for each", "for each in foes(holder) {}"),
      ]),
      ("Values", [
         ("let", "let n = 0;"),
         ("assign", "holder.counter({volatiles}) = 1;"),
      ]),
      ("Actions", [
         ("damage", "damage;"),
         ("damage_hp", "damage_hp target 1;"),
         ("heal", "heal holder 1;"),
         ("inflict", "inflict target {statuses};"),
         ("cure", "cure holder;"),
         ("stage", "stage target {stages} -1;"),
         ("volatile on", "vol_on target {volatiles};"),
         ("volatile off", "vol_off target {volatiles};"),
         ("weather", "weather {weathers} 5;"),
         ("switch", "switch holder;"),
         ("lock", "lock user;"),
         ("unlock", "unlock user;"),
         ("use move", "use_move user {moves};"),
         ("consume item", "consume_item holder;"),
         ("set types", "set_types holder {types};"),
         ("restore", "restore holder {resources};"),
         ("raise", "raise holder {move_resources} 1;"),
         ("stage (silent)", "stage target {stages} -1 silent;"),
         ("reset stages", "reset_stages target;"),
         ("delay", "delay target dealt 2;"),
         ("reward", "reward 1;"),
         ("end battle", "end_battle;"),
         ("delay hit", "delay_hit target 2 {delayed_hits};"),
         ("use move unless", "use_move user user.targeted_by unless {move_flags};"),
      ]),
      ("Results", [
         ("modify", "modify by 1.5;"),
         ("immune", "immune;"),
         ("block", "block;"),
         ("absorb", "absorb;"),
         ("stop", "stop;"),
         ("fail", "fail;"),
         ("return", "return;"),
         ("yield", "yield;"),
         ("ask", "ask switch_target holder into picked;"),
      ]),
      ("Presentation", [
         ("text", "text {texts};"),
         ("say", "say {messages} at holder;"),
         ("announce", "announce;"),
         ("cue", "cue {cues};"),
      ]),
      ("Growth", [
         ("form", "form holder {forms};"),
         ("transform", "transform holder;"),
         ("train", "train holder {stats} 1;"),
      ]),
      ("Field", [
         ("start field effect", "field_effect start {field_effects} 100;"),
         ("encounter rate", "encounter_rate 3 2;"),
         ("encounter levels", "encounter_levels 1 1;"),
         ("level bias", "encounter_level_bias 1;"),
         ("skip below", "encounter_skip_below holder.level;"),
         ("prefer type", "encounter_type {types} 1 2;"),
         ("reroll", "encounter_reroll;"),
         ("step effect runs", "if field.step_effect == {step_effects} {}"),
         ("lose resource", "holder.resource({resources}) -= 1;"),
      ]),
      ("Combination", [
         ("method runs", "if field.combine_method == {combine_methods} {}"),
         ("item given", "if field.combine_item({combine_items}) == {items} {}"),
         ("inherit", "inherit {roles} from input.1;"),
         ("inherit pick", "inherit_pick {roles} 3;"),
         ("inherit odds", "inherit_odds {roles} from input.1 1 2;"),
         ("inherit add", "inherit_add {roles} 1;"),
         ("refuse", "fail;"),
      ]),
   ]

   private static let MORE = "More actions"
   private static let MOVE_RESOURCES = "move_resources"

   /// The parts a statement without a template of its own is made with.
   private static let SUBJECT = "holder"
   private static let SIDE = "side(holder)"
   private static let VALUE = "1"

   /// A statement from its signature; what may be left out is.
   private static func template(_ name: String) -> String
   {
      let parts = (EffectPrimitives.ALL[name] ?? []).compactMap { parameter -> String? in
         switch parameter
         {
            case .subject:
               return SUBJECT

            case .side:
               return SIDE

            case .name(_, let list):
               return "{\(list)}"

            case .expression, .expressions:
               return VALUE

            default:
               return nil
         }
      }

      return ([name] + parts).joined(separator: " ") + ";"
   }

   /// The groups, with every statement that has no template of its own at the end.
   private static let ALL: [(name: String, templates: [Template])] = {
      let covered = Set(GROUPS.flatMap(\.templates).map { $0.text.prefix { $0 != " " && $0 != ";" } }.map(String.init))
      let rest = EffectPrimitives.ALL.keys.filter { !covered.contains($0) }
      return GROUPS + (rest.isEmpty ? [] : [(MORE, rest.map { ($0.replacing("_", with: " "), template($0)) })])
   }()

   /// The statements to insert, with the battle's first name where one is needed.
   public static func entries(_ project: BattleProject) -> [Entry]
   {
      var lists = LogicNames.lists(project)
      lists[MOVE_RESOURCES] = LogicNames.move_resources(project)

      return ALL.flatMap { group in
         group.templates.map { template in
            Entry(group: group.name, label: template.label, text: filled(template.text, lists))
         }
      }
   }

   private static func filled(_ template: String, _ lists: OrderedMap<String, [String]>) -> String?
   {
      var text = template

      for (list, names) in lists.entries where text.contains("{\(list)}")
      {
         guard let first = names.first else
         {
            return nil
         }

         text = text.replacing("{\(list)}", with: EffectFormatter.format_id(first))
      }

      return text
   }
}
