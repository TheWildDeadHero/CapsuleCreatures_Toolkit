/// @file
/// What the tabs of the Bestiary tab share.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "panels/node.h"

namespace jasper
{

class BestiaryPanel;

class BestiaryTab
{
public:
   /// @param panel  the panel it is in, which must outlive it
   BestiaryTab(BestiaryPanel& panel, std::string id, std::string title);
   BestiaryTab(const BestiaryTab&) = delete;
   BestiaryTab& operator=(const BestiaryTab&) = delete;
   virtual ~BestiaryTab() = default;

   const std::string& id() const;
   const std::string& title() const;

   virtual Node view(const Bestiary& bestiary) = 0;

   /// Stops what runs by itself while the tab is shown.
   virtual void stop();

protected:
   /// A change of something chosen by its name.
   using NamedChange = std::function<void(Bestiary& bestiary, const std::string& name)>;

   /// How the parts of one kind, such as dexes, are changed.
   struct NamedEdits
   {
      std::string word;   ///< "dex"
      std::function<void(Bestiary&, const std::string& old, const std::string& name)> rename;
      NamedChange remove;
      std::function<void(Bestiary&, const std::string& name, int by)> move;
      std::string rename_tip = {};
      std::string remove_tip = {};
   };

   BestiaryPanel& panel() const;

   /// A list's choice: the one kept when it is still there, or the first (empty: none).
   static std::string kept_choice(const std::string& before, const std::vector<std::string>& names);

   /// The entries with their species.
   static std::vector<ListEntry> entry_list(const Bestiary& bestiary);
   static std::string in_brackets(const std::string& species);

   /// A list beside what it chooses.
   static Node panes(Node list, Node detail);

   /// A list that keeps its choice in a member of the tab.
   Node list(const std::string& key, std::vector<ListEntry> entries, std::string& chosen) const;

   /// The buttons that move what is chosen.
   static std::vector<Node> movers(const std::string& key, const std::function<void(int by)>& move,
                                   const std::string& up_tip = "", const std::string& down_tip = "");

   /// The buttons under a list of named parts.
   /// @param add     asks for what the new one needs
   /// @param chosen  the list's choice
   Node part_buttons(const NamedEdits& edits, const std::function<void()>& add, const std::string& add_tip,
                     std::string& chosen) const;

   /// Asks for the name of a new part, adds it and chooses it.
   void add_named(const std::string& word, std::string& chosen, const NamedChange& add) const;

   /// Changes what is chosen, or says that nothing is.
   bool change_chosen(const std::string& action, const std::string& missing, const std::string& chosen,
                      const NamedChange& change) const;

   /// A check box for each of some names.
   static Node checks(const std::string& key, const std::vector<std::string>& names,
                      const std::vector<std::string>& ticked,
                      const std::function<void(const std::vector<std::string>& ticked)>& change);

   /// Chooses a row's name in a table of named parts.
   std::function<void(int row)> choose_row(const std::vector<std::string>& names, std::string& chosen) const;

private:
   BestiaryPanel& panel_;
   std::string id_;
   std::string title_;
};

/// What is typed about a part until it is applied. It starts again when another part is shown or the part changes.
template <typename Typed>
class Draft
{
public:
   /// @param source  the part: its name and what it holds
   /// @param start   what is typed at first
   Typed& of(const std::string& source, const std::function<Typed()>& start)
   {
      if (source_ != source || !is_started_)
      {
         typed_ = start();
         source_ = source;
         is_started_ = true;
      }

      return typed_;
   }

   void drop()
   {
      is_started_ = false;
   }

private:
   std::string source_;
   bool is_started_ = false;
   Typed typed_ = {};
};

} // namespace jasper
