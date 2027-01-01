/// @file
/// See script_compiler.h. This part writes the statements about what a game is made of: the bag, the boxes, the party,
/// encounters, battles, the dex.
#include <algorithm>
#include <climits>
#include <cstdint>

#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

using namespace script_nodes;

namespace
{

constexpr int kMaxItems = 0xFFFF;
constexpr int kMaxVehicles = 8;
constexpr int kMaxElement = 255;
constexpr int64_t kMaxValue = INT32_MAX;
constexpr int kMaxMode = 255;
constexpr int kMaxAmount = 0xFFFF;

/// The operands of "battle unowned": the last one, the item, may be left out.
constexpr size_t kUnownedOperands = 3;
constexpr int kNoItem = 0;

/// The bits of the widest role, and the most one statement reads.
constexpr int kMaxRoleWidth = 32;
constexpr int kMaxRoleBits = 31;

/// The roles a game's own record layout may add.
constexpr int kFirstCustomRole = 0x80;
constexpr int kCustomRoles = 32;

/// The most members a combination takes, and the bits beside their number.
constexpr size_t kMaxMembers = 8;
constexpr int kHasItems = 0x80;
constexpr int kHasChoice = 0x40;
constexpr int kHasBoxes = 0x20;

/// The bit of a nursery statement that names its nursery.
constexpr int kNamesNursery = 0x80;

/// A command about items.
struct ItemCommand
{
   const char* operation;
   const char* query;   ///< What it asks, or null.
   bool is_counted;     ///< Whether it takes a number of items.
};

const std::map<std::string, ItemCommand> kItemCommands = {
   {"give_item", {"ItemGive", nullptr, true}},      {"take_item", {"ItemTake", nullptr, true}},
   {"count_item", {"ItemCount", nullptr, false}},   {"item_room", {"ItemQuery", "room", true}},
   {"item_pocket", {"ItemQuery", "pocket", false}}, {"item_pc", {"ItemQuery", "pc", true}},
};
const std::map<std::string, std::string> kBoxCommands = {{"deposit_box", "BoxDeposit"},
                                                         {"withdraw_box", "BoxWithdraw"},
                                                         {"count_boxed", "BoxCount"},
                                                         {"open_boxes", "BoxesOpen"}};
const std::set<std::string> kContactMethods = {"status", "odds", "fee", "call", "ringing", "answer", "ignore"};
const std::set<std::string> kIncomingContacts = {"ringing", "answer", "ignore"};
const std::set<std::string> kWaitingNurseries = {"pick", "name"};
const std::set<std::string> kWaitingCombinations = {"open", "run"};

/// What the operands of the dex kinds may name.
const std::map<std::string, std::vector<ScriptBestiary::Space>>& dex_spaces()
{
   using Space = ScriptBestiary::Space;
   static const std::map<std::string, std::vector<Space>> kSpaces = {
      {"param", {Space::Entries, Space::Parameters}},
      {"area", {Space::Entries, Space::Areas}},
      {"number", {Space::Dexes, Space::Entries}},
      {"tier", {Space::Entries, Space::Areas}},
      {"shown", {Space::Entries, Space::Subjects}},
      {"held item", {Space::Entries}},
      {"held chance", {Space::Entries}},
      {"raise", {Space::Entries, Space::SavedParameters}},
      {"research points", {Space::Entries}},
      {"research level", {Space::Entries}},
      {"in subregion", {Space::Entries}},
      {"in region", {Space::Entries}},
      {"in world", {Space::Entries}},
   };
   return kSpaces;
}

/// A name as an error lists it among those there are.
std::string unknown(const std::string& name, const std::string& what, const std::vector<std::string>& names,
                    const std::string& none = "none")
{
   return message(json::repr(name), " is not ", what, " (", listed(names, none), ")");
}

/// The value of a word in the engine's order of a kind, or 0.
int number_of(const ScriptLanguage::Numbered& words, const std::string& wanted)
{
   auto found = std::find_if(words.begin(), words.end(), [&](const auto& entry) { return entry.first == wanted; });
   return found != words.end() ? found->second : 0;
}

} // namespace

