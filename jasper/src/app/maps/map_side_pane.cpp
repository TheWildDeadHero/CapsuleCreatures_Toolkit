/// @file
/// See map_side_pane.h.
#include "maps/map_side_pane.h"

#include <algorithm>
#include <charconv>
#include <cstring>

#include <Button.h>
#include <CardLayout.h>
#include <LayoutBuilder.h>
#include <ScrollView.h>
#include <Window.h>

#include "dialogs.h"
#include "drawing/map_scene.h"
#include "icons.h"
#include "page_tabs.h"
#include "panels/icon_names.h"
#include "text.h"
#include "worlds/map_border.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_layers.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kLayerChosen = 'jLay';
constexpr uint32 kLayerEdited = 'jLEd';
constexpr uint32 kAddLayer = 'jLAd';
constexpr uint32 kRemoveLayer = 'jLRm';
constexpr uint32 kFieldChosen = 'jFld';
constexpr uint32 kValueChosen = 'jVal';
constexpr uint32 kNumberTyped = 'jNum';
constexpr uint32 kBehaviorChosen = 'jBeh';
constexpr uint32 kEncounterChosen = 'jEnc';
constexpr uint32 kBorderSized = 'jBSz';
constexpr uint32 kChooseBackdrop = 'jBdr';
constexpr uint32 kTrim = 'jTrm';
constexpr uint32 kUseAll = 'jAll';
constexpr uint32 kChooseTilesets = 'jTil';

/// Highest value still offered as a menu; attributes with more values are typed.
constexpr int64_t kMostChoices = 15;

/// Cards of the settings.
enum SettingsCard : int32
{
   kLayerCard,
   kFieldCard,
};

/// Cards of the attribute's value.
enum ValueCard : int32
{
   kChoiceCard,
   kNumberCard,
   kBehaviorCard,
   kEncounterCard,
};

/// Labels of the attributes, in the order of kAttributeFields.
const std::vector<std::string> kFieldLabels = {
   "Collision", "Elevation", "Behavior", "Encounter", "Encounter slot", "Environment tag",
};

/// Whole numbers as texts.
std::vector<std::string> numbers(int64_t first, int64_t last)
{
   std::vector<std::string> texts;

   for (int64_t number = first; number <= last; number++)
   {
      texts.push_back(to_text(number));
   }

   return texts;
}

std::vector<std::string> background_names()
{
   std::vector<std::string> names;

   for (int bg = 0; bg <= kMaxBg; bg++)
   {
      names.push_back(message("BG", bg));
   }

   return names;
}

BButton* make_button(const char* label, uint32 command, const char* tip)
{
   auto* button = new BButton(label, label, new BMessage(command));
   button->SetToolTip(tip);
   show_icon(*button, icon_of_button(label));
   return button;
}

BStringView* make_line(const char* name)
{
   auto* line = new BStringView(name, "");
   line->SetTruncation(B_TRUNCATE_END);
   line->SetExplicitMinSize(BSize(0, B_SIZE_UNSET));
   line->SetExplicitMaxSize(BSize(B_SIZE_UNLIMITED, B_SIZE_UNSET));
   return line;
}

/// Gives every control below a view a target.
void set_targets(BView& view, BHandler* target)
{
   for (int32 i = 0; BView* child = view.ChildAt(i); i++)
   {
      if (auto* choice = dynamic_cast<ChoiceField*>(child))
      {
         choice->set_target(target);
         continue;
      }

      if (auto* control = dynamic_cast<BControl*>(child))
      {
         control->SetTarget(target);
      }

      set_targets(*child, target);
   }
}

} // namespace

