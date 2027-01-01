/// @file
/// The fields of a condition's record.
#include "battle_panels/structure/condition_fields.h"

#include <cctype>
#include <functional>
#include <map>
#include <optional>
#include <vector>

#include "battle_panels/fields.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/structure/condition_kinds.h"
#include "battles/structure/conditions.h"
#include "battles/structure/flags.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/volatile_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views::condition_fields
{

namespace
{

using battles::kU8Max;
using battles::VolatileCompiler;

/// Stores a field's new value.
using Set = std::function<void(const json::Value&)>;

constexpr const char* kAlways = "always";

const std::map<std::string, std::string>& tips()
{
   static const std::map<std::string, std::string> kTips = {
      {"residual", "Share of max HP lost at the end of each turn (e.g. 1/8); empty: none"},
      {"escalating", "The residual grows by one share each turn, up to the cap"},
      {"skip", "Odds of losing the turn before a move (n/m); a volatile also takes 'always'"},
      {"cure", "Odds of being cured before a move (n/m)"},
      {"turns", "Status: [min, max] turns it lasts (0 0: until cured). Others: the default duration (0: none)"},
      {"immune_types", "Types it never affects"},
      {"thawed_by_move", "A move with this flag cures it"},
      {"thawed_by_hit", "A damaging hit of this type cures it"},
      {"cured_on_switch", "Switching out cures it"},
      {"color", "HUD colour index"},
      {"tags", "Tags it gives its holder (Flags & Tags)"},
      {"duration", "until_switch, one turn, or [min, max] turns (counted down; it ends at 0)"},
      {"counts", "Where a [min, max] duration counts down"},
      {"counter", "A counter slot for its logic (holder.counter(X))"},
      {"word", "A word slot for its logic (holder.word(X))"},
      {"clears_on", "Events that end it"},
      {"passes", "Passed on when the holder switches out to pass its changes on"},
      {"chain", "Consecutive uses succeed with odds 1 in den^n (n up to cap)"},
      {"hud", "Start / end events reach the screen"},
      {"layers", "Most layers it stacks to"},
      {"bound_to", "Bound to the battler that started it: it ends when that one leaves the field or faints (a hold, a "
                   "bind, a link); a passing switch hands it on"},
   };
   return kTips;
}

std::string title_of(const std::string& key)
{
   std::string title = replaced(key, "_", " ");
   title.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(title.front())));
   return title;
}

std::optional<std::string> text_of(const json::Value& value)
{
   return value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;
}

std::vector<std::string> texts_of(const json::Value& value)
{
   return value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();
}

/// A number, or another one when the value isn't a number.
int64_t number_or(const json::Value& value, int64_t missing)
{
   return value.integer() != nullptr ? *value.integer() : missing;
}

json::Value pair(int64_t low, int64_t high)
{
   json::Array made;
   made.add(low);
   made.add(high);
   return made;
}

Node byte(const std::string& title, int64_t value, int64_t least, const Set& set, int64_t most = kU8Max)
{
   return nodes::number(title, value, least, most, [set](int64_t number) { set(number); });
}

Node odds(const std::string& title, const json::Value& value, bool may_be_always, const Set& set)
{
   bool is_always = value.flag() != nullptr && *value.flag();
   return nodes::text(title, is_always ? kAlways : fields::shown(value), [may_be_always, set](const std::string& text)
   {
      std::string typed = trimmed(text);
      set(typed.empty() ? json::Value() : may_be_always && typed == kAlways ? json::Value(true) : json::Value(typed));
   });
}

Node turns(const std::string& title, const json::Value& value, const Set& set)
{
   auto [low, high] = pair_of(value).value_or(std::pair<int64_t, int64_t>(0, 0));
   return nodes::row({
      byte(title, low, 0, [set, last = high](const json::Value& first) { set(pair(number_or(first, 0), last)); }),
      byte("to", high, 0, [set, first = low](const json::Value& last) { set(pair(first, number_or(last, 0))); }),
   });
}

Node escalating(const std::string& title, const json::Value& value, const Set& set)
{
   const json::Object* given = value.object();
   int64_t cap = given != nullptr ? given->integer(conditions::kCap, kU8Max) : kU8Max;
   bool is_on = value.is_truthy();
   return nodes::row({
      nodes::check(title, is_on, [set](bool wanted) { set(wanted); }),
      byte("cap", cap, 1, [set](const json::Value& number) { set(json::Object{{conditions::kCap, number}}); })
         .with({.key = title + " cap", .enabled = is_on}),
   });
}

Node duration(const std::string& title, const json::Object& one, const Set& set)
{
   ConditionDuration now = conditions::duration_of(one);
   std::vector<std::string> words = VolatileCompiler::durations();
   words.emplace_back(conditions::kRangeDuration);
   bool is_range = now.word == conditions::kRangeDuration;
   std::optional<Node> from;
   std::optional<Node> to;

   if (is_range)
   {
      from = byte("from", now.low, 0, [set, now](const json::Value& low) { set(pair(number_or(low, 0), now.high)); });
      to = byte("to", now.high, 0, [set, now](const json::Value& high) { set(pair(now.low, number_or(high, 0))); });
   }

   return nodes::row({
      fields::choice(title, words, now.word, [set](const std::string& word)
      {
         set(word == conditions::kRangeDuration ? pair(1, 1) : json::Value(word));
      }),
      from,
      to,
   });
}

