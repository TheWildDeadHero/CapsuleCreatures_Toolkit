/// @file
/// Compiles contact lists and the ways contacts are called.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/platform_limits.h"
#include "compilers/battles/source_lines.h"
#include "compilers/battles/value_scope.h"

namespace jasper::battles
{

struct BattleInfo;

struct ContactList
{
   std::string name;
   std::string label;
   Codes label_codes;
   uint32_t key;            ///< What a saved game knows it by.
   int first;               ///< Its first contact among all.
   int capacity;
   int accepts;             ///< The expression of whether a contact goes in, or kNone16.
};

/// What a call changes in a contact's record.
struct CallChange
{
   int role;
   std::string role_name;
   int64_t top;             ///< The highest value the role holds.
   int value;               ///< The expression.
};

struct CallMethod
{
   std::string name;
   Codes label;
   uint32_t key;
   int list;
   bool is_incoming;
   int check;               ///< The step effect that checks it, or kNone8.
   int requires_rule;       ///< The expression of whether it can be used, or kNone16.
   int odds;
   int out_of;
   int fee;
   int after;               ///< The expression of the steps until the contact arrives, or kNone16.
   int arrive_odds;
   int arrive_out_of;
   int rest;
   std::vector<std::vector<CallChange>> changes;    ///< By moment.
   bool arrives;
};

struct CallInfo
{
   std::vector<ContactList> lists;
   std::vector<CallMethod> methods;
   json::Object scripts;
   int contacts;            ///< In all lists.
   int record_bytes;

   Lines write() const;
   Lines write_ids() const;
};

/// The battle's section about calls, checked as far as names go.
struct CallSection
{
   std::vector<json::Object> lists;
   std::vector<json::Object> methods;
   json::Object scripts;

   int list_of(const json::Object& method) const;
};

class CallCompiler
{
public:
   static constexpr const char* kKey = "calls";
   static constexpr const char* kLists = "lists";
   static constexpr const char* kMethods = "methods";
   static constexpr const char* kScripts = "scripts";
   static constexpr const char* kIncoming = "incoming";
   static constexpr int kMaxCapacity = 254;
   static constexpr int kMaxName = 24;
   static constexpr int kDefaultOutOf = 100;

   static const std::vector<std::string>& directions();
   static const std::vector<std::string>& moments();
   static const std::vector<std::string>& events();
   static const std::vector<std::string>& records();
   static const std::vector<std::string>& parts();

   /// @return every expression of the calls
   static std::vector<std::string> expression_texts(const json::Object& manifest);

   /// @return the section, or nothing when the battle has none
   static std::optional<CallSection> read(const json::Object& manifest, const std::string& where);

   static std::optional<CallInfo> compile(BattleInfo& battle, const json::Object& manifest,
                                          const PlatformLimits& limits, const BattleTexts& texts);

private:
   CallCompiler(const BattleInfo& battle, ValueCompiler values, const BattleTexts& texts);

   CallInfo compile(const CallSection& section, const PlatformLimits& limits, const std::string& place);
   int value(const json::Value& given, const std::string& owner, const std::string& place);
   int needed(const json::Value& given, const std::string& owner, const std::string& place);
   Odds odds_of(const json::Value& given, const std::string& owner, const std::string& place);
   std::vector<std::vector<CallChange>> changes(const json::Value& value, const std::string& owner,
                                                const std::string& place);
   CallMethod compile_method(const json::Object& given, int list, const std::string& place);
   int check_of(const json::Object& given, bool is_incoming, const std::string& place) const;

   const BattleInfo& battle_;
   ValueCompiler values_;
   const BattleTexts& texts_;
};

} // namespace jasper::battles
