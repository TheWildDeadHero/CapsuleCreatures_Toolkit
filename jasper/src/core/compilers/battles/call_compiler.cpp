/// @file
/// See call_compiler.h.
#include "compilers/battles/call_compiler.h"

#include <algorithm>
#include <tuple>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/method_records.h"
#include "compilers/battles/nursery_compiler.h"
#include "compilers/rulesets/ruleset_writer.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kLabel = "label";
constexpr const char* kValue = "value";
constexpr const char* kCheck = "check";
constexpr const char* kFee = "fee";
constexpr const char* kOdds = "odds";
constexpr const char* kCalls = "calls";
constexpr const char* kArrives = "arrives";
constexpr int kFirstArrival = 2;    ///< The first moment that needs a contact to arrive.

const Keys kSectionKeys = {CallCompiler::kLists, CallCompiler::kMethods, CallCompiler::kScripts};
const Keys kListKeys = {"name", kLabel, "capacity", "accepts"};
const Keys kOddsKeys = {kValue, "out_of"};
const Keys kFeeKeys = {kValue};
const Keys kArrivesKeys = {"after", kOdds};
const Keys kMomentKeys = {"answered", "unanswered", "arrived", "lost"};
const Keys kChangeKeys = {"role", kValue};
const Keys kEventKeys = {"ring", "arrive", "lose"};
const Keys kMethodKeys = {"name", kLabel, "list", "direction", kCheck, "requires", kOdds, kFee, kArrives, "rest",
                          "changes"};

std::string label_of(const json::Object& entry, const std::string& place)
{
   return field_compiler::label_of(entry, entry.text("name")->substr(0, field_compiler::kMaxLabel), place);
}

std::vector<json::Object> named(const json::Object& from, const std::string& key, const Keys& keys,
                                const std::string& where)
{
   json::Value entries = from.get(key, json::Array());

   if (entries.array() == nullptr)
   {
      refuse(where, ".", key, ": a list");
   }

   std::vector<json::Object> found;
   std::vector<std::string> names;

   for (const json::Value& one : *entries.array())
   {
      std::string place = message(where, ".", key, "[", found.size(), "]");
      const json::Object& entry = check_keys(one, keys, place);
      const json::Value& name = entry.get("name");

      if (!is_identifier(name) || count_of(*name.text()) > CallCompiler::kMaxName)
      {
         refuse(place, ".name: 1 to ", CallCompiler::kMaxName, " lower-case letters, digits and _ (a letter first)");
      }

      if (contains(names, *name.text()))
      {
         refuse(place, ".name: ", quote(name), " is there twice");
      }

      names.push_back(*name.text());
      label_of(entry, place);
      found.push_back(entry);
   }

   return found;
}

void check_count(size_t count, int most, const std::string& place)
{
   if (count > static_cast<size_t>(most))
   {
      refuse(place, ": ", count, " (at most ", most, " on this platform)");
   }
}

void check_keys_differ(std::vector<uint32_t> keys, const std::string& place)
{
   std::ranges::sort(keys);

   if (std::ranges::adjacent_find(keys) != keys.end())
   {
      refuse(place, ": two names have the same save key; rename one");
   }
}

