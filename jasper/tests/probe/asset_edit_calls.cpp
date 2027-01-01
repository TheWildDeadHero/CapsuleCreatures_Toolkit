/// @file
/// The edits of the Assets page: assets, sprites, direction grids, tables, credits, fonts and previews.
#include <algorithm>

#include "assets/asset_checks.h"
#include "assets/asset_list.h"
#include "assets/fonts/font_edits.h"
#include "assets/images/image_fit.h"
#include "assets/sprites/grid_edits.h"
#include "assets/sprites/grid_sprite.h"
#include "assets/sprites/sprite_edits.h"
#include "assets/sprites/sprite_picture.h"
#include "assets/tables/asset_tables.h"
#include "assets/tables/box_screens.h"
#include "assets/tables/text_fit.h"
#include "assets/tables/text_markup.h"
#include "assets/tables/text_tables.h"
#include "assets/texts/credits_text.h"
#include "assets/texts/game_writing.h"
#include "assets/texts/page_text.h"
#include "assets/texts/screen_picture.h"
#include "assets/texts/text_picture.h"
#include "calls.h"
#include "compilers/assets/direction_grid.h"
#include "compilers/png_file.h"
#include "edit_run.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "project/code_page_edits.h"

namespace jasper::probe
{

namespace
{

PixelImage picture(const Document& manifest, const std::string& path)
{
   return png::read(manifest.path().parent_path() / path);
}

/// Runs a change that gives nothing.
template <typename Change>
json::Value nothing(const Change& change)
{
   change();
   return nullptr;
}

json::Value count(size_t number)
{
   return static_cast<int64_t>(number);
}

json::Value look(Document& manifest, const Arguments& given)
{
   std::string key = given.text(0);
   const json::Object& sprite = asset_list::get(manifest.data(), key);
   std::vector<SpriteStep> steps = sprite_steps::steps(sprite, given.place(1).value_or(0));
   AssetRules rules = AssetRules::of(given.engine());
   AssetReport report = asset_checks::compile(manifest, sprite, rules);
   json::Array shown;
   json::Array timeline;
   json::Array frames;

   for (const SpriteStep& step : steps)
   {
      shown.add(json::Array{step.frame, step.duration, step.flips});
   }

   for (const SpriteStep& step : sprite_steps::timeline(steps))
   {
      timeline.add(step.frame);
   }

   for (size_t i = 0; report.sprite() != nullptr && i < report.sprite()->frames; i++)
   {
      frames.add(digest(sprite_picture::frame_image(*report.sprite(), i)));
   }

   int64_t total = sprite_steps::total_duration(steps);
   return json::Array{shown, timeline, total, sprite_steps::tiles_used(sprite), rules.tiles_per_slot,
                      sprite_steps::frames_to_ms(total), frames};
}

json::Value grid_look(Document& manifest, const Arguments& given)
{
   std::string key = given.text(0);
   const json::Object& grid = asset_list::get(manifest.data(), key);
   auto [cells, error] = grid_sprite::cell_frames(manifest, key);
   AssetReport report = asset_checks::compile(manifest, grid, AssetRules::of(given.engine()));
   const CompiledSprite* compiled = report.sprite();
   json::Array walks;
   json::Array frames;

   for (size_t i = 0; compiled != nullptr && i < grid_sprite::animations(grid).size(); i++)
   {
      for (const std::string& direction : direction_grid::kDirections)
      {
         std::optional<size_t> index = grid_sprite::compiled_index(grid, i, direction);

         if (!index)
         {
            walks.add(nullptr);
            continue;
         }

         json::Array walk;

         for (grid_sprite::Shown shown : grid_sprite::timeline(*compiled, *index))
         {
            walk.add(json::Array{shown.frame, shown.flips});
         }

         walks.add(walk);
      }
   }

   for (size_t i = 0; cells != nullptr && i < cells->frames; i++)
   {
      frames.add(digest(sprite_picture::frame_image(*cells, i, i % 2 != 0 ? sprite_picture::kFlipHorizontal : 0)));
   }

   return json::Array{grid_sprite::is_grid(grid), count(grid_sprite::columns(grid)),
                      json::Array::of(grid_sprite::rows(grid)), text_or_null(error),
                      compiled != nullptr && compiled->grid ? count(compiled->grid->saved) : json::Value(), walks,
                      frames};
}

json::Value reports(const Document& manifest, const Arguments& given)
{
   AssetReports found = asset_checks::compile_all(manifest, AssetRules::of(given.engine()));
   json::Object errors;

   for (const auto& [key, report] : found.reports)
   {
      errors.set(key, text_or_null(report.error));
   }

   return json::Array{json::Array::of(found.problems), errors};
}

json::Value tables(const Document& manifest)
{
   asset_tables::OpenTables open;
   std::vector<std::filesystem::path> order;
   json::Array shown;
   json::Array fonts;
   json::Object missing;

   for (const asset_tables::TableFile& table : asset_tables::table_set(manifest))
   {
      shown.add(json::Array{table.label, table.language, table.owner.filename().string(), table.is_listed});

      if (!open.contains(table.path))
      {
         open.emplace(table.path, Document::open(table.path, asset_expansion::kTableSchema));
         order.push_back(table.path);
      }
   }

   for (const asset_tables::FontFile& font : asset_tables::fonts(manifest))
   {
      fonts.add(font.label);
   }

   asset_tables::KeyMatrix matrix = asset_tables::key_matrix(open, order);

   for (const auto& [language, keys] : asset_tables::missing_translations(matrix, open))
   {
      missing.set(language, json::Array::of(keys));
   }

   std::string language = asset_tables::build_language(manifest);
   return json::Array{shown, json::Array::of(asset_tables::languages(manifest)),
                      text_or_null(asset_tables::language_problem(manifest)),
                      language.empty() ? json::Value() : json::Value(language), fonts, missing,
                      json::Array::of(asset_tables::fallback_keys(matrix, "de", "en"))};
}

json::Array credits_list(const std::vector<credits_text::Page>& pages)
{
   json::Array list;

   for (const credits_text::Page& page : pages)
   {
      list.add(json::Array{page.heading, page.names});
   }

   return list;
}

std::vector<credits_text::Page> credits(const json::Value& list)
{
   std::vector<credits_text::Page> pages;

   for (const json::Value& page : *list.array())
   {
      pages.push_back({*(*page.array())[0].text(), *(*page.array())[1].text()});
   }

   return pages;
}

GridEdits grids(Document& manifest, const Arguments& given)
{
   return GridEdits(manifest, AssetRules::of(given.engine()));
}

GridEdits::Fields fields_of(const json::Value& given)
{
   return {given.object()->begin(), given.object()->end()};
}

/// A grid animation as the page makes it from its settings.
json::Value add_grid_animation(Document& d, const Arguments& a)
{
   return count(grids(d, a).add_animation(a.text(0), *a[1].object()));
}

enum At : size_t
{
   kA,
   kB,
   kC,
   kD,
   kE,
   kF,
};

SpriteSize size_at(const Arguments& a, size_t index)
{
   return {a.number(index), a.number(index + 1)};
}

const Operations& asset_operations()
{
   namespace list = asset_list;
   namespace sprites = sprite_edits;
   static const Operations kOperations = {
      {"add", [](auto& d, auto& a) { return nothing([&] { list::add(d, *a[kA].object(), a.place(kB)); }); }},
      {"remove", [](auto& d, auto& a) { return nothing([&] { list::remove(d, a.text(kA)); }); }},
      {"rename", [](auto& d, auto& a) { return nothing([&] { list::rename(d, a.text(kA), a.text(kB)); }); }},
      {"reports", [](auto& d, auto& a) { return reports(d, a); }},
      {"new_sprite", [](auto& d, auto& a)
      {
         return nothing([&] { sprites::create(d, a.text(kA), size_at(a, kB), a.place(kD)); });
      }},
      {"add_images", [](auto& d, auto& a)
      {
         std::vector<PixelImage> images;
         std::ranges::transform(a.texts(kB), std::back_inserter(images),
                                [&](const std::string& path) { return picture(d, path); });
         sprites::Adding adding = {*a.place(kC), a.place(kD), a.number(kE), a.texts(kF)};
         return number_list(sprites::add_images(d, a.text(kA), images, adding));
      }},
      {"replace_image", [](auto& d, auto& a)
      {
         return nothing([&]
         {
            sprites::replace_image(d, a.text(kA), *a.place(kB), picture(d, a.text(kC)), a.name(kD).value_or(""));
         });
      }},
      {"durations", [](auto& d, auto& a)
      {
         return nothing([&] { sprites::set_durations(d, a.text(kA), a.places(kB), a.number(kC), *a.place(kD)); });
      }},
      {"flips", [](auto& d, auto& a)
      {
         return nothing([&] { sprites::set_flips(d, a.text(kA), a.places(kB), a.number(kC), *a.place(kD)); });
      }},
      {"duplicate", [](auto& d, auto& a)
      {
         return number_list(sprites::duplicate_steps(d, a.text(kA), a.places(kB), *a.place(kC)));
      }},
      {"remove_steps", [](auto& d, auto& a)
      {
         return nothing([&] { sprites::remove_steps(d, a.text(kA), a.places(kB), *a.place(kC)); });
      }},
      {"move_steps", [](auto& d, auto& a)
      {
         return number_list(sprites::move_steps(d, a.text(kA), a.places(kB), a.number(kC), *a.place(kD)));
      }},
      {"loop",
       [](auto& d, auto& a) { return nothing([&] { sprites::set_loop(d, a.text(kA), a.flag(kB), *a.place(kC)); }); }},
      {"add_animation", [](auto& d, auto& a) { return count(sprites::add_animation(d, a.text(kA), a.place(kB))); }},
      {"remove_animation", [](auto& d, auto& a)
      {
         return nothing([&] { sprites::remove_animation(d, a.text(kA), *a.place(kB)); });
      }},
      {"stream", [](auto& d, auto& a) { return nothing([&] { sprites::set_stream(d, a.text(kA), a.flag(kB)); }); }},
      {"step_table", [](auto& d, auto& a)
      {
         std::optional<std::vector<int>> table;

         if (!a[kB].is_null())
         {
            table = a.numbers(kB);
         }

         return nothing([&] { sprites::set_step_table(d, a.text(kA), table); });
      }},
      {"sheet", [](auto& d, auto& a)
      {
         return number_list(sprites::add_sheet_frames(d, a.text(kA), d.path().parent_path() / a.text(kB),
                                                      *a.place(kC), a.number(kD)));
      }},
      {"resize", [](auto& d, auto& a) { return nothing([&] { sprites::resize(d, a.text(kA), size_at(a, kB)); }); }},
      {"look", look},
      {"grid_new", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).create(a.text(kA), size_at(a, kB), a.texts(kD), a.flag(kE)); });
      }},
      {"grid_mirror",
       [](auto& d, auto& a) { return count(grids(d, a).set_right_mirrors_left(a.text(kA), a.flag(kB))); }},
      {"grid_rename", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).rename_row(a.text(kA), a.text(kB), a.text(kC)); });
      }},
      {"grid_add", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).add_row(a.text(kA), a.text(kB), a.name(kC)); });
      }},
      {"grid_remove",
       [](auto& d, auto& a) { return nothing([&] { grids(d, a).remove_row(a.text(kA), a.text(kB)); }); }},
      {"grid_move", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).move_row(a.text(kA), a.text(kB), a.number(kC)); });
      }},
      {"grid_add_animation", add_grid_animation},
      {"grid_set_animation", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).set_animation(a.text(kA), *a.place(kB), fields_of(a[kC])); });
      }},
      {"grid_remove_animation", [](auto& d, auto& a)
      {
         return nothing([&] { grids(d, a).remove_animation(a.text(kA), *a.place(kB)); });
      }},
      {"grid_look", grid_look},
      {"entry_add", [](auto& d, auto& a) { return json::Value(asset_tables::add_entry(d, a.text(kA), a.text(kB))); }},
      {"entry_remove", [](auto& d, auto& a)
      {
         return nothing([&] { asset_tables::remove_entry(d, a.text(kA), a.text(kB)); });
      }},
      {"entry_move", [](auto& d, auto& a)
      {
         return nothing([&] { asset_tables::move_entry(d, a.text(kA), a.text(kB), a.number(kC)); });
      }},
      {"language", [](auto& d, auto& a)
      {
         return nothing([&] { asset_tables::set_language(d, a.text(kA), a.name(kB).value_or("")); });
      }},
      {"tables", [](auto& d, auto&) { return tables(d); }},
      {"set_text", [](auto& d, auto& a) { return nothing([&] { page_text::set_text(d, a.text(kA), a.text(kB)); }); }},
      {"credits", [](auto& d, auto& a)
      {
         return nothing([&] { credits_text::set_pages(d, credits(a[kA]), a.text(kB)); });
      }},
      {"credits_read",
       [](auto& d, auto& a) { return json::Value(credits_list(credits_text::pages_of(d, a.text(kA)))); }},
   };
   return kOperations;
}

