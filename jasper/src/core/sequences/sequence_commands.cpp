/// @file
/// See sequence_compiler.h. Here a manifest's command becomes the engine's.
#include <algorithm>
#include <cmath>
#include <map>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "sequences/sequence_compiler.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;
using sequence_format::Operation;

/// Writes one command. Every function returns the engine's commands for it, usually one.
class SequenceCompiler::Writer
{
public:
   using Write = Commands (Writer::*)() const;

   Writer(SequenceCompiler& compiler, const std::string& name, const json::Object& command, const std::string& where)
      : compiler_(compiler), name_(name), command_(command), where_(where)
   {
   }

   /// The function of each command of a manifest.
   static const std::map<std::string, Write>& writes()
   {
      static const std::map<std::string, Write> kWrites = {
         {"end", &Writer::end},
         {"wait", &Writer::wait},
         {"wait_for", &Writer::wait_for},
         {"fade", &Writer::fade},
         {"video_mode", &Writer::video_mode},
         {"bg_load", &Writer::bg_load},
         {"bg_show", &Writer::bg_show},
         {"bg_hide", &Writer::bg_show},
         {"bg_pos", &Writer::bg_pos},
         {"bg_scroll", &Writer::bg_scroll},
         {"blend", &Writer::blend},
         {"blend_ramp", &Writer::blend_ramp},
         {"spr_load", &Writer::spr_load},
         {"spr_show", &Writer::spr_show},
         {"spr_hide", &Writer::spr_show},
         {"spr_pos", &Writer::spr_pos},
         {"spr_move", &Writer::spr_move},
         {"spr_anim", &Writer::spr_anim},
         {"spr_affine", &Writer::spr_affine},
         {"spr_obj_window", &Writer::spr_switch},
         {"spr_blend", &Writer::spr_switch},
         {"emitter", &Writer::effect},
         {"pal_anim", &Writer::effect},
         {"scanline", &Writer::effect},
         {"pal_fade", &Writer::pal_fade},
         {"window", &Writer::window},
         {"window_move", &Writer::window},
         {"text_box", &Writer::text_box},
         {"text_style", &Writer::text_style},
         {"text", &Writer::text},
         {"text_clear", &Writer::text_clear},
         {"map_show", &Writer::map_show},
         {"map_hide", &Writer::map_hide},
         {"map_camera", &Writer::map_camera},
         {"map_scroll", &Writer::map_scroll},
         {"song", &Writer::song},
         {"song_stop", &Writer::song_stop},
         {"song_fade", &Writer::song_fade},
         {"sfx", &Writer::sfx},
         {"jump", &Writer::jump},
         {"if", &Writer::branch},
         {"repeat", &Writer::repeat},
         {"for_each", &Writer::for_each},
         {"goto", &Writer::go_to},
      };
      return kWrites;
   }

private:
   // -- arguments -----------------------------------------------------------------------------------------------------

   int64_t bits(const char* key, int count, const json::Value& missing) const
   {
      return sequence_values::unsigned_number(command_.get(key, missing), count, where_, key);
   }

   int64_t word(const char* key, const json::Value& missing = nullptr) const
   {
      return bits(key, sequence_format::kWordBits, missing);
   }

   int64_t byte(const char* key, const json::Value& missing = nullptr) const
   {
      return bits(key, sequence_format::kByteBits, missing);
   }

   int64_t signed_word(const char* key) const
   {
      return sequence_values::signed_word(command_.get(key, 0), where_);
   }

   int64_t fixed(const char* key) const
   {
      return sequence_values::fixed(command_.get(key, 0), where_);
   }

   int64_t asset() const
   {
      return sequence_values::asset(command_.get("asset"), where_);
   }

   int64_t background() const
   {
      return bits("bg", sequence_format::kBgBits, nullptr);
   }

   bool is_on(const char* key) const
   {
      return command_.get(key, true).is_truthy();
   }

   /// Bytes in one number, the first lowest.
   int64_t bytes(std::initializer_list<const char*> keys, const json::Value& missing = nullptr) const
   {
      int64_t packed = 0;
      int shift = 0;

      for (const char* key : keys)
      {
         packed |= byte(key, missing) << shift;
         shift += sequence_format::kByteBits;
      }

      return packed;
   }

