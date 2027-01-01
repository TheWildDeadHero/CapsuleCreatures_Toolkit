/// @file
/// A panel for one kind of the battle's entries, such as its moves.
#pragma once

#include <string>

#include "battle_panels/entry_part.h"

namespace jasper::battle_edits::views
{

/// How the entries of a kind are listed and changed.
/// @param kind  see battle_kinds.h
EntryActions entry_actions(const std::string& kind);

class EntryPanel : public ContentPanel
{
public:
   /// @param kind  see battle_kinds.h
   EntryPanel(BattlePage& page, std::string id, std::string title, std::string kind);

   std::string shown_title() const override;
   bool pick(const std::string& name) override;

   /// The entry shown (empty: none).
   std::string shown_entry();

protected:
   Node build(BattleProject& battle) override;

   /// What is shown of an entry.
   virtual Node form(BattleProject& battle, const std::string& name, const json::Object& entry) = 0;

   /// Gives the entry shown a value, or takes it out when it is null.
   void set(const std::string& key, const json::Value& value, const std::string& label = "");

private:
   std::string kind_;
   EntryPart entries_;
};

} // namespace jasper::battle_edits::views