json::Value font_look(const Document& font, const CodePage& page)
{
   json::Array glyphs;

   for (const font_edits::Glyph& glyph : font_edits::glyphs(font, page))
   {
      glyphs.add(json::Array{glyph.key, glyph.code ? json::Value(*glyph.code) : json::Value(), glyph.width,
                             json::Array::of(glyph.rows)});
   }

   return json::Array{glyphs, json::Array::of(font_edits::missing_characters(font, page)),
                      font_edits::drawn_rows(font), text_or_null(font_edits::problem(font, page))};
}

const Operations& font_operations()
{
   namespace fonts = font_edits;
   static const Operations kOperations = {
      {"width", [](auto& d, auto& a) { return nothing([&] { fonts::set_width(d, a.text(kA), a.number(kB)); }); }},
      {"pixel", [](auto& d, auto& a)
      {
         return nothing([&] { fonts::set_pixel(d, a.text(kA), a.number(kB), a.number(kC), a.number(kD)); });
      }},
      {"rows", [](auto& d, auto& a) { return nothing([&] { fonts::set_rows(d, a.text(kA), a.texts(kB)); }); }},
      {"add", [](auto& d, auto& a)
      {
         std::optional<int> width;

         if (a.amount(kB))
         {
            width = a.number(kB);
         }

         return nothing([&] { fonts::add_glyph(d, a.text(kA), width); });
      }},
      {"remove", [](auto& d, auto& a) { return nothing([&] { fonts::remove_glyph(d, a.text(kA)); }); }},
      {"metric", [](auto& d, auto& a) { return nothing([&] { fonts::set_metric(d, a.text(kA), a.number(kB)); }); }},
      {"cell", [](auto& d, auto& a) { return nothing([&] { fonts::set_cell(d, a.number(kA), a.number(kB)); }); }},
      {"look", [](auto& d, auto& a) { return font_look(d, engine_folder::default_page(a.engine())); }},
      {"draw", [](auto& d, auto& a)
      {
         const text_picture::StandIns kWords = {{1, {'A', 'B'}}};
         CompiledFont font = fonts::compile(d, engine_folder::default_page(a.engine()));
         return json::Value(digest(text_picture::render(font, a.numbers(kA), TextPens::preview(), a.number(kB),
                                                        kWords)));
      }},
   };
   return kOperations;
}