Lines table(const std::string& head, const Lines& rows)
{
   if (rows.empty())
   {
      return {};
   }

   Lines lines = {head};
   append(lines, rows);
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines change_rows(const std::vector<CallMethod>& methods)
{
   Lines rows;

   for (const CallMethod& method : methods)
   {
      for (size_t i = 0; i < method.changes.size(); i++)
      {
         for (const CallChange& one : method.changes[i])
         {
            rows.push_back(message("    {", hex_text(static_cast<uint32_t>(one.top)), "u, ", hex_word(one.value), ", ",
                                   hex_byte(one.role), ", 0},   // ", method.name, " ", CallCompiler::moments()[i],
                                   ": ", one.role_name));
         }
      }
   }

   return rows;
}

Lines method_rows(const std::vector<CallMethod>& methods)
{
   Lines rows;
   size_t last = 0;

   for (const CallMethod& one : methods)
   {
      size_t first = last;
      std::vector<size_t> ends;

      for (const std::vector<CallChange>& changes : one.changes)
      {
         last += changes.size();
         ends.push_back(last);
      }

      rows.push_back(message(
         "    {kMethodLabel", rows.size(), ", ", hex_text(one.key), "u, ", hex_word(one.requires_rule), ", ",
         hex_word(one.odds), ", ", one.out_of, ", ", hex_word(one.fee), ", ", hex_word(one.after), ", ",
         hex_word(one.arrive_odds), ", ", one.arrive_out_of, ", ", hex_word(one.rest), ", ", first, ", {",
         numbers_joined(ends), "}, ", one.list, ", static_cast<Direction>(", one.is_incoming ? 1 : 0, "), ",
         hex_byte(one.check), ", ", one.arrives ? 1 : 0, ", {0, 0}},   // ", one.name));
   }

   return rows;
}

} // namespace

const std::vector<std::string>& CallCompiler::directions()
{
   static const std::vector<std::string> kAll = {"outgoing", kIncoming};
   return kAll;
}

const std::vector<std::string>& CallCompiler::moments()
{
   static const std::vector<std::string> kAll = {"answered", "unanswered", "arrived", "lost"};
   return kAll;
}

const std::vector<std::string>& CallCompiler::events()
{
   static const std::vector<std::string> kAll = {"ring", "arrive", "lose"};
   return kAll;
}

const std::vector<std::string>& CallCompiler::records()
{
   static const std::vector<std::string> kAll = {"callee", "caller"};
   return kAll;
}

const std::vector<std::string>& CallCompiler::parts()
{
   static const std::vector<std::string> kAll = {kCalls, "contacts", "alike", "coming"};
   return kAll;
}

int CallSection::list_of(const json::Object& method) const
{
   return place_of_first(lists, [&](const json::Object& list) { return list.get("name") == method.get("list"); });
}

std::vector<std::string> CallCompiler::expression_texts(const json::Object& manifest)
{
   const json::Value& source = manifest.get(kKey);
   std::vector<std::string> texts;
   auto add = [&](const json::Value& value) { method_records::add_text(texts, value); };

   for (const json::Value& list : method_records::rows(value_in(source, kLists)))
   {
      add(value_in(list, "accepts"));
   }

   for (const json::Value& method : method_records::rows(value_in(source, kMethods)))
   {
      json::Value arrives = value_in(method, kArrives);
      add(value_in(method, "requires"));
      add(value_in(value_in(method, kOdds), kValue));
      add(value_in(value_in(method, kFee), kValue));
      add(value_in(arrives, "after"));
      add(value_in(value_in(arrives, kOdds), kValue));
      add(value_in(method, "rest"));

      for (const std::string& moment : moments())
      {
         for (const json::Value& change : method_records::rows(value_in(value_in(method, "changes"), moment)))
         {
            add(value_in(change, kValue));
         }
      }
   }

   return texts;
}

std::optional<CallSection> CallCompiler::read(const json::Object& manifest, const std::string& where)
{
   const json::Value& value = manifest.get(kKey);

   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string place = message(where, ": ", kKey);
   const json::Object& given = check_keys(value, kSectionKeys, place);
   CallSection section;
   section.lists = named(given, kLists, kListKeys, place);

   if (section.lists.empty())
   {
      refuse(place, ".", kLists, ": a list of one or more contact lists");
   }

   section.methods = named(given, kMethods, kMethodKeys, place);
   std::vector<std::string> names = mapped(section.lists, [](const json::Object& list) { return *list.text("name"); });

   for (size_t i = 0; i < section.methods.size(); i++)
   {
      std::string at_method = message(place, ".", kMethods, "[", i, "]");
      const json::Object& method = section.methods[i];

      if (position(names, method.get("list")) < 0)
      {
         refuse(at_method, ".list: ", quote(method.get("list")), " is not a contact list (", join(names, ", "), ")");
      }

      one_of(method.get("direction", directions()[0]), directions(), at_method + ".direction");
   }

   json::Value scripts = given.get(kScripts, json::Object());
   section.scripts = check_keys(scripts, kEventKeys, message(place, ".", kScripts));

   for (const auto& [moment, script] : section.scripts)
   {
      if (script.text() == nullptr || script.text()->empty())
      {
         refuse(place, ".", kScripts, ".", moment, ": a script name (or leave it out)");
      }
   }

   return section;
}