const ScriptCompiler::Writers& ScriptCompiler::game_writers()
{
   static const Writers kWriters = {
      {"item_op", &ScriptCompiler::write_item_command},
      {"box_op", &ScriptCompiler::write_box_command},
      {"box_query", &ScriptCompiler::write_box_query},
      {"transform", &ScriptCompiler::write_transform},
      {"open_bag", &ScriptCompiler::write_open_bag},
      {"time_of_day", &ScriptCompiler::write_time_of_day},
      {"shop", &ScriptCompiler::write_shop},
      {"boxes", &ScriptCompiler::write_boxes},
      {"party", &ScriptCompiler::write_party},
      {"member", &ScriptCompiler::write_member},
      {"battle_setup", &ScriptCompiler::write_battle_setup},
      {"battle", &ScriptCompiler::write_battle},
      {"role_get", &ScriptCompiler::write_role},
      {"role_set", &ScriptCompiler::write_role},
      {"field_effect", &ScriptCompiler::write_field_effect},
      {"field_action", &ScriptCompiler::write_field_action},
      {"nursery", &ScriptCompiler::write_nursery},
      {"contact", &ScriptCompiler::write_contact},
      {"combine", &ScriptCompiler::write_combination},
      {"darkness", &ScriptCompiler::write_darkness},
      {"map_view", &ScriptCompiler::write_map_view},
      {"animation", &ScriptCompiler::write_animation},
      {"camera", &ScriptCompiler::write_camera},
      {"picture", &ScriptCompiler::write_picture},
      {"screen", &ScriptCompiler::write_screen},
      {"vehicle", &ScriptCompiler::write_vehicle},
      {"clock", &ScriptCompiler::write_clock},
      {"save", &ScriptCompiler::write_save},
      {"dex", &ScriptCompiler::write_dex},
      {"plot", &ScriptCompiler::write_plot},
      {"flight", &ScriptCompiler::write_flight},
      {"escape", &ScriptCompiler::write_escape},
   };
   return kWriters;
}

// -- the bag, the boxes and shops -------------------------------------------------------------------------------------

void ScriptCompiler::write_item_command(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   const ItemCommand& command = kItemCommands.at(kind);
   body.code.operation(command.operation);

   if (command.query != nullptr)
   {
      body.code.byte(std::max(index_of(language_.machine.words("ItemQueryOp"), command.query), 0));
   }

   write_variable(body, node);
   write_item(body, operand(node, "item"), node);

   if (!command.is_counted)
   {
      return;
   }

   // Whether there is room for none more is a question, too.
   int fewest = command.query == nullptr ? 1 : 0;
   const ScriptNode& count = operand(node, "count");
   int64_t items = value_of(count).value_or(fewest);

   if (items < fewest || items > kMaxItems)
   {
      error(message(kind, ": ", items, " items (", fewest, "-", kMaxItems, ")"), node);
   }

   write_operand(body, count);
}

void ScriptCompiler::write_item(Body& body, const ScriptNode& item, const ScriptNode& node)
{
   if (kind_of(item) != "item_name")
   {
      write_operand(body, item);
      return;
   }

   std::string kind = node.text_or("kind", "");
   std::string name = item.text_or("name", "");
   int found = battle_.items ? index_of(*battle_.items, name) : -1;

   if (!battle_.items)
   {
      error(kind + ": item names need the manifest's battle (or give an id)", node);
   }
   else if (found < 0)
   {
      error(message(kind, ": ", json::repr(name), " is not an item of the battle manifest"), node);
   }

   write_operand(body, number(found + 1, node));
}

void ScriptCompiler::write_box_command(Body& body, const ScriptNode& node)
{
   body.code.operation(kBoxCommands.at(node.text_or("kind", "")));
   write_variable(body, node);
   write_operands(body, node, {"at"});
}

void ScriptCompiler::write_box_query(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   body.code.operation(kBoxCommands.at(kind));
   write_variable(body, node, "name");
   body.waits = body.waits || kind == "open_boxes";
}

void ScriptCompiler::write_transform(Body& body, const ScriptNode& node)
{
   body.code.operation("Transform");
   write_variable(body, node, "name");
   write_operands(body, node, {"member"});
   body.waits = true;
}

void ScriptCompiler::write_open_bag(Body& body, const ScriptNode& node)
{
   body.code.operation("BagOpen");
   write_variable(body, node, "name");
   body.waits = true;
}

