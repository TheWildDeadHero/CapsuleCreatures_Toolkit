/// @file
/// A battler made for a preview, and the logic that would change a number of its hit.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits
{

/// A battler as people choose it.
struct BattlerChoice
{
   std::string species;
   int64_t level = 1;
   std::optional<std::string> trait = {};
   std::optional<std::string> passive = {};      ///< Nothing for its own.
   std::optional<std::string> status = {};
   std::optional<std::string> item = {};
   int64_t gene = 0;                             ///< Of every stat.
   int64_t training = 0;                         ///< Of every stat.
   int64_t hp_percent = battles::kPercent;
   int64_t stage = 0;                            ///< Of the stat the hit uses.
   std::vector<std::string> volatiles = {};
   std::vector<std::string> side_conditions = {};
   int active = 1;                               ///< The battlers on its side.
};

/// The same as the battle's numbers.
struct BattlerView
{
   /// Throws DocumentError for a name the battle doesn't have.
   BattlerView(const battles::BattleInfo& battle, const BattlerChoice& choice);

   std::vector<int64_t> stats;
   int64_t level;
   int64_t max_hp;
   int64_t hp;
   std::vector<int64_t> stages;
   std::vector<int> types;
   int passive;                                  ///< Its number, or kNone8.
   std::optional<int> status;
   std::optional<int> item;
   std::vector<int64_t> genes;
   uint32_t volatiles;                           ///< A bit each.
   uint32_t side_conditions;
   int active;

   /// The number of a name, or nothing for none; throws DocumentError for an unknown one.
   static std::optional<int> index_of(const battles::BattleInfo& battle, const std::string& list,
                                      const std::optional<std::string>& name, const std::string& what);
};

/// Runs the handlers of the ruleset's points for a made hit.
class PointRunner
{
public:
   /// What is known about the hit.
   struct Hit
   {
      const BattlerView* user = nullptr;
      const BattlerView* target = nullptr;
      std::optional<int> move = {};
      int weather = battles::kNone8;
      bool is_critical = false;
      std::optional<int> type = {};              ///< The type it has now; nothing for the move's.
   };

   PointRunner(const battles::BattleInfo& battle, Hit hit);

   /// The move's type after the handlers that change it.
   int hit_type() const;

   /// A point's value after its handlers, or nothing when none ran.
   std::optional<int64_t> run(const std::string& name, int64_t value) const;

   /// The category a move has when it is of some type.
   static int category_of(const battles::BattleInfo& battle, int move, int type);

private:
   /// An owner of handlers with who has it and who stands against that one.
   struct Holding
   {
      const battles::LogicOwner* owner;
      const BattlerView* holder;
      const BattlerView* other;
   };

   int type() const;
   std::vector<Holding> owners(const std::string& source) const;
   int64_t read(bool asks, int index, int subject, int argument, const Holding& holding) const;
   bool has(const std::string& what, const BattlerView* battler, int argument) const;
   std::optional<int64_t> of_move(const std::string& name, int argument) const;

   const battles::BattleInfo& battle_;
   Hit hit_;
   const battles::MoveInfo* used_;
};

} // namespace jasper::battle_edits
