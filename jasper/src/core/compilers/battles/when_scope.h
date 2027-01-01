/// @file
/// What the conditions over a creature may read: its record, its stats, its
/// species and what goes on around it.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/record_layout.h"
#include "compilers/rulesets/formula_node.h"
#include "ordered_map.h"

namespace jasper::battles
{

struct BattleInfo;

inline constexpr const char* kSpeciesPrefix = "species.";   ///< Before the name of a species field.
inline constexpr int kMaxWholeBits = 31;                    ///< A role with more bits is read in two halves.
inline constexpr int kHalfBits = 16;
inline constexpr int64_t kHalfMask = (1 << kHalfBits) - 1;

/// @return a name as a word of an expression, in small letters
std::string word_of(const std::string& name);

/// A value of the game's own, such as the time of day, that conditions may ask about.
struct ContextValue
{
   std::string name;
   std::vector<std::string> values;      ///< Names of its values, from 0 on.
   Bounds range;
   int usual;                            ///< Its value where the game gives none.
   int source;                           ///< Who gives it: 0 the game, 1 the clock.
};

/// A piece of a creature's record.
struct RecordPart
{
   std::string role;
   int id;
   int element;
   int shift;
   int64_t mask;                         ///< 0: the whole value.
   bool is_one_of_many = false;
};

enum class InputKind
{
   Role,
   Stat,
   Field,
   Trigger,
   Item,
   Context,
   Knows,      ///< Whether the creature knows a move.
   Passive,
   Game,       ///< A flag or variable of the game.
   Part,       ///< Its species, the first stage of that, or its type.
   HasType,
};

/// What a name in a condition stands for.
struct WhenInput
{
   Bounds range;
   InputKind kind;
   int index = 0;
   std::optional<RecordPart> part = {};

   static const std::vector<std::string>& parts();

   /// @return the C++ that reads it
   std::string code() const;

   /// @return the C++ that takes a role's piece out of what `get` reads
   static std::string masked(const std::string& get, const RecordPart& part);
};

struct WhenScope
{
   static constexpr const char* kTrigger = "trigger";
   static constexpr const char* kItem = "item";
   static constexpr const char* kStatPrefix = "stat.";

   static const std::vector<std::string>& triggers();

   WhenScope(const BattleInfo& battle, const std::vector<ContextValue>& contexts, const std::string& where);

   Ranges ranges() const;
   std::map<std::string, std::string> codes() const;

   OrderedMap<WhenInput> inputs;
   Constants constants;

private:
   void add_roles(const RecordLayout& layout, const std::vector<std::string>& stats);
   void add_elements(const std::string& name, const RoleShape& role, const Bounds& range,
                     const std::vector<std::string>& elements);
   void add_words(const std::vector<std::string>& items, const std::vector<ContextValue>& contexts,
                  const std::string& where);
};

} // namespace jasper::battles