void ScriptCompiler::write_time_of_day(Body& body, const ScriptNode& node)
{
   body.code.operation("TimeOfDay");
   write_variable(body, node, "name");
}

void ScriptCompiler::write_shop(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("shop", "");
   int found = battle_.shops ? index_of(*battle_.shops, name) : -1;

   if (!battle_.shops)
   {
      error("shop: shop names need the manifest's battle", node);
   }
   else if (found < 0)
   {
      error("shop: " + unknown(name, "a shop of the battle manifest", *battle_.shops), node);
   }

   body.code.operation("Shop");
   body.code.byte(std::max(found, 0));
   write_variable(body, node, "name");
   body.waits = true;
}

void ScriptCompiler::write_boxes(Body& body, const ScriptNode& node)
{
   body.code.operation("Boxes");
   body.code.byte(index(node, "kind", "BoxesOp"));
   write_variable(body, node);

   if (const ScriptNode* move = node.child("move"))
   {
      write_operand(body, *move);
   }
}

// -- creatures --------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_party(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   body.code.operation("Party");
   body.code.byte(index(node, "kind", "PartyOp"));

   if (kind == "count")
   {
      body.code.byte(is_set(node, "hatched"));
      write_variable(body, node);
   }
   else if (kind == "find")
   {
      write_variable(body, node);
      write_variable(body, node, "species");
      write_operands(body, node, {"move"});
   }
   else if (kind == "give")
   {
      write_variable(body, node);
      write_operands(body, node, {"given", "level"});
      write_operand(body, operand(node, "item"));
   }
   else if (kind == "forget")
   {
      write_operands(body, node, {"given", "move"});
   }
   else if (kind == "lead")
   {
      write_variable(body, node);
   }
   else if (kind == "give egg" || kind == "find species")
   {
      write_variable(body, node);
      write_operands(body, node, {"given"});
   }
   else if (kind == "count alive" || kind == "has type")
   {
      const ScriptNode* given = node.child("given");
      write_variable(body, node);
      write_operand(body, given != nullptr ? *given : number(constant("kNoMember"), node));
   }
}

void ScriptCompiler::write_member(Body& body, const ScriptNode& node)
{
   body.code.operation("Member");
   body.code.byte(index(node, "field", "MemberField"));
   write_variable(body, node);
   write_operands(body, node, {"slot", "data"});
}

void ScriptCompiler::write_battle_setup(Body& body, const ScriptNode& node)
{
   body.code.operation("BattleSetup");
   body.code.byte(index(node, "kind", "BattleSetupOp"));

   if (node.get("kind").is("prepare"))
   {
      write_unowned(body, node);
      body.code.byte(node.integer("flags", 0));
   }
   else
   {
      write_variable(body, node);
   }
}

void ScriptCompiler::write_battle(Body& body, const ScriptNode& node)
{
   body.code.operation("Battle");
   body.code.byte(index(node, "kind", "BattleKind"));

   if (node.get("kind").is("unowned"))
   {
      write_unowned(body, node);
   }
   else
   {
      write_operand_list(body, node, "args");
   }

   write_variable(body, node);
   body.waits = true;
}

void ScriptCompiler::write_unowned(Body& body, const ScriptNode& node)
{
   write_operand_list(body, node, "args");

   if (node.objects("args").size() < kUnownedOperands)
   {
      write_operand(body, number(kNoItem, node));
   }
}