std::optional<CallInfo> CallCompiler::compile(BattleInfo& battle, const json::Object& manifest,
                                              const PlatformLimits& limits, const BattleTexts& texts)
{
   std::optional<CallSection> section = read(manifest, battle.structure_name);

   if (!section)
   {
      return std::nullopt;
   }

   std::string place = message(battle.structure_name, ": ", kKey);
   check_count(section->lists.size(), limits.max_call_lists, message(place, ".", kLists));
   check_count(section->methods.size(), limits.max_call_methods, message(place, ".", kMethods));
   CombineInfo& combine = battle.combine;

   if (combine.scope == nullptr)
   {
      combine.scope = CombineCompiler::record_scope(battle);
      combine.first_stages = CombineCompiler::first_stages(battle);
   }

   ValueScope scope(battle, records(), {0, 1}, 1, combine.scope, place);

   for (const std::string& part : parts())
   {
      bool is_count = part == kCalls;
      scope.add(part, {0, is_count ? kU16Max : kMaxCapacity},
                is_count ? "in.call.calls"
                         : message("call::list_part(in, call::ListPart::", ruleset_writer::camel(part), ")"));
   }

   CallCompiler compiler(battle, ValueCompiler(combine.expressions, std::move(scope)), texts);
   return compiler.compile(*section, limits, place);
}

CallCompiler::CallCompiler(const BattleInfo& battle, ValueCompiler values, const BattleTexts& texts) :
   battle_(battle), values_(std::move(values)), texts_(texts)
{
}

CallInfo CallCompiler::compile(const CallSection& section, const PlatformLimits& limits, const std::string& place)
{
   CallInfo made = {};
   made.scripts = section.scripts;
   made.record_bytes = battle_.layout.bytes;

   for (const json::Object& entry : section.lists)
   {
      std::string at_list = message(place, ".", kLists, "[", made.lists.size(), "]");
      ContactList list = {};
      list.name = *entry.text("name");
      list.capacity = integer(entry.get("capacity"), 1, kMaxCapacity, at_list + ".capacity");
      list.label = label_of(entry, at_list);
      list.label_codes = texts_.text(list.label, at_list + ".label");
      list.key = layout_compiler::name_hash("call_list:" + list.name);
      list.first = made.contacts;
      list.accepts = value(entry.get("accepts"), list.name + " accepts", at_list + ".accepts");
      made.contacts += list.capacity;
      made.lists.push_back(std::move(list));
   }

   if (made.contacts > limits.max_contacts)
   {
      refuse(place, ".", kLists, ": ", made.contacts, " contacts in all (at most ", limits.max_contacts,
             " on this platform)");
   }

   for (const json::Object& method : section.methods)
   {
      made.methods.push_back(compile_method(method, section.list_of(method),
                                            message(place, ".", kMethods, "[", made.methods.size(), "]")));
   }

   check_keys_differ(mapped(made.lists, &ContactList::key), message(place, ".", kLists));
   check_keys_differ(mapped(made.methods, &CallMethod::key), message(place, ".", kMethods));
   return made;
}