   /// The two weights of a blend in one number.
   int64_t weights(const json::Value& missing) const
   {
      int64_t source = bits("src", sequence_format::kWeightBits, missing);
      int64_t target = bits("tgt", sequence_format::kWeightBits, missing);

      if (source > sequence_format::kMaxWeight || target > sequence_format::kMaxWeight)
      {
         refuse(where_, ": blend weights are 0..", sequence_format::kMaxWeight);
      }

      return source | target << sequence_format::kByteBits;
   }

   /// A choice's place in a list.
   int choice(const char* key, const json::Value& missing, const sequence_format::Words& words,
              const std::string& problem) const
   {
      int place = manifests::place_in(words, command_.get(key, missing));

      if (place < 0)
      {
         refuse(where_, ": ", problem, " must be one of ", json::repr(json::Array::of(words)));
      }

      return place;
   }

   int64_t slot(bool is_affine = false) const
   {
      int64_t slot = byte("slot");
      int limit = is_affine ? Limits::kAffineSprites : Limits::kSprites;

      if (slot >= limit)
      {
         refuse(where_, ": sprite slot ", slot, " >= ", limit,
                is_affine ? " (affine ramps use the first slots)" : "");
      }

      return slot;
   }

   /// A number in turns or steps rounded to a word, or nothing when it does not fit one.
   static std::optional<int64_t> rounded(double number)
   {
      double nearest = std::nearbyint(number);
      bool fits = nearest >= 0 && nearest <= sequence_format::kWordMask;
      return fits ? std::optional(static_cast<int64_t>(nearest)) : std::nullopt;
   }

   // -- the screen ----------------------------------------------------------------------------------------------------

   Commands end() const
   {
      return {{Operation::End}};
   }

   Commands wait() const
   {
      return {{Operation::Wait, 0, word("frames")}};
   }

   Commands wait_for() const
   {
      const sequence_format::Words& waits = sequence_format::waits();
      int what = choice("what", nullptr, waits, "wait_for 'what'");
      const std::string& name = waits[static_cast<size_t>(what)];
      int64_t value = 0;

      if (name == "sprite")
      {
         value = slot();
      }
      else if (name == "input")
      {
         value = sequence_values::keys(command_.get("keys"), where_);

         if (value == 0)
         {
            refuse(where_, ": wait_for input needs keys");
         }
      }
      else if (name == "song_frame")
      {
         value = word("frame");
      }
      else if (name == "cond")
      {
         value = compiler_.condition(command_.get("cond"), where_);
      }

      return {{Operation::WaitFor, what, value}};
   }

   Commands fade() const
   {
      const json::Value& direction = command_.get("dir");
      json::Value color = command_.get("color", "black");
      bool is_known = (direction.is("in") || direction.is("out")) && (color.is("black") || color.is("white"));

      if (!is_known)
      {
         refuse(where_, ": fade needs dir in|out and color black|white");
      }

      int flags = (direction.is("in") ? sequence_format::kFadeIn : 0) |
                  (color.is("white") ? sequence_format::kFadeWhite : 0);
      return {{Operation::Fade, flags, word("frames", 0)}};
   }

   Commands video_mode() const
   {
      const json::Value& given = command_.get("mode");
      std::optional<double> mode;

      if (given.text() == nullptr)
      {
         try
         {
            mode = sequence_values::number(given, where_);
         }
         catch (const ManifestError&)
         {
            // Refused below, with the words of this command.
         }
      }

      if (!mode || *mode != std::trunc(*mode) || *mode < 0 || *mode > sequence_format::kLastVideoMode)
      {
         refuse(where_, ": video mode must be 0, 1 or 2 (C-01d)");
      }

      return {{Operation::VideoMode, static_cast<int64_t>(*mode)}};
   }

   Commands bg_load() const
   {
      return {{Operation::BgLoad, background(), 0, asset()}};
   }

   Commands bg_show() const
   {
      return {{Operation::BgShow, background(), name_ == "bg_show" ? 1 : 0}};
   }

   Commands bg_pos() const
   {
      return {{Operation::BgPos, background(), signed_word("x"), signed_word("y")}};
   }

