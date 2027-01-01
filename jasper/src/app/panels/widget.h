/// @file
/// How a node of a page is shown: every widget is a view that shows one node, and takes the next one in its place as
/// long as it is of the same kind and has the same key. So a control the user is in stays the same control.
#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include <View.h>

#include "panels/node.h"

namespace jasper::app
{

/// Hands work to the thread that owns the pages. It runs after the current message, when no control of the page is in
/// the middle of something: the work may well replace the control it came from.
using Dispatch = std::function<void(std::function<void()>)>;

/// A width in characters and a height in lines, in pixels.
/// @{
float character_width(float characters);
float line_height(float lines);
/// @}

/// The whole pixel in the middle between two places.
float middle(float a, float b);

/// Haiku's colors have none for a warning.
inline constexpr rgb_color kWarningColor = {0xC0, 0x80, 0x10, 0xFF};

/// The part every widget has beside its view.
class Widget
{
public:
   explicit Widget(Dispatch dispatch);
   virtual ~Widget() = default;

   /// The view to put on the page. It owns the widget: it is the same object.
   virtual BView* view() = 0;

   /// Whether the widget can show a node: one of its kind with its key.
   bool fits(const Node& node) const;

   /// Shows a node that fits.
   void show(const Node& node);

   /// Hands over what was typed but not entered yet.
   virtual void commit();

   /// @name Labels in front of fields
   /// Fields one below the other start at the same place.
   ///@{

   /// The width of the label (0: no field).
   virtual float label_width() const;
   virtual void set_label_width(float width);
   ///@}

protected:
   /// Shows what is particular to the kind. The common traits are taken care of.
   virtual void show_node(const Node& node) = 0;

   /// Switches the controls on or off.
   virtual void enable(bool is_enabled) = 0;

   /// Runs work with the pages.
   void dispatch(std::function<void()> work) const;

   const Dispatch& dispatcher() const;

private:
   Dispatch dispatch_;
   std::string key_;
   std::string tip_;
   size_t kind_ = 0;
   bool is_new_ = true;
};

/// Makes the widget for a node, showing it.
Widget* make_widget(const Node& node, const Dispatch& dispatch);

/// The sum of a node's traits and those of the ones it is in: a disabled row disables its controls.
Node inherited(const Node& child, const Node& parent);

} // namespace jasper::app
