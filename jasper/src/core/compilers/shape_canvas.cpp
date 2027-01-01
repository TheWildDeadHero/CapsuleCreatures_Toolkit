/// @file
/// See shape_canvas.h.
#include "compilers/shape_canvas.h"

#include <algorithm>
#include <climits>
#include <functional>
#include <optional>
#include <utility>
#include <vector>

#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

constexpr int kDefaultStripePeriod = 8;
constexpr int kDefaultCheckerCell = 8;
constexpr int kDefaultDotCount = 32;
constexpr size_t kMinPolygonPoints = 3;
constexpr size_t kMinPatternColors = 2;

/// Pixels looked at beyond a curved shape's radius. A radius of 0 fills exactly this box: 3 x 3 pixels.
constexpr int kBoundsMargin = 1;

/// Coordinates are doubled, so pixel centres (x + 0.5) are whole numbers.
constexpr int64_t kScale = 2;
constexpr int64_t kScaleSquared = kScale * kScale;

/// @name The random numbers of "dots": the engine's generator, so every build draws the same ones
///@{
constexpr uint32_t kRandomMultiplier = 747796405U;
constexpr uint32_t kRandomIncrement = 2891336453U;
constexpr int kRandomShift = 16;   ///< The low bits are too regular to use.
///@}

/// The shapes with the keys each takes, in the order messages list them.
const std::vector<std::pair<std::string, manifests::Keys>>& shape_keys()
{
   static const std::vector<std::pair<std::string, manifests::Keys>> keys = {
      {"rect", {"shape", "x", "y", "w", "h", "color"}},
      {"frame", {"shape", "x", "y", "w", "h", "color", "width"}},
      {"circle", {"shape", "cx", "cy", "r", "color"}},
      {"ring", {"shape", "cx", "cy", "r", "width", "color"}},
      {"ellipse", {"shape", "cx", "cy", "rx", "ry", "color"}},
      {"polygon", {"shape", "points", "color"}},
      {"vgradient", {"shape", "x", "y", "w", "h", "colors"}},
      {"hgradient", {"shape", "x", "y", "w", "h", "colors"}},
      {"stripes", {"shape", "x", "y", "w", "h", "colors", "period", "dir"}},
      {"checker", {"shape", "x", "y", "w", "h", "colors", "cell"}},
      {"dots", {"shape", "x", "y", "w", "h", "color", "count", "seed", "size"}},
   };

   return keys;
}

} // namespace

/// A shape object's fields, checked.
class ShapeCanvas::Shape
{
public:
   using Point = std::pair<int64_t, int64_t>;

   Shape(const json::Object& given, std::string shape_kind, int color_count, std::string at) :
      kind(std::move(shape_kind)), where(std::move(at)), given_(given), color_count_(color_count)
   {
   }

   bool is_vertical() const
   {
      return given_.get("dir").is("v");
   }

   int number(std::string_view key, std::optional<int> missing = std::nullopt) const
   {
      json::Value value = given_.get(key, missing ? json::Value(*missing) : json::Value());
      const int64_t* found = value.integer();

      if (found == nullptr || *found < INT_MIN || *found > INT_MAX)
      {
         throw ManifestError(message(where, ": ", kind, ".", key, " must be an integer, got ", json::repr(value)));
      }

      return static_cast<int>(*found);
   }

   uint8_t color() const
   {
      return check_color(given_.get("color"));
   }

   std::vector<uint8_t> colors() const
   {
      const json::Array* listed = given_.array("colors");

      if (listed == nullptr || listed->size() < kMinPatternColors)
      {
         throw ManifestError(message(where, ": ", kind, ".colors needs at least ", kMinPatternColors,
                                     " color indices"));
      }

      std::vector<uint8_t> found;

      for (const json::Value& value : *listed)
      {
         found.push_back(check_color(value));
      }

      return found;
   }

   std::vector<Point> points() const
   {
      const json::Array* listed = given_.array("points");

      if (listed == nullptr || listed->size() < kMinPolygonPoints)
      {
         throw ManifestError(message(where, ": polygon needs at least ", kMinPolygonPoints, " points"));
      }

      std::vector<Point> found;

      for (const json::Value& value : *listed)
      {
         const json::Array* point = value.array();

         if (point == nullptr || point->size() < kPairSize || (*point)[0].integer() == nullptr ||
             (*point)[1].integer() == nullptr)
         {
            throw ManifestError(message(where, ": polygon points are [x, y]"));
         }

         found.emplace_back(*(*point)[0].integer(), *(*point)[1].integer());
      }

      return found;
   }