void ScriptCompiler::write_role(Body& body, const ScriptNode& node)
{
   std::string kind = kind_of(node);
   auto [id, role] = role_of(node);
   const ScriptNode& slot = operand(node, "slot");
   const ScriptNode& element = operand(node, "element");
   int64_t member = value_of(slot).value_or(0);

   if (member < 0 || member >= battle_.party_size)
   {
      error(message(kind, ": party slot ", member, " does not exist (0-", battle_.party_size - 1, ")"), node);
   }

   int last = role != nullptr ? role->count - 1 : kMaxElement;
   std::optional<int64_t> place = value_of(element);

   if (place && (*place < 0 || *place > last))
   {
      error(message(kind, ": element ", *place, " does not exist (0-", last, ")"), node);
   }

   if (!node.get("bit_count").is_null())
   {
      write_role_bits(body, node, id, role != nullptr ? role->width : kMaxRoleWidth);
      return;
   }

   int64_t highest = role != nullptr ? std::min((int64_t{1} << role->width) - 1, kMaxValue) : kMaxValue;

   if (kind == "role_get")
   {
      int variable = variable_id(node.text_or("name", ""), node);
      check_span(node, "name", 0, highest,
                 role != nullptr ? message("role_get of a ", role->width, "-bit role") : "role_get");
      body.code.operation("RoleGet");
      body.code.word(variable);
      write_operand(body, slot);
      body.code.byte(id);
      write_operand(body, element);
      return;
   }

   const ScriptNode& given = operand(node, "value");
   int64_t value = value_of(given).value_or(0);

   if (value < 0 || value > highest)
   {
      error(message("role_set: ", value, " does not fit the role (0-", highest, ")"), node);
   }

   body.code.operation("RoleSet");
   write_operand(body, slot);
   body.code.byte(id);
   write_operand(body, element);
   write_operand(body, given);
}

void ScriptCompiler::write_role_bits(Body& body, const ScriptNode& node, int id, int width)
{
   int64_t first = node.integer("first_bit", 0);
   int64_t count = node.integer("bit_count", 0);

   if (count < 1 || count > kMaxRoleBits || first < 0 || first > width - count)
   {
      error(message("role_get: bits ", first, " ", count, " do not fit the role (", width, " bits, at most ",
                    kMaxRoleBits, " at once)"), node);
      return;
   }

   int variable = variable_id(node.text_or("name", ""), node);
   check_span(node, "name", 0, (int64_t{1} << count) - 1, message("role_get of ", count, " bits"));
   body.code.operation("RoleBits");
   body.code.word(variable);
   write_operand(body, operand(node, "slot"));
   body.code.byte(id);
   write_operand(body, operand(node, "element"));
   body.code.byte(first);
   body.code.byte(count);
}

std::pair<int, const ScriptBattle::Role*> ScriptCompiler::role_of(const ScriptNode& node)
{
   std::string kind = kind_of(node);
   int64_t id = node.integer("role", 0);

   if (const std::string* name = node.text("role_name"))
   {
      if (const ScriptBattle::Role* role = battle_.role(*name))
      {
         return {role->id, role};
      }

      const ScriptNode* declared = constants_.find(*name);

      if (declared == nullptr)
      {
         error(message(kind, ": ", unknown(*name, "a record role", names_of(battle_.roles))), node);
         return {0, nullptr};
      }

      id = declared->integer("value", 0);
   }

   // Two roles never share a number; the last would count.
   auto role = std::find_if(battle_.roles.rbegin(), battle_.roles.rend(),
                            [&](const ScriptBattle::Role& known) { return known.id == id; });

   if (role != battle_.roles.rend())
   {
      return {role->id, &*role};
   }

   if (!battle_.has_layout && id >= kFirstCustomRole && id < kFirstCustomRole + kCustomRoles)
   {
      return {static_cast<int>(id), nullptr};
   }

   error(message(kind, ": role ", id, " is not a record role of the layout"), node);
   return {0, nullptr};
}

bool ScriptCompiler::write_encounter(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   body.code.operation("Encounter");
   body.code.byte(index(node, "kind", "EncounterOp"));

   if (kind == "set")
   {
      write_encounter_side(body, node);
   }
   else if (kind == "select")
   {
      write_operands(body, node, {"side"});
   }
   else if (kind == "get")
   {
      body.code.byte(index(node, "field", "EncounterField"));
      write_variable(body, node);
   }
   else if (kind == "text")
   {
      int64_t flags = node.integer("flags", 0);
      body.code.byte(number_of(language_.encounter_texts, node.text_or("which", "")));
      body.code.byte(flags);
      body.waits = body.waits || (flags & constant("kMessageNoWait")) == 0;
   }
   else if (kind == "approach")
   {
      body.waits = true;
   }
   else if (kind == "next")
   {
      write_variable(body, node);
   }

   // "continue" goes on in the encounter's own script.
   return kind != "continue";
}

