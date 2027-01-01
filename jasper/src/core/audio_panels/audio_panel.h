/// @file
/// A tab of the Audio page.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "audio_panels/render_bar.h"
#include "documents/document.h"
#include "json/value.h"
#include "panels/panel.h"

namespace jasper
{

class AudioPage;

class AudioPanel : public Panel
{
public:
   /// @param page   the page it is in, which must outlive it
   /// @param id     its name in the program
   /// @param title  its name on the tab
   AudioPanel(AudioPage& page, std::string id, std::string title);

   const std::string& id() const;
   const std::string& title() const;

   Node view() final;
   std::vector<Panel*> inner_panels() final;

   /// Forgets what belongs to the manifest that was open before.
   virtual void manifest_opened();

   /// Stops what plays: the tab is not in front any more.
   void stop();

protected:
   /// The width a list beside its details has, in characters.
   static constexpr float kListWidth = 26;

   /// The width of a field for a name, in characters.
   static constexpr float kNameWidth = 26;

   /// The open manifest; throws DocumentError when there is none.
   Document& document() const;

   /// The names of the players.
   std::vector<std::string> players() const;

   /// What the panel shows while a manifest is open.
   virtual Node content() = 0;

   /// Takes a panel in that this one shows inside itself.
   void adopt(Panel& panel);
   void adopt(RenderBar& bar);

   /// Runs a change when a value is another one than now; a refusal is told.
   void put(const json::Value& now, const json::Value& value, const std::function<void()>& change) const;

   /// Runs a change; a refusal is told.
   bool try_change(const std::function<void()>& change) const;

   /// Changes what the panel shows, then shows it.
   void change(const std::function<void()>& set) const;

   /// Keeps what a control is given in something the panel shows, then shows the panel again.
   /// @param kept  outlives the view
   template <typename T>
   auto keeps(T& kept) const
   {
      return [this, &kept](const auto& value)
      {
         kept = static_cast<T>(value);
         refresh();
      };
   }

   /// Writes what stops a render under a bar's buttons, or goes on with it.
   static void try_render(RenderBar& bar, const std::function<void()>& start);

   /// A list of names with the chosen one, which stays in the list while it exists.
   static Node names(const std::string& key, const std::vector<std::string>& found,
                     const std::optional<std::string>& selected, std::function<void(const std::string&)> select);

   /// The entry to show: the chosen one while it exists, else the first, or nothing.
   static std::optional<std::string> kept_or_first(const std::vector<std::string>& known,
                                                   const std::optional<std::string>& chosen);

   /// A box of text to read.
   static Node report(const std::string& key, const std::string& text);

   /// A table that takes nothing.
   static Node table(const std::string& key, const std::vector<std::string>& titles,
                     const std::vector<std::vector<std::string>>& rows);

private:
   AudioPage& page_;
   std::string id_;
   std::string title_;
   std::vector<Panel*> inner_;
   std::vector<RenderBar*> bars_;
};

} // namespace jasper
