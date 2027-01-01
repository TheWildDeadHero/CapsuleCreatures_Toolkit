/// @file
/// Compiles what a combination's result inherits: moves and lists of the record.
#pragma once

#include <set>
#include <string>
#include <tuple>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/value_scope.h"

namespace jasper::battles
{

struct RecordLayout;

class CombineLists
{
public:
   static constexpr int kMaxCandidates = 16;
   static constexpr int kMaxSources = 4;
   static constexpr int kMaxLists = 4;
   static constexpr const char* kOwnNames = "texts";

   static const std::vector<std::string>& move_sources();
   static const std::vector<std::string>& list_entries();
   static const std::vector<std::string>& list_names();

   static CombineMoves compile_moves(const json::Value& value, int move_slots, const MethodRecord& method,
                                     const std::string& where);

   /// @return the roles a list can be of, with their elements
   static OrderedMap<int> list_counts(const RecordLayout& layout);

   CombineLists(const BattleInfo& battle, const MethodRecord& method, ValueCompiler& values, const BattleTexts& texts);

   std::vector<CombineList> compile(const json::Value& value, const std::string& where);

private:
   /// The kind of a list's names, the names and their codes.
   using Names = std::tuple<std::string, std::vector<std::string>, std::vector<Codes>>;

   CombineList compile_list(const json::Value& value, std::set<std::string>& used, const std::string& where);
   std::pair<bool, std::optional<std::string>> check_roles(const json::Object& given, const std::string& where) const;
   Names names_of(const json::Value& value, bool of_stats, std::optional<int> places, const std::string& where) const;
   bool is_custom(const std::string& name) const;

   const BattleInfo& battle_;
   const MethodRecord& method_;
   ValueCompiler& values_;
   const BattleTexts& texts_;
};

} // namespace jasper::battles