void ScriptCompiler::write_encounter_side(Body& body, const ScriptNode& node)
{
   const ScriptNode& object = operand(node, "obj");
   const std::string* beaten = node.text("beaten");
   body.code.byte(number_of(language_.encounter_sides, node.text_or("side", "")));
   write_operands(body, node, {"party"});
   check_object(object, node);
   write_operand(body, object);
   body.code.word(beaten != nullptr ? flag_id(*beaten, node) : constant("kEncounterNoFlag"));

   // Which texts and scripts follow, as bits.
   Statements texts;
   std::vector<std::string> targets;
   int given = 0;

   for (const auto& [word, bit] : language_.encounter_texts)
   {
      const ScriptNode* all = node.child("texts");

      if (const ScriptNode* text = all != nullptr ? all->child(word) : nullptr)
      {
         texts.push_back(text);
         given |= bit;
      }
   }

   for (const auto& [key, bit] : {std::pair("after", "kEncounterHasAfter"), std::pair("then", "kEncounterHasThen")})
   {
      if (const std::string* script = node.text(key))
      {
         targets.push_back(*script);
         given |= constant(bit);
      }
   }

   body.code.byte(given);

   for (const ScriptNode* text : texts)
   {
      write_text(body, *text);
   }

   for (const std::string& script : targets)
   {
      // Both go on there in the same frame, as a jump does.
      body.code.word(script_id(script, node, body.jumps));
   }

   std::vector<std::string> named = node.texts("bits");
   int bits = 0;

   for (const auto& [word, bit] : language_.encounter_bits)
   {
      bits |= contains(named, word) ? bit : 0;
   }

   int64_t mode = node.integer("mode", 0);
   body.code.byte(bits);

   if (mode < 0 || mode > kMaxMode)
   {
      error(message("encounter set: mode ", mode, " is outside 0-", kMaxMode), node);
   }

   body.code.byte(mode);
}

// -- what a battle manifest names -------------------------------------------------------------------------------------

void ScriptCompiler::write_field_effect(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("name", "");
   std::vector<std::string> names = names_of(battle_.field_effects);
   int found = index_of(names, name);

   if (found < 0)
   {
      error("field_effect: " + unknown(name, "a field effect of the battle manifest's structure", names,
                                       "none: the manifest needs its battle"), node);
   }

   body.code.operation("FieldEffect");
   body.code.byte(index(node, "kind", "FieldEffectOp"));
   body.code.byte(std::max(found, 0));

   if (node.get("kind").is("start"))
   {
      const ScriptNode& amount = operand(node, "amount");
      int64_t value = value_of(amount).value_or(1);

      if (value < 1 || value > kMaxAmount)
      {
         error(message("field_effect start: the amount is ", value, "; it is 1 to ", kMaxAmount), node);
      }

      write_operand(body, amount);
   }

   write_variable(body, node);
}

void ScriptCompiler::write_field_action(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("name", "");
   std::vector<std::string> names = names_of(battle_.field_actions);
   int found = index_of(names, name);

   if (found < 0)
   {
      error("field_action: " + unknown(name, "a field action of the battle manifest's structure", names,
                                       "none: the manifest needs its battle"), node);
   }

   body.code.operation("FieldAction");
   body.code.byte(index(node, "kind", "FieldActionOp"));
   body.code.byte(std::max(found, 0));
   write_variable(body, node);
}

void ScriptCompiler::write_nursery(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   const std::vector<std::string>& nurseries = battle_.eggs.nurseries;
   const std::string* name = node.text("where");

   // Naming a creature works anywhere.
   if (kind != "name" && nurseries.empty())
   {
      error(message("nursery ", kind, ": the battle manifest's structure has no nursery"), node);
   }

   if (name != nullptr && !contains(nurseries, *name))
   {
      error(message("nursery ", kind, " in ", *name, ": not a nursery of the battle manifest's structure (",
                    listed(nurseries), ")"), node);
   }

   body.code.operation("Nursery");
   body.code.byte(index(node, "kind", "NurseryOp") | (name != nullptr ? kNamesNursery : 0));

   if (name != nullptr)
   {
      body.code.byte(std::max(index_of(nurseries, *name), 0));
   }

   write_operands(body, node, {"arg"});

   if (kind == "withdraw")
   {
      write_variable(body, node, "money");
   }

   write_variable(body, node);
   body.waits = body.waits || kWaitingNurseries.contains(kind);
}

