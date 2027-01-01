/// @file
/// Compiles eggs and the nurseries that creatures are left in.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/combine_info.h"
#include "compilers/battles/platform_limits.h"

namespace jasper::battles
{

struct BattleInfo;
struct RecordLayout;
struct StepEffect;

class NurseryCompiler
{
public:
   static constexpr const char* kEggs = "eggs";
   static constexpr const char* kNursery = "nursery";
   static constexpr const char* kNurseries = "nurseries";
   static constexpr const char* kTransferEggs = "transfer_eggs";
   static constexpr const char* kStay = "held";               ///< The creature that stays, in an expression.
   static constexpr const char* kEggMember = "egg_member";
   static constexpr const char* kDefaultEggName = "Egg";
   static constexpr int kMaxName = 24;
   static constexpr int kMaxEggName = 10;
   static constexpr int kDefaultOddsScale = 100;
   static constexpr int kTransferHatch = 16;

   static const std::vector<std::string>& transfer_rules();
   static const std::vector<std::string>& stay_parts();

   /// @return the number and highest value of a custom role of one element; throws ManifestError when it isn't one
   static std::pair<int, int64_t> single_role(const RecordLayout& layout, const json::Value& name,
                                              const std::string& where);

   static int step_number(const std::vector<StepEffect>& steps, const json::Value& name, const std::string& where);

   /// @return every expression of the nurseries
   static std::vector<std::string> expression_texts(const json::Object& manifest);

   /// A nursery as the manifest has it.
   struct Source
   {
      std::string name;
      json::Value given;
      std::string place;
   };

   /// The nurseries of a battle manifest; throws ManifestError for both keys or a wrong name.
   static std::vector<Source> sources(const json::Object& manifest, const std::string& where);

   NurseryCompiler(BattleInfo& battle, const json::Object& manifest);

   std::optional<EggInfo> compile_eggs(const BattleTexts& texts) const;
   int transfer_flags() const;

   /// Checks that no other role is taken for the egg role in a record of another game.
   void check_egg_key(const std::optional<EggInfo>& eggs) const;

   std::vector<NurseryInfo> compile(const PlatformLimits& limits) const;

   /// Checks that every nursery method is run.
   void check_methods() const;

private:
   int field_number(const json::Value& name, const std::string& place) const;
   int egg_flags() const;
   uint32_t allowed(const std::string& key) const;
   NurseryInfo compile(const Source& source, const PlatformLimits& limits) const;
   std::pair<bool, int> compile_value(const json::Object& source, const std::string& key,
                                      const PlatformLimits& limits, const std::string& owner,
                                      const std::string& place) const;

   BattleInfo& battle_;
   const json::Object& manifest_;
   std::string where_;
};

} // namespace jasper::battles
