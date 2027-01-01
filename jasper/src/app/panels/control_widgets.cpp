/// @file
/// See control_widgets.h.
#include "panels/control_widgets.h"

#include <algorithm>
#include <charconv>
#include <cmath>

#include <ControlLook.h>
#include <GroupLayout.h>
#include <MenuItem.h>
#include <PopUpMenu.h>
#include <SpaceLayoutItem.h>

#include "icons.h"
#include "panels/icon_names.h"
#include "text.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kUsed = 'jUse';
constexpr uint32 kLess = 'jLes';
constexpr uint32 kMore = 'jMor';

/// Characters a text keeps at least before it wraps, and asks for at most.
constexpr float kNarrowText = 24;
constexpr float kWideText = 60;

/// Characters a single word may keep a text from getting narrower than: names fit whole, long paths do not count.
constexpr float kLongWord = 36;

/// Characters a field shows at least.
constexpr float kNarrowField = 10;
constexpr float kNumberField = 7;

/// Share of a muted text's color in the mix with the background.
constexpr uint8 kMutedShare = 100;

constexpr float kHeadingSize = 1.2f;

/// Opens a menu below a view.
/// @param run  gets the click of the chosen entry
void open_menu(BView& below, const std::vector<MenuEntry>& entries,
               const std::function<void(std::function<void()>)>& run)
{
   std::vector<std::function<void()>> clicks;

   // Every entry carries its click's number.
   std::function<void(BMenu&, const std::vector<MenuEntry>&)> fill = [&](BMenu& menu, const auto& added)
   {
      for (const MenuEntry& entry : added)
      {
         if (entry.label.empty())
         {
            menu.AddSeparatorItem();
            continue;
         }

         BMenuItem* item;

         if (entry.entries.empty())
         {
            item = new BMenuItem(entry.label.c_str(), new BMessage(static_cast<uint32>(clicks.size())));
            clicks.push_back(entry.click);
         }
         else
         {
            auto* inside = new BMenu(entry.label.c_str());
            fill(*inside, entry.entries);
            item = new BMenuItem(inside);
         }

         item->SetMarked(entry.is_ticked);
         item->SetEnabled(entry.is_enabled);
         menu.AddItem(item);
      }
   };

   BPopUpMenu menu("menu", false, false);
   fill(menu, entries);
   BPoint corner = below.ConvertToScreen(below.Bounds().LeftBottom());

   if (BMenuItem* chosen = menu.Go(corner))
   {
      if (std::function<void()> click = clicks.at(chosen->Message()->what))
      {
         run(std::move(click));
      }
   }
}

/// Keeps a control at its own width where there is more room.
void keep_width(BView& control)
{
   control.SetExplicitMaxSize(BSize(B_SIZE_UNSET, B_SIZE_UNSET));
   control.SetExplicitMaxSize(BSize(control.PreferredSize().width, B_SIZE_UNSET));
   control.SetExplicitAlignment(BAlignment(B_ALIGN_LEFT, B_ALIGN_VERTICAL_CENTER));
}

} // namespace

void apply_style(BView& view, TextStyle style)
{
   BFont font(style == TextStyle::Heading ? be_bold_font : style == TextStyle::Mono ? be_fixed_font : be_plain_font);

   if (style == TextStyle::Heading)
   {
      font.SetSize(font.Size() * kHeadingSize);
   }

   view.SetFont(&font);

   switch (style)
   {
   case TextStyle::Error:
      view.SetHighUIColor(B_FAILURE_COLOR);
      break;

   case TextStyle::Warning:
      view.SetHighColor(kWarningColor);
      break;

   case TextStyle::Muted:
      view.SetHighColor(mix_color(ui_color(B_PANEL_TEXT_COLOR), ui_color(B_PANEL_BACKGROUND_COLOR), kMutedShare));
      break;

   default:
      view.SetHighUIColor(B_PANEL_TEXT_COLOR);
      break;
   }
}

// -- texts ------------------------------------------------------------------------------------------------------------

