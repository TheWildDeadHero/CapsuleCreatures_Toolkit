/// @file
/// A tab of the Assets page.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_session.h"
#include "documents/document.h"
#include "panels/panel.h"

namespace jasper
{

class AssetPanel : public Panel
{
public:
   /// @param session  the open manifest, which must outlive the panel
   explicit AssetPanel(AssetSession& session);

   /// Called when a document changed or an asset was checked, and when the tab comes to the front: what was derived
   /// from them is made again.
   virtual void documents_changed();

   /// Stops what plays: the tab is not in front any more.
   virtual void stop();

   /// The document Undo and Redo work on while the tab is in front, or null for the manifest.
   virtual Document* own_document();

   std::vector<Panel*> inner_panels() final;

protected:
   AssetSession& session() const;
   Document& manifest() const;

   /// Changes the manifest as one undo step; a refusal is told.
   /// @return whether it went through
   bool edit(const std::string& label, const std::function<void()>& change) const;

   /// Changes another document.
   bool edit_in(Document& document, const std::string& label, const std::function<void()>& change) const;

   /// Changes the manifest by a text the user is typing.
   void edit_typed(const std::string& label, const std::function<void()>& change) const;

   /// Asks for a text that is not empty.
   void ask_name(const std::string& title, const std::string& label, const std::string& start,
                 std::function<void(std::string)> then) const;

   /// Takes a panel in that this one shows inside itself.
   void adopt(Panel& panel);

   /// The entry of an asset in a list: in the color of an error, with the error as its tip, when it does not compile.
   ListEntry entry_of(const std::string& key) const;

   /// A list's choice: the one kept when it is still there, or the first.
   static std::string kept_choice(const std::vector<std::string>& keys, const std::string& chosen);

   /// A number that can be left out: an empty text stands for that. Another text is refused.
   /// @param left_out  what it means then, for the help
   Node number_or_none(const std::string& label, std::optional<int64_t> value, int64_t least, int64_t most,
                       const std::string& tip, const std::string& left_out,
                       std::function<void(std::optional<int64_t>)> commit) const;

   /// The style of a line that may be an error.
   static TextStyle style_of(bool is_error);

private:
   AssetSession& session_;
   std::vector<Panel*> inner_;
};

/// The number a list's entry has as its id.
size_t place_of(const std::string& id);

} // namespace jasper
