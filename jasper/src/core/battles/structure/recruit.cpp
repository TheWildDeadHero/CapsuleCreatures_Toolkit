/// @file
/// See recruit.h.
#include "battles/structure/recruit.h"

#include <algorithm>
#include <cmath>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/inventory.h"
#include "battles/follower.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/structure/guarded.h"
#include "battles/structure/messages.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record.h"
#include "battles/structure/species_fields.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/recruit_compiler.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

constexpr double kWholePercent = 100;

double share_of(const RecruitOdds& odds)
{
   return odds.is_sure ? 1.0
                       : static_cast<double>(std::clamp(odds.chance, int64_t{0}, odds.out_of)) /
                            static_cast<double>(odds.out_of);
}

} // namespace

double RecruitOdds::per_check() const
{
   return share_of(*this) * kWholePercent;
}

double RecruitOdds::all_checks() const
{
   return std::pow(share_of(*this), checks) * kWholePercent;
}

namespace recruit
{

namespace
{

namespace compiler = battles::recruit_compiler;

using compiler::kKey;

constexpr const char* kChecks = "checks";
constexpr const char* kBonus = "status_bonus";
constexpr const char* kMessages = "messages";
constexpr const char* kBreakFree = "break_free";
constexpr const char* kStatuses = "statuses";
constexpr const char* kPipelines = "pipelines";
constexpr const char* kPrimitive = "recruit";
constexpr const char* kRateWord = " rate ";
constexpr const char* kHandlers = "handlers";
constexpr int64_t kNewChecks = 3;
constexpr int64_t kMaxBonus = battles::kU8Max;
constexpr int64_t kMaxRate = battles::kU8Max;
constexpr int64_t kPreviewLevel = 10;

constexpr const char* kNeutralPipeline = R"json(
   [{"let": "chance", "expr": "clamp(recruit_rate + bonus + status_bonus, 0, 100)"},
    {"let": "out_of", "expr": "100"}, {"let": "sure", "expr": "bonus >= 100"}]
   )json";

const json::Object* given(const BattleProject& project)
{
   return project.data_of(kKey).child(kKey);
}

void check_stated(const BattleProject& project)
{
   if (given(project) == nullptr)
   {
      deny("the structure states no recruitment: enable it first");
   }
}

json::Object& edit_section(const BattleProject& project)
{
   return *project.live(kKey).edit_child(kKey);
}

void put_at(const BattleProject& project, const std::string& key, const json::Value& value)
{
   check_stated(project);
   guarded(project, [&] { put(edit_section(project), key, value); });
}

void put_in(const BattleProject& project, const std::string& part, const std::string& key, const json::Value& value)
{
   check_stated(project);
   guarded(project, [&]
   {
      json::Object& all = edit_section(project);
      json::Object own = all.child(part) != nullptr ? *all.child(part) : json::Object();
      put(own, key, value);
      put(all, part, own.empty() ? json::Value() : json::Value(std::move(own)));
   });
}

bool follows(const BattleProject& project, const std::string& key, const std::string& old, const NewName& name)
{
   Follower follower(old, name);
   follower.follow(project.live(kKey).edit_child(kKey), key, "");
   return !follower.found.empty();
}

json::Value name_or_none(const std::optional<std::string>& value, const std::vector<std::string>& choices,
                         const std::string& what)
{
   if (!value || value->empty())
   {
      return {};
   }

   if (!contains(choices, *value))
   {
      deny(what, ": one of ", or_none(choices), ", or none (got ", json::repr(*value), ")");
   }

   return *value;
}

void check_list(const std::vector<std::string>& given, const std::vector<std::string>& known, const std::string& what)
{
   if (!without(given, known).empty() || distinct(given).size() != given.size())
   {
      deny(what, ": a list of ", join(known, ", "), " (each once; got ", json::repr(json::Array::of(given)), ")");
   }
}

/// What of a list is in another, in the other's order.
std::vector<std::string> in_order(const std::vector<std::string>& wanted, const std::vector<std::string>& known)
{
   return kept(known, [&](const std::string& one) { return contains(wanted, one); });
}

std::shared_ptr<const battles::BattleInfo> compiled(const BattleProject& project)
{
   BattleProject::Compiled made = project.compile();

   if (!made.battle)
   {
      deny("the battle data does not compile: ", made.problem.value_or(""));
   }

   return made.battle;
}

/// The words of a statement: at most three, the last with everything after the second.
std::vector<std::string> words_of(const std::string& line)
{
   constexpr const char* kBlanks = " \t\r\n\f\v";
   constexpr int kWords = 3;
   std::string rest = trimmed(line);

   while (rest.ends_with(';'))
   {
      rest.pop_back();
   }

   std::vector<std::string> words;
   size_t start = rest.find_first_not_of(kBlanks);

   while (start != std::string::npos)
   {
      size_t end = count_of(words) == kWords - 1 ? std::string::npos : rest.find_first_of(kBlanks, start);
      words.push_back(rest.substr(start, end == std::string::npos ? end : end - start));
      start = end == std::string::npos ? end : rest.find_first_not_of(kBlanks, end);
   }

   return count_of(words) == kWords ? words : std::vector<std::string>();
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& pipeline_inputs()
{
   return pipeline_contracts::find(compiler::kPipeline)->inputs;
}

bool is_stated(const BattleProject& project)
{
   return given(project) != nullptr;
}

std::vector<std::string> statuses(const BattleProject& project)
{
   return names(project.data_of(kStatuses), kStatuses);
}

RecruitSection section(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object& own = is_stated(project) ? *given(project) : kNothing;
   const json::Object& bonus = own.child(kBonus) != nullptr ? *own.child(kBonus) : kNothing;
   const json::Object& messages = own.child(kMessages) != nullptr ? *own.child(kMessages) : kNothing;
   json::Value none = bonus.get(compiler::kNoStatus, 0);
   RecruitSection made = {own.integer(kChecks, 0), text_in(own, kRate), {{compiler::kNoStatus, none}},
                          text_in(own, kOwned).value_or(compiler::owned()[0]),
                          own.contains(kKeep) ? own.texts(kKeep) : compiler::keeps(), text_in(own, kItemRole), {},
                          own.texts(kRefusals), own.texts(kBreakFree)};

   for (const std::string& status : statuses(project))
   {
      made.status_bonus.emplace_back(status, bonus.get(status, none));
   }

   for (const std::string& moment : compiler::message_moments())
   {
      made.messages.emplace_back(moment, text_in(messages, moment));
   }

   if (std::optional<std::string> one = text_in(own, kBreakFree))
   {
      made.break_free = {*one};
   }

   return made;
}

bool has_pipeline(const BattleProject& project)
{
   const json::Object* all = project.ruleset().data().child(kPipelines);
   return all != nullptr && all->contains(compiler::kPipeline);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void enable(const BattleProject& project)
{
   if (is_stated(project))
   {
      deny("the structure states recruitment already");
   }

   if (!has_pipeline(project))
   {
      deny("the checks draw against the ruleset's ", compiler::kPipeline,
           " pipeline: add it first (Logic > Pipelines, or the page's Add pipeline)");
   }

   guarded(project, [&] { project.live(kKey).set(kKey, json::Object{{kChecks, kNewChecks}}); });
}

void disable(const BattleProject& project)
{
   check_stated(project);
   guarded(project, [&] { project.live(kKey).remove(kKey); });
}

void add_pipeline(const BattleProject& project)
{
   if (has_pipeline(project))
   {
      deny("the ruleset lists ", compiler::kPipeline, " already");
   }

   project.ruleset().edit_data().child_or_new(kPipelines).set(compiler::kPipeline, json::parse(kNeutralPipeline));
}

void set_checks(const BattleProject& project, int64_t checks)
{
   if (checks < 1 || checks > compiler::kMaxChecks)
   {
      deny("checks: 1-", compiler::kMaxChecks, " (got ", checks, ")");
   }

   put_at(project, kChecks, checks);
}

void set_rate(const BattleProject& project, const std::optional<std::string>& field)
{
   put_at(project, kRate, name_or_none(field, species_fields::names(project), kRate));
}

void set_item_role(const BattleProject& project, const std::optional<std::string>& role)
{
   put_at(project, kItemRole, name_or_none(role, record::role_names(project), kItemRole));
}

void set_owned(const BattleProject& project, const std::string& owned)
{
   asked::choice(owned, compiler::owned(), kOwned);
   put_at(project, kOwned, owned == compiler::owned()[0] ? json::Value() : json::Value(owned));
}

void set_status_bonus(const BattleProject& project, const std::string& status, std::optional<int64_t> value)
{
   std::vector<std::string> known = statuses(project);

   if (status != compiler::kNoStatus && !contains(known, status))
   {
      deny("no status ", json::repr(status), " (statuses: ", or_none(known), ")");
   }

   if (value && (*value < 0 || *value > battles::kU8Max))
   {
      deny("a status bonus is 0-", battles::kU8Max, " (got ", *value, ")");
   }

   put_in(project, kBonus, status, value ? json::Value(*value) : json::Value());
}

void set_keep(const BattleProject& project, const std::vector<std::string>& wanted)
{
   check_list(wanted, compiler::keeps(), kKeep);
   std::vector<std::string> ordered = in_order(wanted, compiler::keeps());
   put_at(project, kKeep, ordered.size() == compiler::keeps().size() ? json::Value()
                                                                     : json::Value(json::Array::of(ordered)));
}

void set_refusals(const BattleProject& project, const std::vector<std::string>& refused)
{
   std::vector<std::string> known = mapped(compiler::refusals(), [](const auto& one) { return one.first; });
   check_list(refused, known, kRefusals);
   put_at(project, kRefusals,
          refused.empty() ? json::Value() : json::Value(json::Array::of(in_order(refused, known))));
}

void set_message(const BattleProject& project, const std::string& moment, const std::optional<std::string>& key)
{
   std::vector<std::string> moments = compiler::message_moments();

   if (!contains(moments, moment))
   {
      deny("a recruit moment is one of ", join(moments, ", "), " (got ", json::repr(moment), ")");
   }

   put_in(project, kMessages, moment,
          name_or_none(key, messages::given_keys(project), message(kMessages, ".", moment)));
}

void set_break_free(const BattleProject& project, const std::vector<std::string>& keys)
{
   if (count_of(keys) > compiler::kMaxChecks)
   {
      deny("at most ", compiler::kMaxChecks, " \"broke free\" messages");
   }

   for (const std::string& key : keys)
   {
      name_or_none(key, messages::given_keys(project), kBreakFree);
   }

   put_at(project, kBreakFree, keys.empty() ? json::Value() : json::Value(json::Array::of(keys)));
}

// -- What follows -----------------------------------------------------------------------------------------------------

std::vector<std::string> message_uses(const BattleProject& project, const std::string& key, const NewName& name)
{
   Follower follower(key, name);

   if (!is_stated(project))
   {
      return {};
   }

   json::Object& own = edit_section(project);

   if (json::Object* messages = own.edit_child(kMessages))
   {
      for (const std::string& moment : messages->keys())
      {
         follower.follow(messages, moment, message("recruit: ", kMessages, ".", moment));
      }
   }

   follower.follow(&own, kBreakFree, message("recruit: ", kBreakFree));

   if (json::Array* free = own.edit_array(kBreakFree))
   {
      for (size_t i = 0; i < free->size(); i++)
      {
         if ((*free)[i].is(key))
         {
            follower.found.push_back(message("recruit: ", kBreakFree, "[", i, "]"));
            free->edit(i) = json::Value(follower.now());
         }
      }
   }

   return follower.found;
}

bool follow_status(const BattleProject& project, const std::string& old, const NewName& name)
{
   const json::Object* bonus = is_stated(project) ? given(project)->child(kBonus) : nullptr;
   bool is_there = bonus != nullptr && bonus->contains(old);

   if (is_there && name)
   {
      rename_key(*edit_section(project).edit_child(kBonus), old, *name);
   }

   return is_there;
}

bool follow_field(const BattleProject& project, const std::string& old, const NewName& name)
{
   return follows(project, kRate, old, name);
}

bool follow_role(const BattleProject& project, const std::string& old, const NewName& name)
{
   return follows(project, kItemRole, old, name);
}

// -- Odds and items ---------------------------------------------------------------------------------------------------

RecruitOdds odds(const BattleProject& project, const std::map<std::string, int64_t>& inputs)
{
   std::shared_ptr<const battles::BattleInfo> battle = compiled(project);

   if (!battle->recruit)
   {
      deny("the structure states no recruitment");
   }

   std::map<std::string, int64_t> given = {
      {"target_hp", 1}, {"target_max_hp", 1}, {"recruit_rate", 0}, {"bonus", 0},
      {kBonus, battle->recruit->status_bonus[0]}, {"target_level", kPreviewLevel}, {"user_level", kPreviewLevel},
      {"turn", 1}, {"rate_bonus", 0},
   };

   for (const auto& [name, value] : inputs)
   {
      given[name] = value;
   }

   std::vector<std::string> unknown;
   Values values;

   for (const auto& [name, value] : given)
   {
      if (!contains(pipeline_inputs(), name))
      {
         unknown.push_back(name);
      }

      values[name] = value;
   }

   if (!unknown.empty())
   {
      deny("no ", compiler::kPipeline, " input ", join(unknown, ", "), " (inputs: ", join(pipeline_inputs(), ", "),
           ")");
   }

   try
   {
      Values found = ruleset_binder::run(battle->pipelines, compiler::kPipeline, values).outputs;
      return {found.at("sure") != 0, found.at("chance"), std::max(int64_t{1}, found.at("out_of")),
              battle->recruit->checks};
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

int64_t species_rate(const BattleProject& project, const std::string& species)
{
   std::shared_ptr<const battles::BattleInfo> battle = compiled(project);
   auto one = std::ranges::find(battle->species, species, &battles::SpeciesInfo::name);

   if (one == battle->species.end())
   {
      deny("no species ", json::repr(species));
   }

   if (!battle->recruit || battle->recruit->rate_field == battles::kNone8)
   {
      return 0;
   }

   return one->fields.at(at(battle->species_fields, battle->recruit->rate_field).name);
}

std::optional<RecruitCall> call_of(const BattleProject& project, const std::string& item)
{
   std::optional<std::string> logic = inventory::use_logic(project, item).at(kUseHook);

   for (const std::string& line : split(logic.value_or(""), '\n'))
   {
      std::vector<std::string> words = words_of(line);

      if (words.empty() || words[0] != kPrimitive)
      {
         continue;
      }

      const std::string& given = words.back();
      size_t at = given.find(kRateWord);

      if (at == std::string::npos)
      {
         return RecruitCall{trimmed(given), std::nullopt};
      }

      std::string rate = trimmed(given.substr(at + std::string_view(kRateWord).size()));
      return RecruitCall{trimmed(given.substr(0, at)), rate.empty() ? std::nullopt : std::optional(rate)};
   }

   return std::nullopt;
}

std::vector<std::string> items(const BattleProject& project)
{
   return kept(project.names(battle_kinds::kItems), [&](const std::string& name)
   {
      return call_of(project, name).has_value();
   });
}

void set_call(BattleProject& project, const std::string& item, int64_t bonus, std::optional<int64_t> rate,
              const std::string& label)
{
   if (bonus < 0 || bonus > kMaxBonus)
   {
      deny("a recruit bonus is 0-", kMaxBonus, " (got ", bonus, ")");
   }

   if (rate && (*rate < -kMaxRate || *rate > kMaxRate))
   {
      deny("a recruit rate addend is ", -kMaxRate, " to ", kMaxRate, " (got ", *rate, ")");
   }

   json::Object statement = logic_parts::statement(
      message(kPrimitive, " holder ", bonus, rate ? message(kRateWord, *rate) : "", ";"));
   guarded(project, [&]
   {
      inventory::need_hook(project, item, kUseHook);
      battle_entries::edit_entry(project, battle_kinds::kItems, item).set(inventory::kTarget, "battler");
      logic_owners::change(project, inventory::owner_of(project, item, label), label, [&](json::Object& tree)
      {
         json::Array& handlers = tree.array_or_new(kHandlers);
         json::Object* own = nullptr;

         for (size_t i = 0; i < handlers.size() && own == nullptr; i++)
         {
            bool is_hook = handlers[i].object() != nullptr && handlers[i].object()->get("on").is(kUseHook);
            own = is_hook ? handlers.edit(i).edit_object() : nullptr;
         }

         json::Array body;

         if (own == nullptr)
         {
            body.add(statement);
            handlers.add(json::Object{{"on", kUseHook}, {"body", std::move(body)}});
            return;
         }

         json::Value stub = logic_parts::statement(inventory::kNewUseBody);

         if (const json::Array* given = own->array("body"))
         {
            for (const json::Value& one : *given)
            {
               bool is_recruit = one.object() != nullptr && one.object()->get("stmt").is(kPrimitive);

               if (!(one == stub) && !is_recruit)
               {
                  body.add(one);
               }
            }
         }

         body.add(statement);
         own->set("body", std::move(body));
      });
   });
}

} // namespace recruit
} // namespace jasper::battle_edits