LabelWidget::LabelWidget(const Dispatch& dispatch) :
   BView("label", B_WILL_DRAW | B_FRAME_EVENTS | B_SUPPORTS_LAYOUT | B_FULL_UPDATE_ON_RESIZE), Widget(dispatch)
{
   SetViewUIColor(B_PANEL_BACKGROUND_COLOR);
}

BView* LabelWidget::view()
{
   return this;
}

float LabelWidget::height_of(size_t lines) const
{
   font_height height;
   GetFontHeight(&height);
   float line = std::ceil(height.ascent + height.descent + height.leading);
   return line * static_cast<float>(std::max<size_t>(lines, 1)) - 1;
}

BSize LabelWidget::MinSize()
{
   float narrow = std::max(character_width(kNarrowText), std::min(word_width_, character_width(kLongWord)));
   return BSize(std::min(natural_width_, narrow), height_of(lines_.size()));
}

BSize LabelWidget::MaxSize()
{
   return BSize(B_SIZE_UNLIMITED, height_of(lines_.size()));
}

BSize LabelWidget::PreferredSize()
{
   return BSize(std::min(natural_width_, character_width(kWideText)), height_of(lines_.size()));
}

std::vector<std::string> LabelWidget::broken(float width) const
{
   std::vector<std::string> lines;

   for (const std::string& paragraph : split(text_, '\n'))
   {
      std::string line;

      for (const std::string& word : split(paragraph, ' '))
      {
         std::string longer = line.empty() ? word : line + " " + word;

         if (!line.empty() && StringWidth(longer.c_str()) > width)
         {
            lines.push_back(line);
            longer = word;
         }

         line = longer;
      }

      lines.push_back(line);
   }

   return lines;
}

void LabelWidget::show_node(const Node& node)
{
   const LabelNode* label = std::get_if<LabelNode>(&node.kind);
   std::string text = label != nullptr ? label->text : "";
   apply_style(*this, label != nullptr ? label->style : TextStyle::Normal);

   if (text == text_ && !lines_.empty())
   {
      return;
   }

   text_ = text;
   natural_width_ = 0;
   word_width_ = 0;

   for (const std::string& paragraph : split(text_, '\n'))
   {
      natural_width_ = std::max(natural_width_, std::ceil(StringWidth(paragraph.c_str())) + 1);

      for (const std::string& word : split(paragraph, ' '))
      {
         word_width_ = std::max(word_width_, std::ceil(StringWidth(word.c_str())) + 1);
      }
   }

   // Before its first layout the label has no width to break the text at.
   float width = Bounds().Width() > 1 ? Bounds().Width() : character_width(kWideText);
   lines_ = broken(width);
   InvalidateLayout();
   Invalidate();
}

void LabelWidget::enable(bool)
{
}

void LabelWidget::Draw(BRect)
{
   font_height height;
   GetFontHeight(&height);
   float line_step = std::ceil(height.ascent + height.descent + height.leading);
   float baseline = std::ceil(height.ascent);
   SetLowUIColor(B_PANEL_BACKGROUND_COLOR);

   for (const std::string& line : lines_)
   {
      DrawString(line.c_str(), BPoint(0, baseline));
      baseline += line_step;
   }
}

void LabelWidget::FrameResized(float width, float)
{
   std::vector<std::string> lines = broken(width);

   if (lines != lines_)
   {
      bool is_other_height = lines.size() != lines_.size();
      lines_ = std::move(lines);

      if (is_other_height)
      {
         InvalidateLayout();
      }

      Invalidate();
   }
}

// -- buttons ----------------------------------------------------------------------------------------------------------

ButtonWidget::ButtonWidget(const Dispatch& dispatch) :
   BButton("button", "", new BMessage(kUsed)), Widget(dispatch)
{
}

BView* ButtonWidget::view()
{
   return this;
}

void ButtonWidget::AttachedToWindow()
{
   BButton::AttachedToWindow();
   SetTarget(this);
}