   Commands bg_scroll() const
   {
      return {{Operation::BgScroll, background(), fixed("vx"), fixed("vy")}};
   }

   Commands blend() const
   {
      int mode = choice("mode", nullptr, sequence_format::blend_modes(), "blend mode");
      int64_t packed = weights(0);
      int64_t sources = sequence_values::layers(command_.get("src_layers"), where_);
      int64_t targets = sequence_values::layers(command_.get("tgt_layers"), where_);
      return {{Operation::Blend, mode, packed, sources | targets << sequence_format::kByteBits}};
   }

   Commands blend_ramp() const
   {
      return {{Operation::BlendRamp, 0, weights(nullptr), word("frames")}};
   }

   // -- sprites -------------------------------------------------------------------------------------------------------

   Commands spr_load() const
   {
      return {{Operation::SprLoad, slot(), 0, asset()}};
   }

   Commands spr_show() const
   {
      return {{Operation::SprShow, slot(), name_ == "spr_show" ? 1 : 0}};
   }

   Commands spr_pos() const
   {
      return {{Operation::SprPos, slot(), signed_word("x"), signed_word("y")}};
   }

   Commands spr_move() const
   {
      int64_t place = slot();
      int64_t vx = fixed("vx");
      int64_t vy = fixed("vy");
      return {{Operation::SprMove, place, vx, vy | word("frames", 0) << sequence_format::kWordBits}};
   }

   Commands spr_anim() const
   {
      return {{Operation::SprAnim, slot(), word("anim")}};
   }

   Commands spr_affine() const
   {
      int64_t place = slot(true);
      double size = sequence_values::number(command_.get("scale", 1), where_);
      std::optional<int64_t> scale = rounded(size * sequence_format::kOne);

      if (!scale)
      {
         refuse(where_, ": scale out of range");
      }

      double turns = sequence_values::number(command_.get("angle", 0), where_) / sequence_format::kTurnDegrees;
      std::optional<int64_t> angle = rounded(turns * sequence_format::kTurnUnits);

      if (!angle)
      {
         refuse(where_, ": angle must be 0 <= degrees < 360");
      }

      return {{Operation::SprAffine, place, *scale, *angle | word("frames", 0) << sequence_format::kWordBits}};
   }

   Commands spr_switch() const
   {
      Operation operation = name_ == "spr_blend" ? Operation::SprBlend : Operation::SprObjWindow;
      return {{operation, slot(), is_on("on") ? 1 : 0}};
   }

   // -- effects -------------------------------------------------------------------------------------------------------

   Commands effect() const
   {
      bool is_scanline = name_ == "scanline";
      Operation operation = is_scanline ? Operation::Scanline
                                        : name_ == "emitter" ? Operation::Emitter : Operation::PalAnim;

      if (is_on("on") && !command_.contains("asset"))
      {
         refuse(where_, ": ", name_, " start needs an asset");
      }

      int64_t first = is_scanline ? background() : byte("slot");
      return {{operation, first, is_on("on") ? 1 : 0, is_on("on") ? asset() : 0}};
   }

   Commands pal_fade() const
   {
      int64_t amount = bits("amount", sequence_format::kWeightBits, nullptr);

      if (amount > sequence_format::kMaxWeight)
      {
         refuse(where_, ": amount is 0..", sequence_format::kMaxWeight, " (0 = original colors)");
      }

      int color = sequence_values::color(command_.get("color", "#000000"), where_);
      int64_t frames = word("frames", 0);
      return {{Operation::PalFadeColor, 0, color},
              {Operation::PalFade, amount, frames, sequence_values::palettes(command_.get("palettes"), where_)}};
   }

   Commands window() const
   {
      bool is_move = name_ == "window_move";
      int64_t window = bits("win", 1, nullptr);
      int64_t value = is_move ? word("frames") : word("flags", 0);
      return {{is_move ? Operation::WindowMove : Operation::Window, window, value, bytes({"x0", "y0", "x1", "y1"})}};
   }

   // -- texts ---------------------------------------------------------------------------------------------------------

   Commands text_box() const
   {
      if (!is_on("open"))
      {
         return {{Operation::TextBox}};
      }

      return {{Operation::TextBox, 1, 0, bytes({"x", "y", "w", "h"})}};
   }