   const std::string kind;
   const std::string where;

private:
   uint8_t check_color(const json::Value& value) const
   {
      const int64_t* index = value.integer();

      if (index == nullptr || *index < 0 || *index > color_count_)
      {
         throw ManifestError(message(where, ": color must be 0 (transparent) or 1-", color_count_, ", got ",
                                     json::repr(value)));
      }

      return static_cast<uint8_t>(*index);
   }

   const json::Object& given_;
   int color_count_;
};

namespace
{

/// What a rectangular shape shows at a position inside it (nothing: what was there stays).
using AreaColors = std::function<std::optional<uint8_t>(int x, int y)>;

/// A gradient's band at a position along it.
uint8_t band(const std::vector<uint8_t>& colors, int position, int length)
{
   int64_t count = static_cast<int64_t>(colors.size());
   return colors[static_cast<size_t>(std::min(count - 1, position * count / std::max(1, length)))];
}

template <typename Shape>
AreaColors area_colors(const Shape& shape, int w, int h)
{
   if (shape.kind == "rect")
   {
      return [fill = shape.color()](int, int) { return fill; };
   }

   if (shape.kind == "frame")
   {
      return [=, line = shape.color(), thick = shape.number("width", 1)](int x, int y) -> std::optional<uint8_t>
      {
         bool is_line = x < thick || x >= w - thick || y < thick || y >= h - thick;
         return is_line ? std::optional(line) : std::nullopt;
      };
   }

   std::vector<uint8_t> colors = shape.colors();

   if (shape.kind == "vgradient")
   {
      return [=](int, int y) { return band(colors, y, h); };
   }

   if (shape.kind == "hgradient")
   {
      return [=](int x, int) { return band(colors, x, w); };
   }

   if (shape.kind == "stripes")
   {
      int period = std::max(1, shape.number("period", kDefaultStripePeriod));
      bool is_vertical = shape.is_vertical();
      return [=](int x, int y)
      {
         return colors[static_cast<size_t>((is_vertical ? x : y) / period) % colors.size()];
      };
   }

   int cell = shape.number("cell", kDefaultCheckerCell);

   if (cell < 1)
   {
      throw ManifestError(message(shape.where, ": checker.cell must be 1 or more"));
   }

   return [=](int x, int y) { return colors[static_cast<size_t>(x / cell + y / cell) % colors.size()]; };
}

} // namespace

ShapeCanvas::ShapeCanvas(int w, int h, uint8_t fill) :
   image_{w, h, std::vector<uint8_t>(static_cast<size_t>(w) * static_cast<size_t>(h), fill)}
{
}

const IndexedImage& ShapeCanvas::image() const
{
   return image_;
}

void ShapeCanvas::draw(const json::Value& value, int color_count, const std::string& where)
{
   const json::Object* given = value.object();

   if (given == nullptr)
   {
      throw ManifestError(message(where, ": expected an object"));
   }

   const auto& known = shape_keys();
   auto kind = std::find_if(known.begin(), known.end(),
                            [&](const auto& entry) { return given->get("shape").is(entry.first); });

   if (kind == known.end())
   {
      std::vector<std::string> names;
      std::transform(known.begin(), known.end(), std::back_inserter(names), [](const auto& e) { return e.first; });
      throw ManifestError(message(where, ": unknown shape ", json::repr(given->get("shape")), " (known: ",
                                  join(names, ", "), ")"));
   }

   manifests::check_keys(value, kind->second, where);
   Shape shape(*given, kind->first, color_count, where);

   if (shape.kind == "circle" || shape.kind == "ring" || shape.kind == "ellipse")
   {
      draw_ellipse(shape);
   }
   else if (shape.kind == "polygon")
   {
      draw_polygon(shape);
   }
   else
   {
      draw_area(shape);
   }
}

void ShapeCanvas::put(int x, int y, uint8_t color)
{
   if (x >= 0 && x < image_.w && y >= 0 && y < image_.h)
   {
      image_.indices[static_cast<size_t>(y * image_.w + x)] = color;
   }
}