void ScriptCompiler::write_contact(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   std::string name = node.text_or("name", "");
   bool is_method = kContactMethods.contains(kind);
   std::vector<std::string> names = battle_.calls.lists;

   if (is_method)
   {
      names.clear();

      for (const auto& [method, is_incoming] : battle_.calls.methods)
      {
         names.push_back(method);
      }
   }

   int found = index_of(names, name);

   if (found < 0)
   {
      error(message("contact ", kind, ": ",
                    unknown(name, message("a ", is_method ? "call method" : "contact list",
                                          " of the battle manifest's structure"),
                            names, "none: the manifest needs its battle with calls")), node);
   }
   else if (is_method)
   {
      bool is_incoming = battle_.calls.methods[static_cast<size_t>(found)].second;

      if (is_incoming && kind == "call")
      {
         error(message("contact ", kind, " ", name, ": its contacts call the player (direction incoming)"), node);
      }

      if (!is_incoming && kIncomingContacts.contains(kind))
      {
         error(message("contact ", kind, " ", name, ": the player calls with it (direction outgoing)"), node);
      }
   }

   body.code.operation("Contact");
   body.code.byte(index(node, "kind", "ContactOp"));
   body.code.byte(std::max(found, 0));
   write_operand_list(body, node, "args");

   if (kind == "role")
   {
      body.code.byte(role_of(node).first);
   }

   if (kind == "call")
   {
      write_variable(body, node, "money");
   }

   write_variable(body, node);
   body.waits = body.waits || kind == "pick";
}

void ScriptCompiler::write_combination(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   std::string name = node.text_or("name", "");
   std::vector<std::string> names = names_of(battle_.combine_methods);
   int found = index_of(names, name);
   int members = static_cast<int>(node.objects("members").size());
   const ScriptBattle::CombineMethod* method = nullptr;

   if (found >= 0)
   {
      method = &battle_.combine_methods[static_cast<size_t>(found)];

      if (kind != "open" && (members < method->least_inputs || members > method->most_inputs))
      {
         error(message("combine ", kind, " ", name, ": ", members, " members (the method takes ",
                       method->least_inputs, " to ", method->most_inputs, ")"), node);
      }

      if (kind == "run" && node.child("chosen") != nullptr && !method->offers_results)
      {
         error(message("combine run ", name,
                       " at: the method does not let the player pick its result (result_chooser)"), node);
      }
   }
   else
   {
      error("combine: " + unknown(name, "a combination method of the battle manifest's structure", names,
                                  "none: the manifest needs its battle with combine_methods"), node);
   }

   if (static_cast<size_t>(members) > kMaxMembers)
   {
      error(message("combine: at most ", kMaxMembers, " members"), node);
   }

   body.code.operation("Combine");
   body.code.byte(index(node, "kind", "CombineOp"));
   body.code.byte(std::max(found, 0));

   if (kind != "open")
   {
      write_members(body, node, message("combine ", kind, " ", name), method);
      write_operands(body, node, {"chosen"});
   }

   write_variable(body, node);
   body.waits = body.waits || kWaitingCombinations.contains(kind);
}

void ScriptCompiler::write_members(Body& body, const ScriptNode& node, const std::string& where,
                                   const ScriptBattle::CombineMethod* method)
{
   Statements members = node.objects("members");
   std::vector<bool> are_items = method != nullptr ? method->are_items : std::vector<bool>();
   auto is_item = [&](size_t index) { return index < are_items.size() && are_items[index]; };
   int boxes = 0;

   for (size_t i = 0; i < members.size(); i++)
   {
      boxes |= kind_of(*members[i]) == "box_slot" ? 1 << i : 0;
   }

   bool has_items = std::find(are_items.begin(), are_items.end(), true) != are_items.end();
   body.code.byte(static_cast<int>(members.size()) | (has_items ? kHasItems : 0) |
                  (node.child("chosen") != nullptr ? kHasChoice : 0) | (boxes != 0 ? kHasBoxes : 0));

   if (boxes != 0)
   {
      body.code.byte(boxes);

      if (method != nullptr && !method->takes_from_boxes)
      {
         error(where + ": box: the method takes nothing out of the storage boxes (from_boxes)", node);
      }
   }

   for (size_t i = 0; i < members.size(); i++)
   {
      std::string kind = kind_of(*members[i]);
      const ScriptNode* slot = members[i]->child("slot");

      if (slot != nullptr && kind == "box_slot")
      {
         if (is_item(i))
         {
            error(message(where, ": input ", i, " is an item, not a storage slot"), node);
         }

         write_operand(body, *slot);
         continue;
      }

      if (kind == "item_name" && !are_items.empty() && !is_item(i))
      {
         error(message(where, ": input ", i, " is a party member, not an item"), node);
      }

      write_item(body, *members[i], node);
   }
}