MapSidePane::MapSidePane() :
   BSplitView(B_VERTICAL), layers_(new LayerList()), settings_(new BCardView("settings")),
   layer_bg_(new ChoiceField("background", "Background:", kLayerEdited)),
   layer_priority_(new ChoiceField("priority", "Priority (0: front):", kLayerEdited)),
   layer_purpose_(new ChoiceField("purpose", "Purpose:", kLayerEdited)),
   field_(new ChoiceField("attribute", "Attribute:", kFieldChosen)), field_values_(new BCardView("value")),
   field_choice_(new ChoiceField("choice", "Value:", kValueChosen)),
   field_number_(new BTextControl("number", "Value:", "", new BMessage(kNumberTyped))),
   field_behavior_(new ChoiceField("behavior", "Behavior:", kBehaviorChosen)),
   field_encounter_(new ChoiceField("encounter", "Encounter:", kEncounterChosen)), border_(new BorderView()),
   border_w_(new ChoiceField("width", "Width:", kBorderSized)),
   border_h_(new ChoiceField("height", "Height:", kBorderSized)),
   every_metatile_(new BCheckBox("every metatile", "Dictionary: every metatile of the tilesets",
                                 new BMessage(kUseAll))),
   tilesets_(make_line("tilesets")), palette_(new PaletteView()), palette_name_(make_line("palette name"))
{
   std::vector<std::string> purposes(kPurposes.begin(), kPurposes.end());
   layer_bg_->set_choices(background_names());
   layer_priority_->set_choices(numbers(0, kMaxPriority));
   layer_purpose_->set_choices(purposes);
   field_->set_choices(kFieldLabels);
   field_encounter_->set_choices({"Encounters", "No encounters"});
   border_w_->set_choices(numbers(1, kMaxBorderSize));
   border_h_->set_choices(numbers(1, kMaxBorderSize));

   layers_->SetSelectionMessage(new BMessage(kLayerChosen));
   layers_->visibility_changed = [this](std::optional<int> layer, bool shown)
   {
      if (session_ != nullptr)
      {
         layer ? session_->show_layer(*layer, shown) : session_->show_attributes(shown);
      }
   };
   palette_->hovered = [this](const std::optional<std::string>& name) { show_name(name); };

   auto* tabs = new PageTabs("map settings", B_WIDTH_FROM_LABEL);
   tabs->SetBorder(B_NO_BORDER);
   tabs->AddTab(make_layer_page());
   tabs->AddTab(make_border_page());

   auto* palette_scroller = new BScrollView("palette scroller", palette_, 0, false, true);

   BLayoutBuilder::Split<>(this)
      .Add(tabs)
      .AddGroup(B_VERTICAL, B_USE_SMALL_SPACING)
         .SetInsets(0, B_USE_SMALL_SPACING, 0, 0)
         .AddGroup(B_HORIZONTAL)
            .Add(make_button("Tilesets" B_UTF8_ELLIPSIS, kChooseTilesets, "Choose the tilesets this map draws from"))
            .Add(tilesets_)
         .End()
         .Add(palette_scroller)
         .Add(palette_name_)
      .End();
}

BView* MapSidePane::make_layer_page()
{
   enum Row : int32
   {
      kBackgroundRow,
      kPriorityRow,
      kPurposeRow,
   };

   auto* layer_settings = new BGridView();
   BLayoutBuilder::Grid<>(layer_settings)
      .AddMenuField(layer_bg_, 0, kBackgroundRow)
      .AddMenuField(layer_priority_, 0, kPriorityRow)
      .AddMenuField(layer_purpose_, 0, kPurposeRow);

   field_values_->AddChild(field_choice_);
   field_values_->AddChild(field_number_);
   field_values_->AddChild(field_behavior_);
   field_values_->AddChild(field_encounter_);

   auto* field_settings = new BGroupView(B_VERTICAL, B_USE_SMALL_SPACING);
   BLayoutBuilder::Group<>(field_settings)
      .Add(field_)
      .Add(field_values_);

   settings_->AddChild(layer_settings);
   settings_->AddChild(field_settings);

   auto* page = new BGroupView("Layers", B_VERTICAL);
   BLayoutBuilder::Group<>(page)
      .SetInsets(B_USE_SMALL_SPACING)
      .Add(new BScrollView("layer scroller", layers_, 0, false, true))
      .AddGroup(B_HORIZONTAL, B_USE_SMALL_SPACING)
         .Add(make_button("Add layer" B_UTF8_ELLIPSIS, kAddLayer, "Add a tile layer on a free background"))
         .Add(make_button("Remove layer", kRemoveLayer,
                          "Remove the current tile layer and everything painted on it"))
         .AddGlue()
      .End()
      .Add(settings_)
      .AddGlue();
   return page;
}

BView* MapSidePane::make_border_page()
{
   border_->SetToolTip("Fills the space outside the map. The current tile layer is painted, with the same tools as the "
                       "map;\nit has no attributes and is always blocked.");
   every_metatile_->SetToolTip("On: the map's cells index all metatiles of its tilesets in order, as imported maps do."
                               "\nOff: the dictionary lists the metatiles painted. The map looks the same either way.");

   auto* page = new BGroupView("Border and map", B_VERTICAL);
   BLayoutBuilder::Group<>(page)
      .SetInsets(B_USE_SMALL_SPACING)
      .AddGroup(B_HORIZONTAL)
         .Add(border_)
         .AddGlue()
      .End()
      .AddGroup(B_HORIZONTAL)
         .Add(border_w_)
         .Add(border_h_)
         .AddGlue()
      .End()
      .Add(every_metatile_)
      .Add(make_button("Backdrop color" B_UTF8_ELLIPSIS, kChooseBackdrop, "The color behind every layer"))
      .Add(make_button("Remove empty chunks", kTrim, "Remove the chunks without a painted cell"))
      .AddGlue();
   return page;
}

