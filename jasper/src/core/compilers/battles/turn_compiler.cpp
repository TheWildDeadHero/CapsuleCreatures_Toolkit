/// @file
/// See turn_compiler.h.
#include "compilers/battles/turn_compiler.h"

#include <algorithm>
#include <cstdlib>
#include <map>

#include "collections.h"

namespace jasper::battles
{

bool TurnInfo::ends_with(const std::string& phase) const
{
   int number = index_of(turn_compiler::end_phases(), phase);
   return std::ranges::find(end, number, &EndPhase::phase) != end.end();
}

namespace turn_compiler
{

namespace
{

constexpr const char* kBattlers = "battlers";
constexpr const char* kDelayed = "delayed";

const Keys kFormatKeys = {"name", "sides", "range", "layout", "stands", "party_max", "on_target_fainted"};
const Keys kTurnKeys = {"brackets", "tie", "end_of_turn", "effect_order", "switching"};
const Keys kBracketKeys = {"run", "switch", "item", "move"};
const Keys kPhaseKeys = {"run", "sources", "each"};
const Keys kSwitchingKeys = {"send_out", "switch_in"};

/// The side of each position.
using SideOf = std::map<int, int>;

std::vector<int> read_sources(const json::Value& value, const std::string& where, bool must_have_all)
{
   if (value.array() == nullptr || value.array()->empty())
   {
      refuse(where, ": a non-empty list of ", join(sources(), ", "));
   }

   std::vector<int> found = mapped(*value.array(), [&](const json::Value& name)
   {
      return choice(name, sources(), where);
   });

   if (std::set<int>(found.begin(), found.end()).size() != found.size())
   {
      refuse(where, ": a source is listed twice");
   }

   std::vector<std::string> missing = without(sources(), value.array()->texts());

   if (must_have_all && !missing.empty())
   {
      refuse(where, ": must list every source (missing ", join(missing, ", "),
             "): a source left out would never run its handlers");
   }

   return found;
}

EndPhase end_phase(const json::Value& value, const std::vector<int>& order, const std::string& place)
{
   const json::Object& entry = check_keys(value, kPhaseKeys, place);
   int kind = choice(entry.get("run"), end_phases(), place + ".run");
   const std::string& run = at(end_phases(), kind);

   if (entry.contains("sources") && run != kBattlers)
   {
      refuse(place, ".sources: only a battlers phase lists sources");
   }

   if (entry.contains("each") && !contains(each_phases(), run))
   {
      refuse(place, ".each: only a sides or field phase says for whom its residual runs");
   }

   std::vector<int> own = entry.contains("sources") ? read_sources(entry.get("sources"), place + ".sources", false)
                                                    : order;
   int each = choice(entry.get("each", phase_each().front()), phase_each(), place + ".each");
   return {kind, each, run == kBattlers ? own : std::vector<int>()};
}

std::vector<EndPhase> read_end_phases(const json::Value& value, const std::vector<int>& order,
                                      const std::string& place)
{
   const json::Array* phases = value.array();

   if (phases == nullptr || phases->empty() || phases->size() > kMaxEndPhases)
   {
      refuse(place, ".end_of_turn: a list of 1-", kMaxEndPhases, " phases");
   }

   std::vector<EndPhase> end;

   for (const json::Value& phase : *phases)
   {
      end.push_back(end_phase(phase, order, message(place, ".end_of_turn[", end.size(), "]")));
   }

   auto times = [&](const std::string& phase)
   {
      return std::ranges::count(end, index_of(end_phases(), phase), &EndPhase::phase);
   };

   for (const std::string& phase : once_phases())
   {
      if (times(phase) != 1)
      {
         refuse(place, ".end_of_turn: the ", phase, " phase must appear exactly once (the ", phase,
                " countdowns run in it)");
      }
   }

   if (times(kBattlers) == 0)
   {
      refuse(place, ".end_of_turn: needs a battlers phase (the residual hooks)");
   }

   if (times(kDelayed) > 1)
   {
      refuse(place, ".end_of_turn: the ", kDelayed, " phase may appear only once");
   }

   return end;
}

std::vector<ScreenPoint> points(const json::Array& given, const std::string& where)
{
   auto is_text = [](const json::Value& point) { return point.text() != nullptr && !point.text()->empty(); };

   for (const json::Value& point : given)
   {
      if (!is_text(point) && (point.array() == nullptr || point.array()->size() < kPair))
      {
         refuse(where, ": [x, y]");
      }
   }

   // Every x is checked before the first y, as the engine's tools do. To them the first letter of a text is its x,
   // which is then refused.
   std::vector<ScreenPoint> found = mapped(given, [&](const json::Value& point)
   {
      json::Value x = is_text(point) ? json::Value(first_characters(*point.text(), 1)) : (*point.array())[0];
      return ScreenPoint{integer(x, 0, kU8Max, where), 0};
   });

   for (size_t i = 0; i < found.size(); i++)
   {
      found[i].y = integer((*given[i].array())[1], 0, kU8Max, where);
   }

   return found;
}

bool reaches(const json::Value& range, const std::vector<std::vector<int>>& sides, const SideOf& side_of, int from,
             int to, const std::string& place)
{
   if (range.is("all"))
   {
      return true;
   }

   if (!range.is("adjacent"))
   {
      refuse(place, ".range: ", join(format_ranges(), " or "));
   }

   if (sides.size() != kPair || sides[0].size() != sides[1].size())
   {
      refuse(place, ": adjacent range needs two sides of equal size");
   }

   const std::vector<int>& own = at(sides, side_of.at(from));
   const std::vector<int>& other = at(sides, side_of.at(to));
   int here = place_of_first(own, [&](int one) { return one == from; });
   int there = place_of_first(other, [&](int one) { return one == to; });

   // The sides face each other, so the other side is counted from its far end.
   return &own == &other ? std::abs(here - there) == 1 : std::abs(count_of(own) - 1 - here - there) <= 1;
}

FormatInfo format(const json::Object& entry, const std::string& place, const BattleTexts& texts, int party_size)
{
   const json::Array* given = entry.array("sides");

   if (given == nullptr || given->size() < kMinSides || given->size() > kMaxSides)
   {
      refuse(place, ".sides: 2-4 lists of positions");
   }

   std::vector<std::vector<int>> sides;
   SideOf side_of;

   for (const json::Value& positions : *given)
   {
      std::string side_place = message(place, ".sides[", sides.size(), "]");

      if (positions.array() == nullptr || positions.array()->empty())
      {
         refuse(side_place, ": a non-empty list of positions");
      }

      sides.emplace_back();

      for (const json::Value& value : *positions.array())
      {
         int number = integer(value, 0, kMaxPositions - 1, side_place);
         sides.back().push_back(number);

         if (!side_of.try_emplace(number, count_of(sides) - 1).second)
         {
            refuse(place, ": position ", number, " is on two sides");
         }
      }
   }

   int count = count_of(side_of);

   if (side_of.rbegin()->first != count - 1)
   {
      refuse(place, ": positions must be 0..", count - 1);
   }

   json::Value range = entry.get("range", format_ranges().front());
   std::vector<int> reach(kMaxPositions);

   for (int from = 0; from < count; from++)
   {
      for (int to = 0; to < count; to++)
      {
         if (from != to && reaches(range, sides, side_of, from, to, place))
         {
            reach[static_cast<size_t>(from)] |= 1 << to;
         }
      }
   }

   json::Value layout = entry.get("layout", json::Array());

   if (layout.array() == nullptr || count_of(*layout.array()) != count)
   {
      refuse(place, ".layout: one [x, y] per position");
   }

   std::vector<ScreenPoint> places = points(*layout.array(), place + ".layout");
   json::Value stands = entry.get("stands", json::Array(mapped(sides, [&](const std::vector<int>& side)
   {
      return (*layout.array())[static_cast<size_t>(side.front())];
   })));
   bool has_stands = stands.array() != nullptr && stands.array()->size() == sides.size() &&
                     std::ranges::all_of(*stands.array(), [](const json::Value& stand)
                     {
                        return stand.array() != nullptr && stand.array()->size() == kPair;
                     });

   if (!has_stands)
   {
      refuse(place, ".stands: one [x, y] per side");
   }

   FormatInfo made = {.name = {}, .positions = count, .sides = count_of(sides), .side_of = {}, .reach = reach,
                      .layout = places, .stands = points(*stands.array(), place + ".stands"), .party_max = 0,
                      .on_target_fainted = position(on_target_fainted(),
                                                    entry.get("on_target_fainted", on_target_fainted().front()))};

   for (int i = 0; i < kMaxPositions; i++)
   {
      made.side_of.push_back(side_of.contains(i) ? side_of.at(i) : 0);
   }

   if (made.on_target_fainted < 0)
   {
      refuse(place, ".on_target_fainted: ", join(on_target_fainted(), " or "));
   }

   made.name = texts.text(entry.get("name"), place + ".name");
   made.party_max = integer(entry.get("party_max", party_size), 1, party_size, place + ".party_max");
   return made;
}

std::string padded(std::vector<int> values)
{
   values.resize(sources().size());
   return "{" + names_joined(values, [](int value) { return std::to_string(value); }) + "}";
}

} // namespace

const std::vector<std::string>& format_ranges()
{
   static const std::vector<std::string> kNames = {"all", "adjacent"};
   return kNames;
}

const std::vector<std::string>& on_target_fainted()
{
   static const std::vector<std::string> kNames = {"redirect", "fail"};
   return kNames;
}

const std::vector<std::string>& sources()
{
   static const std::vector<std::string> kNames = {"status", "volatile", "side", "field", "weather", "passive",
                                                   "item"};
   return kNames;
}

const std::vector<std::string>& end_phases()
{
   static const std::vector<std::string> kNames = {"weather", kBattlers, "sides", "field", "regen", kDelayed};
   return kNames;
}

const std::vector<std::string>& once_phases()
{
   static const std::vector<std::string> kNames = {"weather", "sides", "field"};
   return kNames;
}

const std::vector<std::string>& phase_each()
{
   static const std::vector<std::string> kNames = {"battler", "once"};
   return kNames;
}

const std::vector<std::string>& each_phases()
{
   static const std::vector<std::string> kNames = {"sides", "field"};
   return kNames;
}

const std::vector<std::string>& tie_rules()
{
   static const std::vector<std::string> kNames = {"random_byte", "position"};
   return kNames;
}

const std::vector<std::string>& send_orders()
{
   static const std::vector<std::string> kNames = {"foes_first", "position"};
   return kNames;
}

const std::vector<std::string>& switch_in_orders()
{
   static const std::vector<std::string> kNames = {"speed", "send_out"};
   return kNames;
}

const json::Object& default_turn()
{
   static const json::Value kDefault = json::parse(R"json({
      "brackets": {"run": 30, "switch": 20, "item": 25, "move": "priority"},
      "tie": "random_byte",
      "end_of_turn": [{"run": "weather"}, {"run": "battlers"}, {"run": "sides"}, {"run": "field"}],
      "effect_order": ["status", "volatile", "side", "field", "weather", "passive", "item"],
      "switching": {"send_out": "foes_first", "switch_in": "speed"}
   })json");
   return *kDefault.object();
}

std::vector<FormatInfo> compile_formats(const json::Array& entries, const std::string& where,
                                        const BattleTexts& texts, int party_size)
{
   std::vector<FormatInfo> formats;

   for (const json::Value& value : entries)
   {
      std::string place = message(where, ": formats[", formats.size(), "] (", shown(value_in(value, "name")), ")");
      formats.push_back(format(check_keys(value, kFormatKeys, place), place, texts, party_size));
   }

   return formats;
}

TurnInfo compile_turn(const json::Value& value, const std::string& where)
{
   std::string place = where + ": turn";
   const json::Object& usual = default_turn();
   json::Value stated = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(stated, kTurnKeys, place);
   json::Value given_brackets = given.get("brackets", json::Object());
   json::Object brackets = merged(*usual.child("brackets"),
                                  check_keys(given_brackets, kBracketKeys, place + ".brackets"));
   auto bracket = [&](const std::string& key, const std::string& remark = "")
   {
      return integer(brackets.get(key), kMinBracket, kMaxBracket, place + ".brackets." + key + remark);
   };

   TurnInfo turn;
   turn.run = bracket("run");
   turn.switching = bracket("switch");
   turn.item = bracket("item");

   if (!brackets.get("move").is(kMovePriority))
   {
      turn.move = bracket("move", message(" ('", kMovePriority, "' or a bracket)"));
   }

   turn.effect_order = read_sources(given.get("effect_order", usual.get("effect_order")), place + ".effect_order",
                                    true);
   turn.end = read_end_phases(given.get("end_of_turn", usual.get("end_of_turn")), turn.effect_order, place);
   json::Value given_changes = given.get("switching", json::Object());
   json::Object changes = merged(*usual.child("switching"),
                                 check_keys(given_changes, kSwitchingKeys, place + ".switching"));
   turn.tie = choice(given.get("tie", usual.get("tie")), tie_rules(), place + ".tie");
   turn.send_order = choice(changes.get("send_out"), send_orders(), place + ".switching.send_out");
   turn.start_hooks = choice(changes.get("switch_in"), switch_in_orders(), place + ".switching.switch_in");
   return turn;
}

json::Object merged(const json::Object& usual, const json::Object& given)
{
   json::Object all = usual;

   for (const auto& [key, value] : given)
   {
      all.set(key, value);
   }

   return all;
}

std::vector<std::string> write(const TurnInfo& turn)
{
   std::vector<std::string> lines = {
      message("     {", turn.run, ", ", turn.switching, ", ", turn.item, ", ", turn.move.value_or(0), ", ",
              turn.move ? 0 : 1, ", ", turn.tie, ", ", turn.send_order, ", ", turn.start_hooks, ", ",
              padded(turn.effect_order), ", ", turn.end.size(), ", {")};

   for (size_t i = 0; i < kMaxEndPhases; i++)
   {
      EndPhase phase = i < turn.end.size() ? turn.end[i] : EndPhase{};
      lines.push_back(message("        {", phase.phase, ", ", phase.each, ", ", phase.sources.size(), ", ",
                              padded(phase.sources), "},"));
   }

   lines.emplace_back("     }},");
   return lines;
}

} // namespace turn_compiler

} // namespace jasper::battles
