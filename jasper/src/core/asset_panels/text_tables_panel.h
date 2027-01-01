/// @file
/// The text tables of the manifest: their texts with markup, how each fits its table's box, a preview in a text box
/// style, and the same texts in the other languages.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/table_languages.h"
#include "assets/tables/text_fit.h"
#include "assets/tables/text_markup.h"
#include "assets/tables/text_tables.h"

namespace jasper
{

class TextTablesPanel : public AssetPanel
{
public:
   /// @name The keys of its controls; the text's key is followed by its own
   ///@{
   static constexpr const char* kTexts = "texts";
   static constexpr const char* kText = "text:";
   ///@}

   explicit TextTablesPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   Document* own_document() override;

private:
   /// A preview: its picture, how often the text waits, and what went wrong.
   struct Preview
   {
      std::optional<PixelImage> picture = {};
      size_t waits = 1;
      std::string problem = {};
   };

   /// The place of the table shown, or the number of tables when there is none.
   size_t place() const;
   void read_table();

   /// The texts that fit the filter.
   std::vector<text_tables::Row> shown_rows() const;

   Node table_choice();
   Node text_list(const std::vector<text_tables::Row>& rows);
   Node text_view(const text_tables::Row* row);
   Node box_view();
   Node language_field();
   Node preview();
   Preview draw(const std::string& style) const;
   static Node verdict(const std::optional<TextFit>& fit);
   std::string summary();

   void edit_table(const std::string& label, const std::function<void()>& change) const;
   void insert(const std::string& text);
   void ask_new();
   void ask_rename();

   /// The keys of the other tables a build reads together with this one.
   std::vector<std::string> other_keys() const;

   std::vector<asset_tables::TableFile> tables_;
   std::filesystem::path path_;          ///< The table shown; empty: none.
   std::shared_ptr<Document> table_;     ///< Null: none, or it cannot be read.
   std::string problem_;                 ///< Why the table cannot be read.
   std::string key_;                     ///< Empty: none.
   std::string filter_;
   std::string style_;                   ///< The text box style of the preview; empty: the bare box.
   bool has_chosen_style_ = false;
   size_t wait_ = 0;
   CodeNode::Insertion insertion_ = {0, ""};
   std::shared_ptr<const TextNames> names_;
   TableFit table_fit_;
   int counted_ = -1;                    ///< The revision of the table the fit was counted for.
   std::optional<TextFit> fit_;          ///< Of the text shown.
   TableLanguages languages_;
};

} // namespace jasper
