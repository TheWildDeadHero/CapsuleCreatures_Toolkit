/// @file
/// What a game's texts are written with: its code page, its placeholders and its fonts.
#pragma once

#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>

#include "assets/tables/asset_tables.h"
#include "assets/texts/screen_picture.h"
#include "assets/texts/text_picture.h"
#include "compilers/assets/asset_records.h"
#include "compilers/assets/table_text_compiler.h"

namespace jasper
{

class GameWriting
{
public:
   /// @param scripts  the scripts manifest that declares the placeholders, or nothing
   explicit GameWriting(table_texts::Writing writing, std::optional<std::filesystem::path> scripts = {});

   /// Finds the writing of the game an asset manifest, a text table or a font belongs to: the page of its project, or
   /// the only one beside it, or the engine's; the placeholders of the scripts manifest near it that names it. Throws
   /// DocumentError when a file they are in is damaged.
   static GameWriting of_file(const std::filesystem::path& file, const std::filesystem::path& engine);

   /// What the compilers need to know.
   const table_texts::Writing& settings() const;

   const CodePage& page() const;
   const std::shared_ptr<const CodePage>& shared_page() const;

   /// The placeholders, or null when the game declares none.
   const FieldText* field() const;

   const std::optional<std::filesystem::path>& scripts() const;

   /// Sets the fonts that are open: they count as they are in the editor.
   void set_open_fonts(const asset_tables::OpenTables* fonts);

   /// A compiled proportional font; throws DocumentError.
   std::shared_ptr<const CompiledFont> font(const std::filesystem::path& path) const;

   /// A text's codes, ending with the end code; throws DocumentError.
   CodePage::Codes encode(const std::string& text, const std::string& where) const;

   /// What a preview shows for each placeholder: the game's word, or the placeholder's name.
   text_picture::StandIns stand_ins() const;

private:
   table_texts::Writing writing_;
   std::optional<std::filesystem::path> scripts_;
   const asset_tables::OpenTables* open_fonts_ = nullptr;

   /// The fonts of closed files, compiled once.
   mutable std::map<std::filesystem::path, std::shared_ptr<const CompiledFont>> compiled_;
};

/// The code page and the 8 x 8 font of the game a file belongs to, or the engine's outside a game and when the game's
/// cannot be read. Without a font no letter is drawn.
PageFont page_font_of(const std::filesystem::path& file, const std::filesystem::path& engine);

} // namespace jasper