void ButtonWidget::MessageReceived(BMessage* message)
{
   if (message->what == kUsed)
   {
      dispatch(shown_.click);
      return;
   }

   BButton::MessageReceived(message);
}

void ButtonWidget::show_node(const Node& node)
{
   std::string before = shown_.label;
   shown_ = std::get<ButtonNode>(node.kind);

   if (shown_.label != before)
   {
      SetLabel(shown_.label.c_str());
      show_icon(*this, icon_of_button(shown_.label));
      keep_width(*this);
   }
}

void ButtonWidget::enable(bool is_enabled)
{
   SetEnabled(is_enabled);
}

MenuButtonWidget::MenuButtonWidget(const Dispatch& dispatch) :
   BButton("menu button", "", new BMessage(kUsed)), Widget(dispatch)
{
   SetBehavior(B_POP_UP_BEHAVIOR);
   SetPopUpMessage(new BMessage(kUsed));
}

BView* MenuButtonWidget::view()
{
   return this;
}

void MenuButtonWidget::AttachedToWindow()
{
   BButton::AttachedToWindow();
   SetTarget(this);
}

void MenuButtonWidget::MessageReceived(BMessage* message)
{
   if (message->what == kUsed)
   {
      open_menu(*this, shown_.entries, [this](std::function<void()> click) { dispatch(std::move(click)); });
      return;
   }

   BButton::MessageReceived(message);
}

void MenuButtonWidget::show_node(const Node& node)
{
   std::string before = shown_.label;
   shown_ = std::get<MenuButtonNode>(node.kind);

   if (shown_.label != before)
   {
      SetLabel(shown_.label.c_str());
      show_icon(*this, icon_of_button(shown_.label));
      keep_width(*this);
   }
}

void MenuButtonWidget::enable(bool is_enabled)
{
   SetEnabled(is_enabled);
}

// -- fields -----------------------------------------------------------------------------------------------------------

FieldWidget::FieldWidget(BView* control, const Dispatch& dispatch) :
   BGroupView(B_HORIZONTAL, B_USE_SMALL_SPACING), Widget(dispatch), label_(new BStringView("label", ""))
{
   AddChild(label_);
   AddChild(control);
}

BView* FieldWidget::view()
{
   return this;
}

float FieldWidget::label_width() const
{
   return own_width_;
}

void FieldWidget::set_label_width(float width)
{
   if (own_width_ > 0)
   {
      label_->SetExplicitMinSize(BSize(width, B_SIZE_UNSET));
      label_->SetExplicitMaxSize(BSize(width, B_SIZE_UNSET));
   }
}

void FieldWidget::show_label(const std::string& label)
{
   std::string text = label.empty() || label.ends_with('?') ? label : label + ":";

   if (text != label_->Text())
   {
      label_->SetText(text.c_str());
      own_width_ = text.empty() ? 0 : std::ceil(label_->StringWidth(text.c_str())) + 1;
      set_label_width(own_width_);
   }

   if (text.empty() && !label_->IsHidden(label_))
   {
      label_->Hide();
   }
}

TextFieldWidget::TextFieldWidget(const Dispatch& dispatch) :
   TextFieldWidget(new BTextControl("text", nullptr, "", new BMessage(kUsed)), dispatch)
{
}

TextFieldWidget::TextFieldWidget(BTextControl* box, const Dispatch& dispatch) : FieldWidget(box, dispatch), box_(box)
{
   box_->TextView()->SetExplicitMinSize(BSize(character_width(kNarrowField), B_SIZE_UNSET));
}

void TextFieldWidget::AttachedToWindow()
{
   FieldWidget::AttachedToWindow();
   box_->SetTarget(this);
}

void TextFieldWidget::MessageReceived(BMessage* message)
{
   if (message->what == kUsed)
   {
      commit();
      return;
   }

   FieldWidget::MessageReceived(message);
}

