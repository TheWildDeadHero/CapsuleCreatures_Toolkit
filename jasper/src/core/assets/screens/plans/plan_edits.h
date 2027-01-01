/// @file
/// The edits of a screen plan. Every change belongs inside the document's edit().
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "assets/screens/plans/plan_fade.h"
#include "assets/screens/plans/plan_words.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

namespace plan_edits
{

/// Refuses a name a header cannot use.
void check_name(const json::Value& name);

/// The transitions of a new plan.
json::Object default_transitions();

} // namespace plan_edits

class PlanEdits
{
public:
   using Fields = std::vector<std::pair<std::string, json::Value>>;

   /// @param plan   the plan; it must outlive this
   /// @param words  the engine's words; they must outlive this
   PlanEdits(Document& plan, const PlanWords& words);

   void set_name(const std::string& name);

   /// Sets the display mode.
   void set_mode(int mode);

   /// Adds an item; a new layer takes a free one, a new sheet a free tag.
   /// @return its place
   int add_item(const std::string& section, Fields fields = {});

   void set_item(const std::string& section, int index, const std::string& key, const json::Value& value);
   void remove_item(const std::string& section, int index);

   /// Moves an item up or down; past an end it stays.
   /// @return its place
   int move_item(const std::string& section, int index, int by);

   /// Sets the frame's order.
   void set_steps(const std::vector<std::string>& steps);

   /// Sets a transition: a preset's name or an object.
   void set_transition(const std::string& which, const json::Value& value);

   /// Sets how the fades go on; only what differs from the engine's fade is stored. Nothing takes it out.
   void set_fade_style(const std::optional<FadeStyle>& style);

   /// Sets how the screen leaves; the usual way is not stored.
   void set_exit(const std::string& call, const std::string& next = {});

private:
   json::Array& items_of(const std::string& section);

   Document& plan_;
   const PlanWords& words_;
};

} // namespace jasper