json::Array shown_fit(const TextFit& fit)
{
   json::Array lines;

   for (const LineFit& line : fit.lines)
   {
      lines.add(json::Array{count(line.number), line.width, line.box, line.is_open, line.text});
   }

   return {fit.key, text_or_null(fit.error), number_list(fit.codes), lines, fit.box_width,
           fit.font ? json::Value(fit.font->string()) : json::Value()};
}

/// A text's fit, and the whole table's with the game's own writing.
json::Value read_fit(const Document& table, const Arguments& given)
{
   GameWriting writing = GameWriting::of_file(table.path(), given.engine());
   TableFit all = TableFit::of(writing, table);
   json::Array problems;
   std::ranges::for_each(all.problems, [&](const TextFit& fit) { problems.add(shown_fit(fit)); });
   return json::Array{shown_fit(TextFit::of(writing, table, text_tables::row(table, given.text(0)))),
                      json::Array{count(all.texts), count(all.over), count(all.open), problems}};
}

const Operations& table_operations()
{
   namespace tables = text_tables;
   static const Operations kOperations = {
      {"set_text", [](auto& d, auto& a) { return nothing([&] { tables::set_text(d, a.text(kA), a.text(kB)); }); }},
      {"set_wrap", [](auto& d, auto& a) { return nothing([&] { tables::set_wrap(d, a.text(kA), a.text(kB)); }); }},
      {"set_font", [](auto& d, auto& a) { return nothing([&] { tables::set_font(d, a.text(kA), a.name(kB)); }); }},
      {"add", [](auto& d, auto& a) { return nothing([&] { tables::add(d, a.text(kA), a.texts(kB)); }); }},
      {"remove", [](auto& d, auto& a) { return nothing([&] { tables::remove(d, a.text(kA)); }); }},
      {"rename", [](auto& d, auto& a)
      {
         return nothing([&] { tables::rename(d, a.text(kA), a.text(kB), a.texts(kC)); });
      }},
      {"set_box", [](auto& d, auto& a)
      {
         return nothing([&] { tables::set_box(d, a.name(kA), a.amount(kB), a.amount(kC)); });
      }},
      {"set_language", [](auto& d, auto& a)
      {
         return nothing([&] { tables::set_language(d, a.name(kA).value_or("")); });
      }},
      {"fit", read_fit},
      {"rows", [](auto& d, auto&)
      {
         json::Array rows;

         for (const tables::Row& row : tables::rows(d))
         {
            rows.add(json::Array{row.key, row.text, row.wrap, text_or_null(row.font), row.is_explicit});
         }

         return json::Value(rows);
      }},
   };
   return kOperations;
}

} // namespace

