/// @file
/// Statuses, weathers and the conditions that last while a battle goes on.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/checks.h"
#include "compilers/battles/logic_owner.h"
#include "ordered_map.h"

namespace jasper::battles
{

/// How long something lasts, drawn between two lengths.
struct Turns
{
   int low = 0;
   int high = 0;
};

/// Texts by moment; one that is left out is nothing.
using OptionalTexts = OrderedMap<std::optional<Codes>>;

/// What the logic of a status is written from.
struct StatusTemplate
{
   std::vector<std::string> immune;           ///< The types it never affects.
   Turns turns;                               ///< How long it lasts, or 0 and 0.
   Odds skip;                                 ///< The odds of losing a turn.
   Odds cure;                                 ///< The odds of its end each turn.
   std::optional<std::string> thaw_flag;      ///< The move flag that ends it.
   std::optional<std::string> thaw_type;      ///< The type of a hit that ends it.
   int residual;                              ///< The damage each turn, of 256.
   int escalation_cap;                        ///< How far that damage grows; 0: not at all.
   bool cured_on_switch;                      ///< Whether it ends when its holder leaves.
};

/// A lasting status.
struct StatusInfo : LogicOwner
{
   OptionalTexts texts;
   int color;
   StatusTemplate logic;      ///< What its own logic is written from.
};

/// A weather.
struct WeatherInfo : LogicOwner
{
   OptionalTexts texts;
   int turns;                            ///< How long it lasts; 0: until another comes.
   int residual;                         ///< The damage each turn, of 256.
   std::vector<std::string> immune;      ///< The types it never hurts.
};

/// A text of a condition: its own, or one of the battle's messages.
struct ConditionText
{
   std::optional<std::string> message = {};
   std::optional<Codes> codes = {};
};

/// Something that lasts while a creature is out, or on a side, or on the whole field.
struct ConditionInfo : LogicOwner
{
   OrderedMap<ConditionText> texts;      ///< By moment.
};

/// The odds that a condition works again and again.
struct ChainInfo
{
   int den;                              ///< What the odds are divided by each time.
   int cap;                              ///< How often they are.
   std::optional<std::string> kept_by;   ///< The flag of the moves that keep the chain.
};

/// A condition of a creature that is out.
struct VolatileInfo : ConditionInfo
{
   int counter;                          ///< The number of its counter, or kNone8.
   int word;                             ///< The number of its word, or kNone8.
   int source;                           ///< The number of the place for who caused it, or kNone8.
   int flags;
   std::optional<Turns> rolled;          ///< How long it lasts, when that is drawn.
   bool counts_before_move;              ///< Whether its turns count before a move, not at the end of the turn.
   std::optional<Odds> skip;             ///< The odds of losing a turn.
   std::optional<ChainInfo> chain;
};

/// A condition of a side.
struct SideConditionInfo : ConditionInfo
{
   int turns;                            ///< How long it lasts; 0: until it is removed.
   int layers;                           ///< How often it can be laid.
};

/// A condition of the field.
struct FieldConditionInfo : ConditionInfo
{
   int turns;                            ///< How long it lasts; 0: until it is removed.
};

} // namespace jasper::battles