// -- the scene --------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_darkness(Body& body, const ScriptNode& node)
{
   int darkest = inputs_.world ? inputs_.world->darkest : kMaxDarkness;
   const ScriptNode& level = operand(node, "level");
   int64_t value = value_of(level).value_or(0);

   if (value < 0 || value > darkest)
   {
      error(message("darkness: level ", value, " (0 lit to ", darkest, ", the world's darkest)"), node);
   }

   body.code.operation(is_set(node, "fade") ? "DarknessFade" : "Darkness");
   write_operand(body, level);
}

void ScriptCompiler::write_map_view(Body& body, const ScriptNode& node)
{
   body.code.operation("MapView");
   body.code.byte(index(node, "kind", "MapViewOp"));
   write_operands(body, node, {"n"});
}

void ScriptCompiler::write_animation(Body& body, const ScriptNode& node)
{
   body.code.operation("Animation");
   body.code.byte(index(node, "kind", "AnimationOp"));
   write_operands(body, node, {"first", "value"});
}

void ScriptCompiler::write_camera(Body& body, const ScriptNode& node)
{
   body.code.operation("Camera");
   body.code.byte(index(node, "kind", "CameraOp"));
   write_operand_list(body, node, "shake");
}

void ScriptCompiler::write_picture(Body& body, const ScriptNode& node)
{
   body.code.operation("Picture");
   body.code.byte(index(node, "kind", "PictureOp"));
   write_operand_list(body, node, "show");
}

void ScriptCompiler::write_screen(Body& body, const ScriptNode& node)
{
   body.code.operation("Screen");
   write_operands(body, node, {"screen"});
}

void ScriptCompiler::write_vehicle(Body& body, const ScriptNode& node)
{
   std::vector<std::string> known = inputs_.world ? inputs_.world->vehicles : std::vector<std::string>();
   int count = inputs_.world ? static_cast<int>(known.size()) : kMaxVehicles;
   int64_t number = node.integer("index", 0);

   if (const std::string* name = node.text("name"))
   {
      number = std::max(index_of(known, *name), 0);

      if (!inputs_.world)
      {
         error(message("vehicle ", *name, ": class names need the manifest's world (or give a class number)"), node);
      }
      else if (!contains(known, *name))
      {
         error(message("vehicle: ", json::repr(*name), " is not a vehicle class of the world (", join(known, ", "),
                       ")"), node);
      }
   }

   if (number < 0 || number >= count)
   {
      error(message("vehicle: class ", number, " does not exist (0-", count - 1, ")"), node);
      number = 0;
   }

   body.code.operation("Vehicle");
   body.code.byte(number);
}

// -- the world --------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_clock(Body& body, const ScriptNode& node)
{
   bool has_result = node.text("result") != nullptr;
   body.code.operation("Clock");
   body.code.byte(index(node, "kind", "ClockOp"));

   if (node.get("kind").is("events"))
   {
      body.code.byte(has_result);
   }

   if (has_result)
   {
      write_variable(body, node);
   }

   write_operands(body, node, {"hours"});
}

void ScriptCompiler::write_save(Body& body, const ScriptNode& node)
{
   body.code.operation("Save");
   write_variable(body, node);
}

void ScriptCompiler::write_dex(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   body.code.operation("Dex");
   body.code.byte(index(node, "kind", "DexOp"));
   body.code.byte(is_set(node, "regional"));

   if (node.text("result") != nullptr || kind == "raise")
   {
      write_variable(body, node);
   }

   write_operands(body, node, {"species"});
   auto spaces = dex_spaces().find(kind);
   Statements operands = node.objects("operands");

   for (size_t i = 0; i < operands.size(); i++)
   {
      std::optional<ScriptBestiary::Space> space;

      if (spaces != dex_spaces().end() && i < spaces->second.size())
      {
         space = spaces->second[i];
      }

      write_operand(body, bestiary_operand(*operands[i], space, "dex " + kind, node));
   }
}