void MapSidePane::AttachedToWindow()
{
   BSplitView::AttachedToWindow();
   set_targets(*this, this);
   layers_->SetTarget(this);
}

void MapSidePane::show(MapSession* session)
{
   session_ = session;
   layers_->show(session);
   fill_settings();
   border_->show(session);
   palette_->show(session);
}

void MapSidePane::show_pick()
{
   fill_field();
   palette_->Invalidate();
   show_name(std::nullopt);
}

void MapSidePane::MessageReceived(BMessage* message)
{
   if (session_ == nullptr || session_->map() == nullptr)
   {
      BSplitView::MessageReceived(message);
      return;
   }

   int32 index = message->GetInt32("index", -1);

   switch (message->what)
   {
   case kLayerChosen:
      if (index >= 0 && index < layers_->CountItems() && layers_->layer_of(index) != session_->layer())
      {
         session_->select_layer(layers_->layer_of(index));
      }
      else if (index < 0)
      {
         // A click below the list takes the selection away; there is always a current layer.
         layers_->show(session_);
      }

      break;

   case kLayerEdited:
      edit_layer();
      break;

   case kAddLayer:
      add_layer();
      break;

   case kRemoveLayer:
      remove_layer();
      break;

   case kFieldChosen:
      session_->select_field(kAttributeFields.at(static_cast<size_t>(index)));
      session_->show_attributes(session_->attributes_shown());
      break;

   case kValueChosen:
      session_->select_value(index);
      break;

   case kNumberTyped:
      set_typed_value();
      break;

   case kBehaviorChosen:
      session_->select_behavior(session_->world().behavior_names().at(static_cast<size_t>(index)));
      break;

   case kEncounterChosen:
      // "Encounters" comes first.
      session_->select_value(index == 0 ? 1 : 0);
      break;

   case kBorderSized:
      session_->resize_border(border_w_->selected() + 1, border_h_->selected() + 1);
      break;

   case kChooseBackdrop:
      choose_backdrop();
      break;

   case kTrim:
      session_->trim();
      break;

   case kUseAll:
      session_->set_uses_all(every_metatile_->Value() == B_CONTROL_ON);
      break;

   case kChooseTilesets:
      choose_tilesets();
      break;

   default:
      BSplitView::MessageReceived(message);
      break;
   }
}

// -- filling ----------------------------------------------------------------------------------------------------------

void MapSidePane::fill_settings()
{
   const json::Object* map = session_ != nullptr ? session_->map() : nullptr;

   if (map == nullptr)
   {
      tilesets_->SetText("");
      return;
   }

   std::optional<int> index = session_->layer();
   settings_->CardLayout()->SetVisibleItem(index ? kLayerCard : kFieldCard);

   if (index)
   {
      const json::Object& layer = *session_->layers()[static_cast<size_t>(*index)];
      auto purpose = std::find(kPurposes.begin(), kPurposes.end(), map_layers::purpose(layer));
      layer_bg_->select(map_layers::bg(layer));
      layer_priority_->select(map_layers::priority(layer));
      layer_purpose_->select(purpose != kPurposes.end() ? static_cast<int>(purpose - kPurposes.begin()) : -1);
   }

   field_behavior_->set_choices(session_->world().behavior_names());
   fill_field();

   MapBorder pattern = MapBorder::of(*map);
   border_w_->select(pattern.w - 1);
   border_h_->select(pattern.h - 1);
   every_metatile_->SetValue(map_dictionary::uses_all(*map) ? B_CONTROL_ON : B_CONTROL_OFF);

   std::vector<std::string> used;

   for (const PaletteSection& section : session_->palette())
   {
      used.push_back(section.tileset);
   }

   std::string listed = used.empty() ? "none yet" : join(used, ", ");
   tilesets_->SetText(listed.c_str());
   tilesets_->SetToolTip(listed.c_str());
}