int CallCompiler::value(const json::Value& given, const std::string& owner, const std::string& place)
{
   if (given.is_null())
   {
      return kNone16;
   }

   bool is_number = given.integer() != nullptr || given.big() != nullptr;
   return values_.compile(is_number ? json::Value(shown(given)) : given, ValueKind::Call, owner, place);
}

int CallCompiler::needed(const json::Value& given, const std::string& owner, const std::string& place)
{
   if (given.is_null())
   {
      refuse(place, ": an expression (the ruleset language) or a number");
   }

   return value(given, owner, place);
}

Odds CallCompiler::odds_of(const json::Value& given, const std::string& owner, const std::string& place)
{
   if (given.is_null())
   {
      return {kNone16, kDefaultOutOf};
   }

   const json::Object& own = check_keys(given, kOddsKeys, place);
   int number = needed(own.get(kValue), owner, place + ".value");
   return {number, integer(own.get("out_of", kDefaultOutOf), 1, kU16Max, place + ".out_of")};
}

std::vector<std::vector<CallChange>> CallCompiler::changes(const json::Value& value, const std::string& owner,
                                                           const std::string& place)
{
   json::Value whole_value = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(whole_value, kMomentKeys, place);
   std::vector<std::vector<CallChange>> found;

   for (const std::string& moment : moments())
   {
      std::string at_moment = message(place, ".", moment);
      json::Value rows = given.get(moment, json::Array());

      if (rows.array() == nullptr)
      {
         refuse(at_moment, ": a list of changes");
      }

      std::vector<CallChange>& own = found.emplace_back();

      for (const json::Value& row : *rows.array())
      {
         std::string at_row = message(at_moment, "[", own.size(), "]");
         const json::Object& change = check_keys(row, kChangeKeys, at_row);
         CallChange made = {};
         std::tie(made.role, made.top) = NurseryCompiler::single_role(battle_.layout, change.get("role"),
                                                                      at_row + ".role");
         made.role_name = *change.text("role");
         made.value = needed(change.get(kValue), message(owner, " ", moment, " ", made.role_name), at_row + ".value");
         own.push_back(std::move(made));
      }
   }

   return found;
}

CallMethod CallCompiler::compile_method(const json::Object& given, int list, const std::string& place)
{
   CallMethod made = {};
   made.name = *given.text("name");
   made.key = layout_compiler::name_hash("call_method:" + made.name);
   made.list = list;
   made.is_incoming = given.get("direction").is(kIncoming);
   made.check = check_of(given, made.is_incoming, place);
   made.fee = kNone16;

   if (const json::Value& fee = given.get(kFee); !fee.is_null())
   {
      made.fee = needed(check_keys(fee, kFeeKeys, place + ".fee").get(kValue), made.name + " fee",
                        place + ".fee.value");
   }

   Odds odds = odds_of(given.get(kOdds), made.name + " odds", place + ".odds");
   made.odds = odds.number;
   made.out_of = odds.of;
   const json::Value& arrives = given.get(kArrives);
   made.arrives = !arrives.is_null();
   made.after = kNone16;
   made.arrive_odds = kNone16;
   made.arrive_out_of = kDefaultOutOf;

   if (made.arrives)
   {
      std::string at_arrival = message(place, ".", kArrives);
      const json::Object& own = check_keys(arrives, kArrivesKeys, at_arrival);
      made.after = value(own.get("after"), made.name + " arrives after", at_arrival + ".after");
      Odds arrival = odds_of(own.get(kOdds), made.name + " arrives odds", at_arrival + ".odds");
      made.arrive_odds = arrival.number;
      made.arrive_out_of = arrival.of;
   }

   made.changes = changes(given.get("changes"), made.name, place + ".changes");
   bool changes_arrivals = std::any_of(made.changes.begin() + kFirstArrival, made.changes.end(),
                                       [](const std::vector<CallChange>& rows) { return !rows.empty(); });

   if (!made.arrives && changes_arrivals)
   {
      refuse(place, ".changes: arrived and lost need the method's arrives");
   }

   made.label = texts_.text(label_of(given, place), place + ".label");
   made.requires_rule = value(given.get("requires"), made.name + " requires", place + ".requires");
   made.rest = value(given.get("rest"), made.name + " rest", place + ".rest");
   return made;
}