   Commands text_style() const
   {
      return {{Operation::TextStyle, byte("style")}};
   }

   Commands text() const
   {
      const sequence_format::Words& targets = sequence_format::text_targets();
      const sequence_format::Words& alignments = sequence_format::alignments();
      int target = manifests::place_in(targets, command_.get("target", "box"));
      int alignment = manifests::place_in(alignments, command_.get("align", "left"));

      if (target < 0 || alignment < 0)
      {
         refuse(where_, ": text target must be ", json::repr(json::Array::of(targets)), ", align ",
                json::repr(json::Array::of(alignments)));
      }

      if (targets[static_cast<size_t>(target)] == sequence_format::kSmallTextTarget)
      {
         check_small_font();
      }

      int style = target | alignment << sequence_format::kAlignShift |
                  (command_.get("typed").is_truthy() ? 1 : 0) << sequence_format::kTypedShift;
      return {{Operation::Text, style, bytes({"x", "y"}, 0), asset()}};
   }

   /// Refuses a small text of a game whose font does not fit there.
   void check_small_font() const
   {
      const CodePage* page = compiler_.page_;
      int glyphs = page != nullptr ? page->font_span().second : 0;

      if (glyphs > text_format::kSmallFontGlyphs)
      {
         refuse(where_, ": text on bg3 needs a font of at most ", text_format::kSmallFontGlyphs,
                " glyphs; code page ", json::repr(page->id()), " has ", glyphs, " (use bg0-bg2 or the box)");
      }
   }

   Commands text_clear() const
   {
      int target = choice("target", "box", sequence_format::text_targets(), "text target");
      return {{Operation::TextClear, target, bytes({"row", "rows"}, 0)}};
   }

   // -- maps and sound ------------------------------------------------------------------------------------------------

   Commands map_show() const
   {
      return {{Operation::MapShow, 0, 0, asset()}};
   }

   Commands map_hide() const
   {
      return {{Operation::MapShow}};
   }

   Commands map_camera() const
   {
      return {{Operation::MapCamera, 0, signed_word("x"), signed_word("y")}};
   }

   Commands map_scroll() const
   {
      return {{Operation::MapScroll, 0, fixed("vx"), fixed("vy")}};
   }

   Commands song() const
   {
      return {{Operation::Song, 0, word("fade_in", 0), asset()}};
   }

   Commands song_stop() const
   {
      return {{Operation::Song}};
   }

   Commands song_fade() const
   {
      return {{Operation::SongFade, 0, word("frames")}};
   }

   Commands sfx() const
   {
      return {{Operation::Sfx, 0, 0, asset()}};
   }

   // -- the flow ------------------------------------------------------------------------------------------------------

   Commands jump() const
   {
      return {{Operation::Jump}};
   }

   Commands branch() const
   {
      int condition = compiler_.condition(command_.get("cond"), where_);
      return {{Operation::Branch, condition, 0, command_.get("not").is_truthy() ? 1 : 0}};
   }

   Commands repeat() const
   {
      return {{Operation::Repeat, 0, word("count")}};
   }

   Commands for_each() const
   {
      const Names& lists = compiler_.lists_;
      const json::Value& name = command_.get("list");
      auto list = std::find(lists.begin(), lists.end(), name);

      if (list == lists.end())
      {
         refuse(where_, ": unknown list ", json::repr(name), " (declare it in 'lists')");
      }

      return {{Operation::ForEach, static_cast<int64_t>(list - lists.begin()) + 1, word("max", 0)}};
   }

   Commands go_to() const
   {
      return {{Operation::Goto, compiler_.target(command_.get("to"), where_)}};
   }

   SequenceCompiler& compiler_;
   const std::string& name_;
   const json::Object& command_;
   const std::string& where_;
};

SequenceCompiler::Commands SequenceCompiler::encoded(const std::string& name, const json::Object& command,
                                                     const std::string& where)
{
   auto write = Writer::writes().find(name);

   if (write == Writer::writes().end())
   {
      refuse(where, ": unhandled op ", name);
   }

   Writer writer(*this, name, command, where);
   return (writer.*write->second)();
}

} // namespace jasper
