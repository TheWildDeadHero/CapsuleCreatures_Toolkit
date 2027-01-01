/// @file
/// Widgets of one control: texts, buttons, fields, choices and check boxes.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include <Button.h>
#include <CheckBox.h>
#include <GroupView.h>
#include <Slider.h>
#include <StringView.h>
#include <TextControl.h>

#include "choice_field.h"
#include "panels/widget.h"

namespace jasper::app
{

/// Sets a view's font and text color for a style.
void apply_style(BView& view, TextStyle style);

/// A text that wraps where its place ends.
class LabelWidget : public BView, public Widget
{
public:
   explicit LabelWidget(const Dispatch& dispatch);

   BView* view() override;
   BSize MinSize() override;
   BSize MaxSize() override;
   BSize PreferredSize() override;
   void Draw(BRect update) override;
   void FrameResized(float width, float height) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// Breaks the text into lines that fit a width.
   std::vector<std::string> broken(float width) const;
   float height_of(size_t lines) const;

   std::string text_;
   std::vector<std::string> lines_;
   float natural_width_ = 0;
   float word_width_ = 0;   ///< Of the longest word.
};

class ButtonWidget : public BButton, public Widget
{
public:
   explicit ButtonWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   ButtonNode shown_;
};

/// A button that opens a menu.
class MenuButtonWidget : public BButton, public Widget
{
public:
   explicit MenuButtonWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   MenuButtonNode shown_;
};

/// A control behind a label.
class FieldWidget : public BGroupView, public Widget
{
public:
   /// @param control  the control, which the field's view then owns
   FieldWidget(BView* control, const Dispatch& dispatch);

   BView* view() override;
   float label_width() const override;
   void set_label_width(float width) override;

protected:
   void show_label(const std::string& label);

private:
   BStringView* label_;
   float own_width_ = 0;
};

/// A line of text to enter.
class TextFieldWidget : public FieldWidget
{
public:
   explicit TextFieldWidget(const Dispatch& dispatch);

   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   TextFieldWidget(BTextControl* box, const Dispatch& dispatch);

   BTextControl* box_;
   TextFieldNode shown_;

   /// What was entered last; the next node says whether it was taken.
   std::optional<std::string> entered_;
};

/// A whole number to enter, with buttons for the next and the one before.
class NumberFieldWidget : public FieldWidget
{
public:
   explicit NumberFieldWidget(const Dispatch& dispatch);

   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   NumberFieldWidget(BGroupView* controls, const Dispatch& dispatch);
   void enter(int64_t number);

   /// The number in the box, or nothing when the text is none.
   std::optional<int64_t> typed() const;
   void show_value();

   BTextControl* box_;
   BButton* less_;
   BButton* more_;
   NumberFieldNode shown_{};
};

/// A whole number to choose by moving a knob.
class SliderWidget : public BSlider, public Widget
{
public:
   explicit SliderWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   SliderNode shown_{};
};

/// One of some texts.
class ChoiceWidget : public FieldWidget
{
public:
   explicit ChoiceWidget(const Dispatch& dispatch);

   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   ChoiceWidget(ChoiceField* menu, const Dispatch& dispatch);

   ChoiceField* menu_;
   ChoiceNode shown_;
};

class CheckWidget : public BCheckBox, public Widget
{
public:
   explicit CheckWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   CheckNode shown_;
};

} // namespace jasper::app