int CallCompiler::check_of(const json::Object& given, bool is_incoming, const std::string& place) const
{
   if (!is_incoming)
   {
      if (!given.get(kCheck).is_null())
      {
         refuse(place, ".check: only an incoming call is checked by a step effect");
      }

      return kNone8;
   }

   int check = NurseryCompiler::step_number(battle_.step_effects, given.get(kCheck), place + ".check");

   if (!given.get(kFee).is_null())
   {
      refuse(place, ".fee: only an outgoing call has a fee");
   }

   return check;
}

Lines CallInfo::write() const
{
   Lines changes = change_rows(methods);
   Lines lines = {"", "namespace capsule::call {", "", "namespace {", ""};

   for (size_t i = 0; i < lists.size(); i++)
   {
      lines.push_back(codes_line(message("kListLabel", i), lists[i].label_codes));
   }

   for (size_t i = 0; i < methods.size(); i++)
   {
      lines.push_back(codes_line(message("kMethodLabel", i), methods[i].label));
   }

   lines.emplace_back("const ListData kLists[] = {");

   for (size_t i = 0; i < lists.size(); i++)
   {
      const ContactList& one = lists[i];
      lines.push_back(message("    {kListLabel", i, ", ", hex_text(one.key), "u, ", hex_word(one.accepts), ", ",
                              one.first, ", ", one.capacity, ", {0, 0, 0}},   // ", one.name));
   }

   lines.emplace_back(kEndOfTable);
   append(lines, table("const ChangeData kChanges[] = {", changes));
   append(lines, table("const MethodData kMethods[] = {", method_rows(methods)));
   append(lines, Lines
   {
      message("CAPSULE_EWRAM_BSS uint8_t g_records[", contacts, " * ", record_bytes, "];"),
      message("CAPSULE_EWRAM_BSS ContactInfo g_info[", contacts, "];"),
      message("CAPSULE_EWRAM_BSS uint8_t g_counts[", lists.size(), "];"),
      "CAPSULE_EWRAM_BSS Ringing g_ringing;",
      "",
      "} // namespace",
      "",
      message("static_assert(", lists.size(), " <= kMaxLists && ", methods.size(), " <= kMaxMethods && ", contacts,
              " <= kMaxContacts,"),
      "              \"more contact lists, call methods or contacts than the engine holds\");",
      "const CallData kCalls = {",
      message("    kLists, ", methods.empty() ? kNull : "kMethods", ", ", changes.empty() ? kNull : "kChanges",
              ", g_records, g_info, g_counts, &g_ringing, ", contacts, ", ", lists.size(), ", ", methods.size()),
      kEndOfTable,
      "",
      "} // namespace capsule::call",
      "",
   });
   return lines;
}

Lines CallInfo::write_ids() const
{
   Lines lines;

   for (size_t i = 0; i < lists.size(); i++)
   {
      lines.push_back(message("inline constexpr uint8_t CALL_LIST_", ident(lists[i].name), " = ", i,
                              ";   ///< Contact list ", lists[i].name, " (", lists[i].capacity, " contacts)."));
   }

   lines.push_back(message("inline constexpr int NUM_CALL_LISTS = ", lists.size(), ";"));

   for (size_t i = 0; i < methods.size(); i++)
   {
      lines.push_back(message("inline constexpr uint8_t CALL_METHOD_", ident(methods[i].name), " = ", i,
                              ";   ///< Call method ", methods[i].name, "."));
   }

   lines.push_back(message("inline constexpr int NUM_CALL_METHODS = ", methods.size(), ";"));
   lines.emplace_back();
   return lines;
}

} // namespace jasper::battles
