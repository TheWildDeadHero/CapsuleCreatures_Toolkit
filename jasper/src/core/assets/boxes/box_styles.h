/// @file
/// The edits of an asset manifest's text box styles. Every change belongs inside the document's edit().
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::box_styles
{

/// A style of an older editor that became an asset.
struct Moved
{
   std::string name;                     ///< Its name there.
   std::string key;                      ///< Its key now.
   std::vector<std::string> dropped;     ///< The settings the engine does not have.
};

/// The style with a key, or a refusal.
const json::Object& get(const json::Object& manifest, const std::string& key);
json::Object& edit(Document& manifest, const std::string& key);

/// Adds a style: a new one, or a copy of another.
/// @param font  its font, or nothing
/// @param like  the style to copy, or nothing
/// @return its whole key
std::string add(Document& manifest, const std::string& key, const std::optional<std::string>& font = {},
                const std::optional<std::string>& like = {});

/// The key with its kind in front; an empty one is refused.
std::string full_key(const std::string& key);

void remove(Document& manifest, const std::string& key);
void rename(Document& manifest, const std::string& key, const std::string& name);

/// Sets a style's font; an empty name takes it out.
void set_font(Document& manifest, const std::string& key, const std::string& font);

/// Sets a number or a word of the window or the frame; null leaves it out.
void set_value(Document& manifest, const std::string& key, const std::string& group, const std::string& name,
               const json::Value& value);

/// A palette's colors, or nothing.
using Colors = std::optional<std::vector<std::string>>;

/// Sets the colors the game loads for the window; nothing leaves them to the game.
void set_palette(Document& manifest, const std::string& key, const Colors& colors);

/// Sets the frame's own colors; nothing takes the window's.
void set_frame_palette(Document& manifest, const std::string& key, const Colors& colors);

/// Sets the frame's picture; nothing takes it out.
void set_frame_image(Document& manifest, const std::string& key, const std::optional<std::string>& path);

/// Sets the window's arrow picture ("image", "height", "steps", "delay"); null takes it out.
void set_arrow(Document& manifest, const std::string& key, const json::Object* arrow);

/// Sets the font a text's Font control picks; an empty name takes it out.
void set_control_font(Document& manifest, const std::string& key, int number, const std::string& font);

/// Sets the colors the preview shows for what the game loads.
void set_preview_colors(Document& manifest, const std::string& key, const std::vector<std::string>& colors);

/// Sets the entries of a drawn frame's two lines.
void set_frame_entries(Document& manifest, const std::string& key, const std::vector<int>& entries);

/// The styles an older editor kept beside the assets.
std::vector<const json::Object*> old_styles(const json::Object& manifest);

/// Makes assets of them.
std::vector<Moved> move_old_styles(Document& manifest);

/// The box of a text table that fits a style.
struct TableBox
{
   int width;   ///< Pixels of its lines.
   int lines;
};

TableBox table_box(const json::Object& style);

/// Gives a text table the box that fits a style, inside the table's edit().
void fit_table(Document& table, const json::Object& style);

} // namespace jasper::box_styles