json::Value edit_assets(const json::Object& request)
{
   return run_edits(request, asset_operations());
}

json::Value edit_font(const json::Object& request)
{
   return run_edits(request, font_operations());
}

json::Value edit_text_table(const json::Object& request)
{
   return run_edits(request, table_operations());
}

json::Value name_markup(const json::Object& request)
{
   std::filesystem::path engine = *request.text("engine");
   TextNames names(GameWriting::of_file(*request.text("path"), engine), engine);
   json::Array controls;

   for (const MarkupControl& control : names.controls())
   {
      controls.add(json::Array{control.name, control.code, number_list(control.widths), control.description,
                               control.markup()});
   }

   return json::Array{controls, json::Array::of(names.names())};
}

json::Value draw_box_screens(const json::Object& request)
{
   GameWriting writing = GameWriting::of_file(*request.text("path"), *request.text("engine"));
   std::shared_ptr<const CompiledFont> font = writing.font(*request.text("font"));
   auto lines = static_cast<int>(request.integer("lines", 1));
   auto width = static_cast<int>(request.integer("width", 0));
   json::Array screens;

   for (const CodePage::Codes& screen : box_screens::of(writing.encode(*request.text("text"), "text"), lines,
                                                        writing.stand_ins()))
   {
      screens.add(digest(box_screens::draw(*font, screen, width, lines)));
   }

   return screens;
}

