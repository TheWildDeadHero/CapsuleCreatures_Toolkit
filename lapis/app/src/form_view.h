/// @file
/// Shows the core's elements with KDE's controls.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QHash>
#include <QStringList>
#include <QWidget>

#include <functional>
#include <memory>
#include <vector>

class QKeyEvent;
class QLabel;
class QLineEdit;
class QVBoxLayout;

namespace lapis
{

/// Shows a form of the core and passes on what the user does with it. Controls stay as they are while the form still
/// holds them, so a change never takes the focus, a selection or a scroll position away.
class FormView : public QWidget
{
   Q_OBJECT

public:
   /// @param studio   the window's state
   /// @param is_live  true: every change goes to the page at once; false: values() is asked for them (a dialog)
   /// @param parent   parent widget
   FormView(Studio& studio, bool is_live, QWidget* parent);
   ~FormView() override;

   /// Lays the forms out as KDE's own: names and controls of a whole page in line. Call it before the first form.
   void use_native_layout();

   /// Shows elements.
   /// @param elements  every element followed by those inside it
   void show_form(const ::rust::Vec<ElementData>& elements);

   /// Shows new values of some elements that are already there.
   void update_values(const ::rust::Vec<ElementData>& elements);

   /// Gives the page what the user typed into a field and did not leave yet.
   void commit();

   /// The values of every control, by the elements' names.
   ::rust::Vec<Named> values() const;

Q_SIGNALS:
   /// The user changed a value of a dialog's form.
   void value_changed();

protected:
   bool eventFilter(QObject* watched, QEvent* event) override;

private:
   struct Node;
   using Elements = ::rust::Vec<ElementData>;

   /// Makes an element's control, without the elements inside it.
   std::unique_ptr<Node> make_node(const ElementData& element);

   void make_container(Node& node, const ElementData& element);
   void make_text(Node& node, const ElementData& element);
   void make_button(Node& node, const ElementData& element);
   void make_field(Node& node, const ElementData& element);
   void make_number(Node& node, const ElementData& element);
   void make_slider(Node& node, const ElementData& element);
   void make_text_field(Node& node, const ElementData& element);
   void make_suggesting_field(Node& node, const ElementData& element);
   void make_code(Node& node, const ElementData& element);

   /// Shows an element and those inside it.
   /// @param node      its control
   /// @param elements  the form
   /// @param at        the element's position in it
   /// @return the position after the element and everything inside it
   size_t show_element(Node& node, const Elements& elements, size_t at);

   /// Puts the controls of a container into their places.
   void arrange(Node& node, const Elements& elements, const std::vector<size_t>& places);
   void arrange_split(Node& node, const Elements& elements, const std::vector<size_t>& places);
   void arrange_tabs(Node& node, const Elements& elements, const std::vector<size_t>& places);
   void arrange_row(Node& node, const Elements& elements, const std::vector<size_t>& places);
   void arrange_column(Node& node, const Elements& elements, const std::vector<size_t>& places);

   /// Keeps a field from becoming wider than what is read at a glance.
   void limit_width(const Node& field) const;

   /// Puts short fields that follow each other into columns, in the desktop's own view.
   /// @param node    the container
   /// @param first   the first of them
   /// @param layout  takes the columns
   /// @return how many it took; 0: they are too few
   size_t arrange_short_fields(Node& node, size_t first, QVBoxLayout& layout) const;

   /// Gives the names beside the controls of a page one width.
   void line_up_page(const Node& page) const;

   /// Finds the names beside controls.
   /// @param node    a container
   /// @param labels  takes the names of the page that the container is part of
   void line_up(const Node& node, QList<QLabel*>& labels) const;

   /// Tells the page about Enter in a control that takes it.
   /// @return whether the key is used up
   bool take_enter(const QWidget& widget, const QKeyEvent& keys);

   /// Whether the page has what a line of text holds.
   bool is_given(const QLineEdit& line) const;

   /// Takes a control and those inside it out of the form.
   void forget(const Node& gone);

   /// Grays a control whose value is only there by default.
   static void show_default(Node& node, bool is_default);

   /// Shows an element's value, help and state.
   void update_node(Node& node, const ElementData& element);

   /// Passes a new value on, unless it is the one shown.
   void send(const QString& id, const QString& value);

   Studio& studio;
   const bool is_live;
   bool is_native = false;
   std::unique_ptr<Node> root;
   QHash<QString, Node*> nodes;

   /// True while controls are being filled: their signals are not the user's.
   bool is_filling = false;
};

} // namespace lapis
