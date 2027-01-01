/// @file
/// Checks that a scenario has the keys and values the test bench takes, as the bench itself does.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits
{

class ScenarioShape
{
public:
   /// @return what is wrong, each with its place
   static std::vector<std::string> problems(const json::Object& scenario);

private:
   /// A whole number's key with its highest value; the lowest is 0.
   struct NumberKey
   {
      std::string key;
      int64_t most;
   };

   static const std::vector<NumberKey>& member_numbers();
   static const std::vector<NumberKey>& poke_numbers();

   void check(const json::Object& scenario);

   template <typename... Pieces>
   void require(bool is_right, const Pieces&... pieces);

   /// @return the object, or null when the value is none
   const json::Object* has_keys(const std::string& where, const json::Value& value,
                                const std::vector<std::string>& allowed);

   /// @name A key's value, when it is there
   /// @param where  what stands before the key in a message
   ///@{
   void number_in(const json::Object& from, const std::string& key, const std::string& where, int64_t lowest,
                  int64_t highest);
   void flag_in(const json::Object& from, const std::string& key, const std::string& where);
   void name_in(const json::Object& from, const std::string& key, const std::string& where, bool or_null = false);
   ///@}

   void number(const std::string& where, const json::Value& value, int64_t lowest, int64_t highest);
   void name(const std::string& where, const json::Value& value, bool or_null = false);

   void each(const json::Object& scenario, const std::string& key,
             void (ScenarioShape::*check_one)(const std::string& where, const json::Value& value));

   void check_field(const json::Value& value);
   void check_parties(const json::Value& value);
   void check_party(const std::string& where, const json::Value& value);
   void check_members(const std::string& where, const json::Object& party);
   void check_member(const std::string& where, const json::Value& value);
   void check_names(const json::Object& from, const std::string& key, const std::string& where,
                    const std::string& what, bool or_null);
   void check_numbers(const json::Object& from, const std::string& key, const std::string& where,
                      const std::string& what, int64_t lowest, int64_t highest);
   void check_resources(const json::Object& from, const std::string& where);
   void check_poke(const std::string& where, const json::Value& value);
   void check_answer(const std::string& where, const json::Value& value);
   void check_turn(const std::string& where, const json::Value& value);
   void check_choice(const std::string& where, const json::Value& value);
   void check_stop(const json::Value& value);

   std::vector<std::string> problems_;
};

} // namespace jasper::battle_edits