json::Value fit_image(const json::Object& request)
{
   const std::map<std::string, image_fit::Mode> kModes = {
      {"center", image_fit::Mode::Center}, {"nearest", image_fit::Mode::Nearest}, {"smooth", image_fit::Mode::Smooth}};
   const std::map<std::string, image_fit::Transparency> kTransparencies = {
      {"alpha", image_fit::Transparency::Alpha}, {"corner", image_fit::Transparency::Corner},
      {"color", image_fit::Transparency::Color}};
   const json::Array& size = *request.array("size");
   return digest(image_fit::prepare(png::read(*request.text("path")), static_cast<int>(*size[0].integer()),
                                    static_cast<int>(*size[1].integer()), kModes.at(*request.text("mode")),
                                    kTransparencies.at(*request.text("transparency")),
                                    Rgb::parse(request.get("color"))));
}

json::Value find_writing(const json::Object& request)
{
   GameWriting writing = GameWriting::of_file(*request.text("path"), *request.text("engine"));
   json::Object stand_ins;

   for (const auto& [argument, codes] : writing.stand_ins())
   {
      stand_ins.set(std::to_string(argument), number_list(codes));
   }

   return json::Object{{"page", writing.page().id()},
                       {"scripts", writing.scripts() ? json::Value(writing.scripts()->string()) : json::Value()},
                       {"placeholders", stand_ins}};
}

json::Value preview_text(const json::Object& request)
{
   namespace screen = screen_picture;
   constexpr int kCenter = 15;
   constexpr int kMiddle = 8;
   constexpr int kRight = 28;
   std::filesystem::path engine = *request.text("engine");
   std::string text = *request.text("text");
   const json::Array& fits = *request.array("fits");
   PageFont font = {read_writing(request).page, {}};
   font.glyphs = code_page_edits::font({engine / code_page_edits::kEngineFont}).cells(*font.page);
   std::vector<credits_text::Page> pages = credits_text::parse(text);
   std::vector<std::string> problems = page_text::check(*font.page, text, static_cast<size_t>(*fits[0].integer()),
                                                        static_cast<size_t>(*fits[1].integer()));
   return json::Array{digest(screen::credits_page(font, text, *request.text("more"))),
                      digest(screen::text_box(font, text)), digest(screen::text_layer(font, text, 1, 1)),
                      digest(screen::text_layer(font, text, kCenter, kMiddle, screen::Align::Center)),
                      digest(screen::text_layer(font, text, kRight, 2, screen::Align::Right)),
                      json::Array::of(problems), credits_list(pages), credits_text::format(pages)};
}

} // namespace jasper::probe