Node chain(const std::string& title, const BattleProject& battle, const json::Object* given, const Set& set)
{
   bool is_on = given != nullptr;
   json::Object now = is_on ? *given : json::Object{{conditions::kDen, conditions::kMinChainDen},
                                                    {conditions::kCap, int64_t{1}}};
   auto put_part = [set, now](const char* key)
   {
      return [set, now, key](const json::Value& part)
      {
         json::Object made = now;
         put(made, key, part);
         set(made);
      };
   };
   return fields::row({
      nodes::check(title, is_on, [set, now](bool wanted) { set(wanted ? json::Value(now) : json::Value()); }),
      byte("1 in den^n, den", now.integer(conditions::kDen, conditions::kMinChainDen), conditions::kMinChainDen,
           put_part(conditions::kDen)).with({.enabled = is_on}),
      byte("cap", now.integer(conditions::kCap, 1), 1, put_part(conditions::kCap))
         .with({.key = title + " cap", .enabled = is_on}),
      fields::optional_choice("kept by", flags::names(battle, flags::kFlags), text_in(now, conditions::kKeptBy),
                              [store = put_part(conditions::kKeptBy)](const std::optional<std::string>& name)
      {
         store(name ? json::Value(*name) : json::Value());
      }).with({.enabled = is_on}),
   });
}

Node control(const BattleProject& battle, const json::Object& one, const std::string& key, ConditionField field,
             const Set& set)
{
   std::string title = title_of(key);
   const json::Value& value = one.get(key);
   auto set_name = [set](const std::optional<std::string>& name)
   {
      set(name ? json::Value(*name) : json::Value());
   };
   auto set_names = [set](const std::vector<std::string>& names) { set(json::Array::of(names)); };

   switch (field)
   {
   case ConditionField::Switch:
      return nodes::check(title, value.is_truthy(), [set](bool is_on) { set(is_on); });

   case ConditionField::Byte:
      return byte(title, number_or(value, 0), 0, set);

   case ConditionField::Layers:
      return byte(title, number_or(value, 1), 1, set);

   case ConditionField::Share:
   case ConditionField::Odds:
   case ConditionField::Skip:
      return odds(title, value, field == ConditionField::Skip, set);

   case ConditionField::Turns:
      return turns(title, value, set);

   case ConditionField::Types:
      return fields::ticks(title, battle.names(battle_kinds::kTypes), texts_of(value), set_names);

   case ConditionField::Tags:
      return fields::ticks(title, flags::names(battle, flags::kTags), texts_of(value), set_names);

   case ConditionField::Clears:
   {
      std::vector<std::string> all = mapped(VolatileCompiler::clears_on(), [](const auto& each) { return each.first; });
      return fields::ticks(title, all, value.array() != nullptr ? texts_of(value) : all, set_names);
   }

   case ConditionField::Type:
      return fields::optional_choice(title, battle.names(battle_kinds::kTypes), text_of(value), set_name);

   case ConditionField::MoveFlag:
      return fields::optional_choice(title, flags::names(battle, flags::kFlags), text_of(value), set_name);

   case ConditionField::Bound:
      return fields::optional_choice(title, VolatileCompiler::bound_to(), text_of(value), set_name);

   case ConditionField::Escalating:
      return escalating(title, value, set);

   case ConditionField::Duration:
      return duration(title, one, set);

   case ConditionField::Counts:
      return fields::choice(title, VolatileCompiler::counts(),
                            text_of(value).value_or(VolatileCompiler::counts().front()),
                            [set](const std::string& name) { set(name); })
         .with({.enabled = one.array(conditions::kDuration) != nullptr});

   case ConditionField::Chain:
      break;
   }

   return chain(title, battle, value.object(), set);
}

} // namespace

Node node(BattlePanel& panel, const BattleProject& battle, const std::string& kind, const std::string& name)
{
   const json::Object& one = conditions::record(battle, kind, name);
   std::vector<Node> lists;
   std::vector<Node> controls;

   for (const auto& [key, field] : condition_kinds::of(kind).fields)
   {
      Set set = [&panel, kind, name, field_key = key](const json::Value& value)
      {
         panel.edit(title_of(field_key),
                    [&] { conditions::set(panel.project(), kind, name, field_key, value); });
      };
      Node made = control(battle, one, key, field, set);
      auto tip = tips().find(key);

      if (tip != tips().end())
      {
         made = made.with({.tip = tip->second});
      }

      bool is_list = field == ConditionField::Types || field == ConditionField::Tags || field == ConditionField::Clears;
      (is_list ? lists : controls).push_back(made);
   }

   return nodes::column({fields::row(controls), nodes::row(lists)});
}

} // namespace jasper::battle_edits::views::condition_fields