void TextFieldWidget::commit()
{
   std::string text = box_->Text();

   if (text != entered_.value_or(shown_.value))
   {
      entered_ = text;
      dispatch([enter = shown_.commit, text] { enter(text); });
   }
}

void TextFieldWidget::show_node(const Node& node)
{
   const TextFieldNode& next = std::get<TextFieldNode>(node.kind);
   show_label(next.label);

   // What the user is typing stays, unless it was entered: then the page's answer counts, also when it refused.
   bool is_typing = box_->TextView()->IsFocus() && !entered_ && box_->Text() != shown_.value;
   shown_ = next;
   entered_.reset();

   if (!is_typing && shown_.value != box_->Text())
   {
      box_->SetText(shown_.value.c_str());
   }
}

void TextFieldWidget::enable(bool is_enabled)
{
   box_->SetEnabled(is_enabled);
}

NumberFieldWidget::NumberFieldWidget(const Dispatch& dispatch) :
   NumberFieldWidget(new BGroupView(B_HORIZONTAL, 0), dispatch)
{
}

NumberFieldWidget::NumberFieldWidget(BGroupView* controls, const Dispatch& dispatch) :
   FieldWidget(controls, dispatch), box_(new BTextControl("number", nullptr, "", new BMessage(kUsed))),
   less_(new BButton("less", "-", new BMessage(kLess))), more_(new BButton("more", "+", new BMessage(kMore)))
{
   box_->TextView()->SetExplicitMinSize(BSize(character_width(kNumberField), B_SIZE_UNSET));
   box_->TextView()->SetExplicitMaxSize(BSize(character_width(kNumberField), B_SIZE_UNSET));
   controls->AddChild(box_);

   // Without a widest size the box would take the room behind it.
   box_->SetExplicitMaxSize(BSize(box_->PreferredSize().width, B_SIZE_UNSET));
   BSize side(box_->PreferredSize().height, box_->PreferredSize().height);

   for (BButton* button : {less_, more_})
   {
      button->SetExplicitSize(side);
      controls->AddChild(button);
   }

   controls->GroupLayout()->AddItem(BSpaceLayoutItem::CreateGlue());
}

void NumberFieldWidget::AttachedToWindow()
{
   FieldWidget::AttachedToWindow();
   box_->SetTarget(this);
   less_->SetTarget(this);
   more_->SetTarget(this);
}

void NumberFieldWidget::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kUsed:
      commit();
      break;

   case kLess:
      enter(typed().value_or(shown_.value) - 1);
      break;

   case kMore:
      enter(typed().value_or(shown_.value) + 1);
      break;

   default:
      FieldWidget::MessageReceived(message);
      break;
   }
}

std::optional<int64_t> NumberFieldWidget::typed() const
{
   std::string text = trimmed(box_->Text());
   int64_t number = 0;
   auto [end, problem] = std::from_chars(text.data(), text.data() + text.size(), number);
   bool is_number = problem == std::errc() && end == text.data() + text.size();
   return is_number ? std::optional(number) : std::nullopt;
}

void NumberFieldWidget::enter(int64_t number)
{
   int64_t allowed = std::clamp(number, shown_.least, shown_.most);

   if (allowed != shown_.value)
   {
      // The page's answer counts: it shows its number again when it refuses this one.
      shown_.value = allowed;
      dispatch([enter = shown_.commit, allowed] { enter(allowed); });
   }

   show_value();
}

void NumberFieldWidget::commit()
{
   enter(typed().value_or(shown_.value));
}

void NumberFieldWidget::show_value()
{
   std::string text = std::to_string(shown_.value);

   if (text != box_->Text())
   {
      box_->SetText(text.c_str());
   }
}

void NumberFieldWidget::show_node(const Node& node)
{
   const NumberFieldNode& next = std::get<NumberFieldNode>(node.kind);
   show_label(next.label);
   bool is_typing = box_->TextView()->IsFocus() && box_->Text() != std::to_string(shown_.value);
   shown_ = next;

   if (!is_typing)
   {
      show_value();
   }
}