ScriptNode ScriptCompiler::bestiary_operand(const ScriptNode& value, std::optional<ScriptBestiary::Space> space,
                                            const std::string& where, const ScriptNode& node)
{
   std::string name = value.text_or("name", "");
   bool is_text = kind_of(value) == "bestiary_name";
   bool is_name = kind_of(value) == "constname" && !constants_.contains(name) &&
                  !(bestiary_ && bestiary_->constants.contains(name));

   // Without a bestiary, writing the name reports it.
   if (!is_text && !(is_name && bestiary_))
   {
      return value;
   }

   if (!bestiary_)
   {
      error(message(where, ": ", json::repr(name), " names a bestiary id, but the compile knows no bestiary "
                    "(the manifest's \"bestiary\" or --bestiary)"), node);
      return number(0, value);
   }

   if (!space)
   {
      error(message(where, ": this operand takes a number, not the name ", json::repr(name)), node);
      return number(0, value);
   }

   ScriptBestiary::Names names = bestiary_->names(*space);

   // Where a parameter and a function share a name, the function counts.
   auto found = std::find_if(names.rbegin(), names.rend(), [&](const auto& entry) { return entry.first == name; });

   if (found == names.rend())
   {
      std::vector<std::string> known;
      std::transform(names.begin(), names.end(), std::back_inserter(known), [](const auto& e) { return e.first; });
      error(message(where, ": unknown ", ScriptBestiary::word_of(*space), " ", json::repr(name), " (",
                    listed(known, "the bestiary declares none"), ")"), node);
      return number(0, value);
   }

   return number(found->second, value);
}

void ScriptCompiler::write_plot(Body& body, const ScriptNode& node)
{
   const std::vector<std::string> none;
   body.code.operation("Plot");
   body.code.byte(index(node, "kind", "PlotOp"));

   if (node.text("result") != nullptr)
   {
      write_variable(body, node);
   }

   const ScriptNode& plot = operand(node, "plot");

   // "at" takes an object, everything else a plot by name or number.
   if (node.get("kind").is("at"))
   {
      write_operand(body, plot);
   }
   else
   {
      write_world_name(body, plot, inputs_.world ? inputs_.world->plots : none, 0);
   }

   if (const ScriptNode* crop = node.child("crop"))
   {
      // Crop 0 is none.
      write_world_name(body, *crop, inputs_.world ? inputs_.world->crops : none, 1);
   }
}

void ScriptCompiler::write_world_name(Body& body, const ScriptNode& node, const std::vector<std::string>& names,
                                      int first)
{
   std::string name = node.text_or("name", "");
   int found = kind_of(node) == "constname" && !constants_.contains(name) ? index_of(names, name) : -1;
   write_operand(body, found >= 0 ? number(first + found, node) : node);
}

void ScriptCompiler::write_flight(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   std::vector<std::string> points =
      names_of(inputs_.world ? inputs_.world->flight_points : std::vector<FlightPoint>());
   int number = 0;

   if (const std::string* point = node.text("point"))
   {
      number = index_of(points, *point);

      if (number < 0)
      {
         error(message("flight ", kind, ": ", unknown(*point, "a flight point of the manifest's world", points,
                                                      "none: the world needs flight_points")), node);
         number = 0;
      }
   }
   else if (points.empty())
   {
      error("flight menu: the manifest's world has no flight_points", node);
   }

   body.code.operation("Flight");
   body.code.byte(index(node, "kind", "FlightOp"));

   if (kind == "menu")
   {
      write_variable(body, node);
   }
   else
   {
      body.code.byte(number);
   }

   if (kind == "visit")
   {
      write_transition(body, node);
   }

   body.waits = body.waits || kind == "menu" || kind == "visit";
}

void ScriptCompiler::write_escape(Body& body, const ScriptNode& node)
{
   if (!inputs_.world || !inputs_.world->has_escape)
   {
      error("escape: no map of the manifest's world has escape_point (nothing records an escape point)", node);
   }

   body.code.operation("Escape");
   write_transition(body, node);
   write_variable(body, node);
   body.waits = true;
}

} // namespace jasper
