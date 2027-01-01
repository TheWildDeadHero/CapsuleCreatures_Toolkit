/// @file
/// The parts of a combination method's form.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/row_part.h"
#include "battles/battle_project.h"
#include "battles/structure/combination.h"

namespace jasper::battle_edits::views
{

/// What a method is, and the slots its inputs go in.
class CombineMethodPart
{
public:
   explicit CombineMethodPart(BattlePanel& panel);

   Node form(const MethodRow& row, const json::Object& method) const;
   Node slots(const std::string& name, const json::Object& method);

private:
   void change_slot(const std::string& name, int slot, int column, const std::string& text) const;

   BattlePanel& panel_;
   RowPart rows_;
};

/// The tables a method looks its results up in.
class CombineTablePart
{
public:
   explicit CombineTablePart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& method, const json::Object& given);

private:
   Node buttons(const std::string& method, const std::vector<std::string>& names);
   Node settings(const BattleProject& battle, const std::string& method, const json::Object& table) const;
   Node grid(const BattleProject& battle, const std::string& method, const json::Object& table) const;
   void show(const std::string& table);

   BattlePanel& panel_;
   std::optional<std::string> shown_;
};

/// The rules that say what comes out.
class CombineRulePart
{
public:
   explicit CombineRulePart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& method, const json::Object& given);

private:
   std::vector<Node> adders(const std::string& method, const std::vector<std::string>& tables,
                            std::optional<int> after);
   void add(const std::string& method, std::optional<int> after, const json::Object& rule);
   void add_recipe(const std::string& method, std::optional<int> after);
   Node form(const BattleProject& battle, const std::string& method, int index, const json::Object& rule,
             bool offers) const;
   Node chance(const std::string& method, int index, const json::Object& rule) const;
   Node pick(const std::string& method, int index, const json::Object& rule, bool offers) const;

   BattlePanel& panel_;
   RowPart rows_;
};

/// What the inputs leave the result: its moves, and the lists creatures store.
class CombinePassPart
{
public:
   explicit CombinePassPart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& method, const json::Object& given);

private:
   Node moves(const std::string& method, const json::Object& given) const;
   Node sources(const std::string& method, const json::Object& given) const;
   Node lists(const BattleProject& battle, const std::string& method, const json::Object& given);
   Node list_form(const BattleProject& battle, const std::string& method, const json::Object& given,
                  const json::Object& list) const;

   BattlePanel& panel_;
   RowPart rows_;
   std::string tab_;
};

/// What a method would give, for typed inputs or the boxed creatures of a test save.
class CombinePreviewPart
{
public:
   explicit CombinePreviewPart(BattlePanel& panel);

   Node node(const BattleProject& battle, const std::string& method, const json::Object& given);

private:
   /// Boxed creatures by how they are shown.
   using Boxed = std::vector<std::pair<std::string, json::Object>>;

   Node save_choice(const BattleProject& battle);
   std::optional<Boxed> boxed_of(const BattleProject& battle);
   int64_t number_of(int input, bool is_item) const;
   Node input(int index, const std::vector<std::string>& choices, const std::optional<std::string>& name, bool is_item,
              bool has_number);
   std::string text_of(const BattleProject& battle, const std::string& method,
                       const std::vector<json::Object>& records) const;

   BattlePanel& panel_;
   std::map<int, std::optional<std::string>> names_;   ///< What was chosen for each input.
   std::map<int, int64_t> numbers_;                    ///< The levels, or how many are held.
   std::string state_;                                 ///< Context values, flags and variables as typed.
   std::optional<std::string> save_;
};

} // namespace jasper::battle_edits::views