void NumberFieldWidget::enable(bool is_enabled)
{
   box_->SetEnabled(is_enabled);
   less_->SetEnabled(is_enabled && shown_.value > shown_.least);
   more_->SetEnabled(is_enabled && shown_.value < shown_.most);
}

SliderWidget::SliderWidget(const Dispatch& dispatch) :
   BSlider("slider", "", new BMessage(kUsed), 0, 1, B_HORIZONTAL), Widget(dispatch)
{
   // Each place the knob passes is told, not only the one where it is let go.
   SetModificationMessage(new BMessage(kUsed));
   SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
}

BView* SliderWidget::view()
{
   return this;
}

void SliderWidget::AttachedToWindow()
{
   BSlider::AttachedToWindow();
   SetTarget(this);
}

void SliderWidget::MessageReceived(BMessage* message)
{
   if (message->what != kUsed)
   {
      BSlider::MessageReceived(message);
      return;
   }

   if (int64_t number = Value(); number != shown_.value)
   {
      shown_.value = number;
      dispatch([set = shown_.set, number] { set(number); });
   }
}

void SliderWidget::show_node(const Node& node)
{
   const SliderNode& next = std::get<SliderNode>(node.kind);

   if (next.least != shown_.least || next.most != shown_.most)
   {
      SetLimits(static_cast<int32>(next.least), static_cast<int32>(next.most));
   }

   // While the knob is dragged the page may answer late: the mouse decides then.
   if (!IsTracking() && next.value != Value())
   {
      SetValue(static_cast<int32>(next.value));
   }

   shown_ = next;
}

void SliderWidget::enable(bool is_enabled)
{
   SetEnabled(is_enabled);
}

ChoiceWidget::ChoiceWidget(const Dispatch& dispatch) :
   ChoiceWidget(new ChoiceField("choice", "", kUsed), dispatch)
{
}

ChoiceWidget::ChoiceWidget(ChoiceField* menu, const Dispatch& dispatch) : FieldWidget(menu, dispatch), menu_(menu)
{
}

void ChoiceWidget::AttachedToWindow()
{
   FieldWidget::AttachedToWindow();
   menu_->set_target(this);
}

void ChoiceWidget::MessageReceived(BMessage* message)
{
   if (message->what == kUsed)
   {
      int index = message->GetInt32("index", -1);

      if (index >= 0 && index != shown_.selected)
      {
         dispatch([select = shown_.select, index] { select(index); });
      }

      return;
   }

   FieldWidget::MessageReceived(message);
}

void ChoiceWidget::show_node(const Node& node)
{
   shown_ = std::get<ChoiceNode>(node.kind);
   show_label(shown_.label);
   menu_->set_choices(shown_.options);
   menu_->select(shown_.selected);
}

void ChoiceWidget::enable(bool is_enabled)
{
   menu_->SetEnabled(is_enabled);
}

// -- check boxes ------------------------------------------------------------------------------------------------------

CheckWidget::CheckWidget(const Dispatch& dispatch) : BCheckBox("check", "", new BMessage(kUsed)), Widget(dispatch)
{
}

BView* CheckWidget::view()
{
   return this;
}

void CheckWidget::AttachedToWindow()
{
   BCheckBox::AttachedToWindow();
   SetTarget(this);
}

void CheckWidget::MessageReceived(BMessage* message)
{
   if (message->what == kUsed)
   {
      dispatch([set = shown_.set, value = Value() == B_CONTROL_ON] { set(value); });
      return;
   }

   BCheckBox::MessageReceived(message);
}

void CheckWidget::show_node(const Node& node)
{
   std::string before = shown_.label;
   shown_ = std::get<CheckNode>(node.kind);

   if (shown_.label != before)
   {
      SetLabel(shown_.label.c_str());
   }

   SetValue(shown_.value ? B_CONTROL_ON : B_CONTROL_OFF);
}

void CheckWidget::enable(bool is_enabled)
{
   SetEnabled(is_enabled);
}

} // namespace jasper::app
