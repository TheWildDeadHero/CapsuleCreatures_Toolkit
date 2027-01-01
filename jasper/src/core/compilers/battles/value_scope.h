/// @file
/// What the names in a combination's expressions mean, and the expressions themselves.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/combine_info.h"
#include "compilers/battles/when_scope.h"
#include "ordered_map.h"

namespace jasper::battles
{

struct BattleInfo;
struct SpeciesField;

/// What an expression is for, which decides what it may ask.
enum class ValueKind
{
   Base,     ///< The creatures given alone.
   Pick,     ///< A candidate for the result too.
   Level,    ///< The result too.
   Fee,      ///< The result and its level too.
   Entry,    ///< The result and an entry of a list too.
   Stay,     ///< A creature in a nursery.
   Call,     ///< A contact.
};

struct ValueInput
{
   Bounds range;
   std::string code;            ///< How the engine reads it.
   bool reads_field = false;    ///< Whether it is a species field.
};

using ValueInputs = OrderedMap<ValueInput>;

class ValueScope
{
public:
   static constexpr const char* kCount = "count";
   static constexpr const char* kCandidate = "cand";
   static constexpr const char* kResult = "result";
   static constexpr const char* kEntry = "entry";
   static constexpr const char* kSpeciesWord = "sp.";    ///< Before a species' name.
   static constexpr const char* kTypeWord = "type.";     ///< Before a type's name.

   static const std::vector<std::string>& aggregates();
   static const std::vector<std::string>& entry_parts();

   /// @return the word that asks whether a creature has a type
   static std::string type_word(const std::string& name);

   /// @param roles   the names of what is given
   /// @param places  the place of each among the creatures; nothing for an item
   /// @param least   how many are given at least
   /// @param record  what can be asked about a creature
   ValueScope(const BattleInfo& battle, std::vector<std::string> roles, std::vector<std::optional<int>> places,
              int least, std::shared_ptr<const WhenScope> record, std::string where);

   const Constants& constants() const;

   /// Adds an input; throws ManifestError when its name is taken.
   void add(const std::string& name, const Bounds& range, const std::string& code, bool reads_field = false);

   /// Gives an input another meaning.
   void replace(const std::string& name, const Bounds& range, const std::string& code);

   /// Lets expressions of amounts ask about the entry of a list.
   /// @param top  the highest amount
   void set_entry(const Bounds& values, int64_t top);

   /// @return what an expression may ask, with the names it uses that are not always there
   ValueInputs view(ValueKind kind, const std::string& text) const;

private:
   void add_role(const BattleInfo& battle, const std::string& role, int slot);
   void add_aggregates(int level_max);
   void add_words(const std::vector<std::string>& species, const std::vector<std::string>& types,
                  const std::vector<SpeciesField>& fields);
   void add_word(const std::string& word, int value);
   bool is_item(const std::string& role) const;
   std::optional<ValueInput> read_name(const std::string& name, ValueKind kind) const;

   std::string where_;
   std::vector<std::string> roles_;
   std::vector<std::string> item_roles_;
   std::shared_ptr<const WhenScope> record_;
   std::map<std::string, int> type_words_;
   int most_creatures_ = 0;
   Constants constants_;
   ValueInputs inputs_;
   ValueInputs candidate_;
   ValueInputs result_;
   ValueInput result_level_;
   ValueInputs entry_;
};

/// Compiles expressions into a battle's list of them.
class ValueCompiler
{
public:
   static constexpr size_t kMaxExpressions = kNone16 - 1;

   ValueCompiler(std::vector<ValueExpression>& expressions, ValueScope scope);

   /// @param owner  what it is for, for the comments in the source
   /// @return its number
   int compile(const json::Value& value, ValueKind kind, const std::string& owner, const std::string& where);

   /// The same for an expression or a number from 1 on.
   int compile_number(const json::Value& value, int64_t most, ValueKind kind, const std::string& owner,
                      const std::string& where);

   ValueScope scope;

private:
   std::vector<ValueExpression>& expressions_;
};

} // namespace jasper::battles
