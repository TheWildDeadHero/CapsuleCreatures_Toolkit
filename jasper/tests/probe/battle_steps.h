/// @file
/// Edits of a battle by name, for comparing them with the Python editor's.
#pragma once

#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "json/value.h"

namespace jasper::probe
{

/// A step: its name and its arguments.
class Step
{
public:
   explicit Step(const json::Array& given);

   std::string name() const;
   const json::Value& value(size_t index) const;
   std::string text(size_t index) const;
   std::optional<std::string> word(size_t index) const;
   std::string filled(size_t index) const;   ///< Nothing is an empty text.
   int64_t number(size_t index) const;
   std::optional<int64_t> some(size_t index) const;
   int place(size_t index) const;
   std::optional<int> at(size_t index) const;
   bool flag(size_t index) const;
   std::optional<bool> choice(size_t index) const;
   std::vector<std::string> texts(size_t index) const;
   std::optional<std::vector<std::string>> some_texts(size_t index) const;
   std::vector<std::string> listed(size_t index) const;   ///< Nothing is an empty list.
   std::optional<std::pair<int64_t, int64_t>> pair(size_t index) const;
   std::optional<json::Array> list(size_t index) const;

private:
   const json::Array& given_;
};

/// The battle a request names by its path.
std::unique_ptr<battle_edits::BattleProject> opened_battle(const json::Object& request);

using BattleStep = std::function<json::Value(battle_edits::BattleProject& project, const Step& step)>;
using BattleSteps = std::map<std::string, BattleStep>;

/// A step without a result.
template <typename Take>
BattleStep plain(Take take)
{
   return [take](battle_edits::BattleProject& project, const Step& step)
   {
      take(project, step);
      return json::Value();
   };
}

/// A step whose result is compared too.
template <typename Take>
BattleStep telling(Take take)
{
   return [take](battle_edits::BattleProject& project, const Step& step)
   {
      auto result = take(project, step);

      if constexpr (std::is_same_v<decltype(result), std::vector<std::string>>)
      {
         return json::Value(json::Array::of(result));
      }
      else
      {
         return json::Value(result);
      }
   };
}

const BattleSteps& battle_steps();

void add_content_steps(BattleSteps& steps);
void add_rule_steps(BattleSteps& steps);
void add_place_steps(BattleSteps& steps);
void add_record_steps(BattleSteps& steps);
void add_combine_steps(BattleSteps& steps);

} // namespace jasper::probe
