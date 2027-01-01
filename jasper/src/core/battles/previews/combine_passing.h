/// @file
/// What the result of a combination can take over from its inputs: moves and lists.
#pragma once

#include "battles/previews/combine_outcome.h"
#include "battles/previews/combine_values.h"

namespace jasper::battle_edits
{

class CombinePassing
{
public:
   /// @param result  the number of the species that comes out
   CombinePassing(const battles::BattleInfo& battle, const battles::CombineMethod& method, int result,
                  const std::vector<json::Object>& records);

   std::vector<std::string> moves() const;
   std::vector<PassedList> lists(const combine_values::State& state) const;

private:
   /// The moves a source offers, of those each creature knows.
   std::vector<int> moves_of(const battles::MoveSource& source, const std::vector<std::vector<int>>& known) const;
   std::vector<PassedEntry> entries(const battles::CombineList& list, const Values& values) const;
   int64_t amount_of(const battles::CombineList& list, int64_t value, const std::vector<int64_t>& amounts,
                     int64_t own, const Values& values) const;

   /// A record as a new creature has it, for one list.
   json::Object usual_record(const battles::CombineList& list) const;

   /// How much of an entry a creature has.
   int64_t held(const json::Object& record, const battles::CombineList& list, int64_t value) const;
   std::vector<int64_t> elements(const json::Object& record, const std::string& role, int count) const;
   std::string name_of(const battles::CombineList& list, int64_t value) const;

   const battles::BattleInfo& battle_;
   const battles::CombineMethod& method_;
   int result_;
   const std::vector<json::Object>& records_;
   std::vector<json::Object> creatures_;
};

} // namespace jasper::battle_edits