void MapSidePane::fill_field()
{
   if (session_ == nullptr)
   {
      return;
   }

   AttributeField chosen = session_->field();
   int64_t highest = attribute_cell::highest(chosen);
   ValueCard card = kChoiceCard;
   field_->select(static_cast<int>(chosen));

   if (chosen == AttributeField::Behavior)
   {
      const std::optional<std::string>& behavior = session_->field_behavior();
      field_behavior_->select(behavior ? index_of(session_->world().behavior_names(), *behavior) : -1);
      card = kBehaviorCard;
   }
   else if (chosen == AttributeField::Encounter)
   {
      field_encounter_->select(session_->field_value() != 0 ? 0 : 1);
      card = kEncounterCard;
   }
   else if (highest <= kMostChoices)
   {
      field_choice_->set_choices(numbers(0, highest));
      field_choice_->select(static_cast<int>(session_->field_value()));
   }
   else
   {
      std::string typed = to_text(session_->field_value());

      // Setting the same text again would move the cursor while the user types.
      if (typed != field_number_->Text())
      {
         field_number_->SetText(typed.c_str());
      }

      field_number_->SetToolTip(message("0 to ", highest).c_str());
      card = kNumberCard;
   }

   field_values_->CardLayout()->SetVisibleItem(card);
}

void MapSidePane::show_name(const std::optional<std::string>& hovered)
{
   std::string text = hovered.value_or("");

   if (!hovered && session_ != nullptr && session_->stamp())
   {
      const Stamp& stamp = *session_->stamp();
      text = stamp.is_single() ? stamp.entry(0, 0).value_or("")
                               : message(stamp.w(), " x ", stamp.h(), " metatiles");
   }

   palette_name_->SetText(text.c_str());
}

// -- actions ----------------------------------------------------------------------------------------------------------

void MapSidePane::edit_layer()
{
   size_t purpose = static_cast<size_t>(std::max(0, layer_purpose_->selected()));
   session_->set_layer(layer_bg_->selected(), layer_priority_->selected(), std::string(kPurposes[purpose]));
}

void MapSidePane::add_layer()
{
   std::vector<int> free = map_layers::free_bgs(*session_->map());

   if (free.empty())
   {
      dialogs::tell("Add layer", "The map already uses all four backgrounds.");
      return;
   }

   std::reverse(free.begin(), free.end());
   std::vector<std::string> labels;

   for (int bg : free)
   {
      labels.push_back(bg == 0 ? "BG0 (shared with text windows)" : message("BG", bg));
   }

   dialogs::ask_choice(*Window(), "Add layer", "Background for the new layer", labels, [this, free](int choice)
   {
      if (session_ != nullptr && choice >= 0)
      {
         session_->add_layer(free[static_cast<size_t>(choice)]);
      }
   });
}

void MapSidePane::remove_layer()
{
   std::optional<int> index = session_->layer();

   if (!index || !map_layers::is_used(*session_->map(), *index))
   {
      session_->remove_layer();
      return;
   }

   std::string label = map_layers::label(*session_->layers()[static_cast<size_t>(*index)]);
   dialogs::confirm(*Window(), "Remove layer",
                    message("Remove ", label, " and the metatiles painted on it? Undo brings it back."), "Remove",
                    [this]
   {
      if (session_ != nullptr)
      {
         session_->remove_layer();
      }
   });
}

void MapSidePane::choose_tilesets()
{
   std::vector<std::string> offered = session_->world().tileset_names();

   if (offered.empty())
   {
      dialogs::tell("Tilesets", "This world has no tilesets yet.");
      return;
   }

   dialogs::ask_names(*Window(), "Tilesets", message("Tilesets ", *session_->map_name(), " draws from:"), offered,
                      session_->world().tilesets_of(*session_->map()), [this](const std::vector<std::string>& chosen)
   {
      if (session_ != nullptr)
      {
         session_->set_tilesets(chosen);
      }
   });
}

void MapSidePane::choose_backdrop()
{
   dialogs::ask_color(*Window(), "Backdrop color", map_scene::backdrop_of(*session_->map()), [this](Rgb color)
   {
      if (session_ != nullptr)
      {
         session_->set_backdrop(color.text());
      }
   });
}

void MapSidePane::set_typed_value()
{
   const char* text = field_number_->Text();
   const char* end = text + std::strlen(text);
   int64_t value = 0;
   auto [stopped, problem] = std::from_chars(text, end, value);

   if (problem == std::errc() && stopped == end)
   {
      session_->select_value(value);
   }

   // Anything else, or a number past the limit, shows the value that counts again.
   fill_field();
}

} // namespace jasper::app
