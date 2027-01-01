/// @file
/// A tab of the World page that changes the world's files.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "documents/document.h"
#include "json/value.h"
#include "panels/panel.h"
#include "worlds/world.h"

namespace jasper
{

class WorldPanel : public Panel
{
public:
   /// @param world  the open world, which must outlive the panel
   explicit WorldPanel(World& world);

   /// Called after a change of the world, for what lies outside the panel.
   std::function<void()> on_edit;

   std::optional<std::string> undo_label() const;
   std::optional<std::string> redo_label() const;
   void undo();
   void redo();

   /// Called when the tab comes to the front.
   /// @param map  the map the Map tab shows, or nothing
   virtual void appear(const std::optional<std::string>& map);

   /// Stops what runs by itself while the panel is shown.
   virtual void leave();

protected:
   using Change = std::function<void(json::Object&)>;

   World& world() const;

   /// The world's manifest.
   const json::Object& data() const;

   /// The document Undo and Redo work on: the one changed last from this tab, else the world itself.
   virtual Document* undo_target() const;

   /// Runs changes that make their own undo steps; a refusal is told.
   /// @param document  the document whose Undo takes them back
   /// @return whether they went through
   bool edit(const std::string& label, Document& document, const std::function<void()>& work);

   /// Runs a change of a document as one undo step; a refusal is told.
   /// @return whether it went through
   bool change(const std::string& label, Document& document, const Change& work);

   /// Runs a change that is taken back when it brings a problem: one that was not there before it.
   /// @param problem  what is wrong now, or nothing
   bool checked_change(const std::string& label, Document& document, const Change& work,
                       const std::function<std::optional<std::string>()>& problem);

   /// Runs a change of the world's manifest as one undo step; a refusal is told.
   bool change(const std::string& label, const Change& work);

private:
   World& world_;

   /// The document of the panel's last change, or null before one.
   Document* last_changed_ = nullptr;
};

} // namespace jasper
