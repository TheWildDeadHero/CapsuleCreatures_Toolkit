/// @file
/// A pop-up menu to choose one of some texts.
#pragma once

#include <string>
#include <vector>

#include <Handler.h>
#include <MenuField.h>

namespace jasper::app
{

/// A labelled pop-up menu. Choosing an entry sends the target a message with its "index".
class ChoiceField : public BMenuField
{
public:
   /// @param command  what of the message sent (0: none is)
   ChoiceField(const char* name, const std::string& label, uint32 command);

   /// Sets where the message goes.
   void set_target(BHandler* target);

   /// Replaces the entries; the same ones change nothing.
   void set_choices(const std::vector<std::string>& choices);

   /// Marks an entry, or none (-1). This sends no message.
   void select(int index);

   /// The marked entry's index, or -1.
   int selected() const;

private:
   uint32 command_;
   BHandler* target_ = nullptr;
   std::vector<std::string> choices_;
};

} // namespace jasper::app
