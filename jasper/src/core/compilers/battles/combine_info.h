/// @file
/// What a battle's combinations, nurseries and eggs compile to.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/checks.h"
#include "compilers/battles/source_lines.h"
#include "compilers/battles/when_scope.h"
#include "compilers/rulesets/formula_node.h"
#include "json/value.h"

namespace jasper::battles
{

/// A combination method as the structure gives it, read before the creatures are known.
struct MethodRecord
{
   std::string name;
   std::string label;
   std::string kind;
   int min;
   int max;
   std::vector<std::string> roles;
   std::vector<std::optional<int>> places;    ///< Each slot's place among the creatures; nothing for an item.
   std::vector<json::Object> slots;
   json::Object source;

   /// @return the slots that take creatures, with their places
   std::vector<std::pair<std::string, int>> creature_places() const;
};

struct ValueExpression
{
   FormulaNode tree;
   std::string expr;                          ///< Its text.
   std::string owner;
   Constants constants;
   std::map<std::string, std::string> codes;  ///< How the engine reads each input it uses.
   bool reads_fields = false;
};

struct CombineSlot
{
   int condition = kNone16;                   ///< The rule a creature has to meet.
   bool takes_item = false;
   bool takes_any = false;                    ///< Whether any item will do.
   std::vector<int> items = {};
   int quantity = kNone16;                    ///< The expression of how many; kNone16: one.
   std::string afterwards;
};

struct CombineCell
{
   int a;
   int b;
   int value;
};

struct CombineTable
{
   std::string name;
   std::string key;                           ///< A species field or "type".
   int field;                                 ///< The field's number, or kNone8.
   int first;
   int second;
   bool is_symmetric;
   std::vector<CombineCell> cells;
};

struct CombineMatcher
{
   std::string kind;
   int field;
   int value;
};

struct CombinePick
{
   int condition = kNone16;
   int order = kNone8;                        ///< The species field it is ordered by, or kNone8.
   std::string choose;
   std::string other;                         ///< What is taken when none fits.
};

struct CombineRule
{
   std::string kind;
   int when = kNone16;
   int chance = kNone16;
   int out_of = 1;
   int weight = kNone16;
   std::vector<CombineMatcher> matchers = {};
   int result = kNone16;
   std::optional<std::string> result_name = {};
   int table = 0;
   std::optional<CombinePick> pick = {};
   int expression = kNone16;
};

struct MoveSource
{
   std::string kind;
   int limit;
   bool is_on;
   bool takes_all;
   int from_place;                            ///< The creature it is from, or kNone8.
};

struct CombineMoves
{
   std::vector<MoveSource> sources;
   int limit;
   std::string chooser;
   bool fill;
   bool push;
};

/// A list of the record the result inherits.
struct CombineList
{
   std::string role;
   int role_id;
   int count;
   bool by_place;                             ///< Whether its places are the entries, not its values.
   std::optional<std::string> amounts;
   int amounts_id;
   int64_t top;                               ///< The highest amount.
   int from_place;
   int limit;
   std::string chooser;
   bool fill;
   int amount;                                ///< The expression of the amount, or kNone16.
   std::string name_kind;                     ///< Where the entries' names are from.
   std::vector<std::string> names;
   std::vector<Codes> name_codes;
};

struct CombineMethod
{
   MethodRecord record;
   Codes label;
   std::vector<CombineSlot> slots;
   std::string held_items;
   int odds;
   int fee;
   int level;
   std::vector<CombineTable> tables;
   std::vector<CombineRule> rules;
   std::string afterwards;
   std::string result_chooser;
   std::string delivery;
   CombineMoves moves;
   std::vector<CombineList> lists;
   int flags;
   int cycle_steps;
   std::vector<int> messages;

   bool lays_eggs() const;
   bool is_nursery() const;
};

struct EggInfo
{
   int role;
   std::string role_name;
   int counter;
   std::string counter_name;
   int64_t counter_max;
   int cycles_field;
   std::string cycles_name;
   int step_effect;
   std::optional<std::string> hatch_script;
   Codes name;
   uint32_t sprite;
   int sprite_field;
   int flags;
   uint32_t field_actions;                    ///< The actions eggs may take part in, a bit each.
   uint32_t step_effects;
};

struct NurseryInfo
{
   std::string name;
   uint32_t key;                              ///< What a saved game knows it by.
   int slots;
   int method;
   std::string method_name;
   int check;
   int odds_scale;
   bool gains;
   bool charges;
   int gain;
   int fee;

   int flags() const;
};

struct CombineInfo
{
   std::vector<CombineMethod> methods = {};
   std::vector<ValueExpression> expressions = {};
   std::vector<std::vector<int>> moves = {};       ///< The moves each species passes on.
   std::vector<int> first_stages = {};             ///< The first stage of each species.
   std::shared_ptr<const WhenScope> scope = {};    ///< What can be asked about a creature given.
   std::optional<EggInfo> eggs = {};
   int transfer_flags = 0;
   std::vector<NurseryInfo> nurseries = {};
   bool has_named_nurseries = false;

   bool reads_fields() const;
   Lines write() const;
   Lines write_ids() const;
};

} // namespace jasper::battles