void ShapeCanvas::draw_area(const Shape& shape)
{
   int left = shape.number("x", 0);
   int top = shape.number("y", 0);
   int w = shape.number("w", image_.w);
   int h = shape.number("h", image_.h);

   if (shape.kind == "dots")
   {
      draw_dots(shape, left, top, w, h);
      return;
   }

   AreaColors color_at = area_colors(shape, w, h);

   // Pixels off the canvas are never drawn, so only the visible part is visited.
   int64_t bottom = std::min<int64_t>(int64_t{top} + h, image_.h);
   int64_t right = std::min<int64_t>(int64_t{left} + w, image_.w);

   for (int y = std::max(0, top); y < bottom; y++)
   {
      for (int x = std::max(0, left); x < right; x++)
      {
         if (std::optional<uint8_t> color = color_at(x - left, y - top))
         {
            put(x, y, *color);
         }
      }
   }
}

void ShapeCanvas::draw_dots(const Shape& shape, int left, int top, int w, int h)
{
   uint8_t color = shape.color();
   int count = shape.number("count", kDefaultDotCount);
   int size = shape.number("size", 1);
   uint32_t state = static_cast<uint32_t>(shape.number("seed", 1));

   auto random = [&](int range)
   {
      state = kRandomMultiplier * state + kRandomIncrement;
      return static_cast<int>((state >> kRandomShift) % static_cast<uint32_t>(std::max(1, range)));
   };

   for (int i = 0; i < count; i++)
   {
      int x = left + random(w);
      int y = top + random(h);

      for (int dy = 0; dy < size; dy++)
      {
         for (int dx = 0; dx < size; dx++)
         {
            put(x + dx, y + dy, color);
         }
      }
   }
}

void ShapeCanvas::draw_ellipse(const Shape& shape)
{
   bool is_round = shape.kind != "ellipse";
   int cx = shape.number("cx");
   int cy = shape.number("cy");
   int rx = shape.number(is_round ? "r" : "rx");
   int ry = shape.number(is_round ? "r" : "ry");
   int64_t rx2 = int64_t{rx} * rx;
   int64_t ry2 = int64_t{ry} * ry;

   // A ring leaves out the circle inside its width.
   int64_t hole = shape.kind == "ring" ? std::max(0, rx - shape.number("width")) : 0;
   uint8_t color = shape.color();

   for (int y = std::max(0, cy - ry - kBoundsMargin); y <= std::min(image_.h - 1, cy + ry + kBoundsMargin); y++)
   {
      for (int x = std::max(0, cx - rx - kBoundsMargin); x <= std::min(image_.w - 1, cx + rx + kBoundsMargin); x++)
      {
         int64_t dx = kScale * (x - cx) + 1;
         int64_t dy = kScale * (y - cy) + 1;

         // (dx / 2rx)^2 + (dy / 2ry)^2 <= 1, multiplied out to stay in whole numbers.
         bool is_inside = dx * dx * ry2 + dy * dy * rx2 <= kScaleSquared * rx2 * ry2;
         bool is_in_hole = hole > 0 && dx * dx + dy * dy < kScaleSquared * hole * hole;

         if (is_inside && !is_in_hole)
         {
            put(x, y, color);
         }
      }
   }
}

void ShapeCanvas::draw_polygon(const Shape& shape)
{
   std::vector<Shape::Point> points = shape.points();
   uint8_t color = shape.color();

   for (int y = 0; y < image_.h; y++)
   {
      for (int x = 0; x < image_.w; x++)
      {
         int64_t px = kScale * x + 1;
         int64_t py = kScale * y + 1;
         bool is_inside = false;
         Shape::Point previous = points.back();

         // Even-odd rule: count the edges a ray to the right of the centre crosses.
         for (const Shape::Point& point : points)
         {
            auto [ax, ay] = std::pair(kScale * point.first, kScale * point.second);
            auto [bx, by] = std::pair(kScale * previous.first, kScale * previous.second);
            previous = point;

            if ((ay > py) != (by > py) && ((px - ax) * (by - ay) < (bx - ax) * (py - ay)) == (by > ay))
            {
               is_inside = !is_inside;
            }
         }

         if (is_inside)
         {
            put(x, y, color);
         }
      }
   }
}

} // namespace jasper
