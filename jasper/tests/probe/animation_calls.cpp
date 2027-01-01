/// @file
/// Animation scripts, affine animations and scanline effects (the engine's tools/anim_bank.py and the Python editor's
/// core/anim_*.py).
#include <algorithm>

#include "assets/animation/affine_animations.h"
#include "assets/animation/affine_picture.h"
#include "assets/animation/affine_run.h"
#include "assets/animation/anim_run.h"
#include "assets/animation/scanline_effect.h"
#include "assets/animation/scene_viewer.h"
#include "calls.h"
#include "compilers/animation/anim_assembler.h"
#include "edit_run.h"

namespace jasper::probe
{

namespace
{

constexpr const char* kHexDigits = "0123456789abcdef";
constexpr int kHexBase = 16;
constexpr size_t kByteDigits = 2;

std::string hex_of(const std::vector<uint8_t>& bytes)
{
   std::string text;

   for (uint8_t byte : bytes)
   {
      text += kHexDigits[byte / kHexBase];
      text += kHexDigits[byte % kHexBase];
   }

   return text;
}

std::vector<uint8_t> bytes_of(const std::string& hex)
{
   std::vector<uint8_t> bytes;

   for (size_t i = 0; i < hex.size(); i += kByteDigits)
   {
      bytes.push_back(static_cast<uint8_t>(std::stoi(hex.substr(i, kByteDigits), nullptr, kHexBase)));
   }

   return bytes;
}

template <typename Numbers>
json::Array array_of(const Numbers& numbers)
{
   json::Array made;

   for (auto number : numbers)
   {
      made.add(static_cast<int64_t>(number));
   }

   return made;
}

AnimLifetime lifetime_of(const json::Array& given)
{
   AnimLifetime made;
   made.frames = static_cast<int>(*given[0].integer());
   made.offset = static_cast<int>(*given[given.size() - 1].integer());

   if (given[1].integer() != nullptr)
   {
      made.from_arg = static_cast<int>(*given[1].integer());
   }

   return made;
}

} // namespace

json::Value assemble_animation(const json::Object& request)
{
   anim_assembler::Usage counts;
   std::vector<uint8_t> bank = anim_assembler::assemble(*request.text("text"), *request.text("folder"),
                                                        request.get("indexed").is_truthy(), &counts);
   json::Object usage;

   for (const auto& [name, count] : counts)
   {
      usage.set(name, count);
   }

   return json::Object{{"bank", hex_of(bank)}, {"usage", usage}};
}

json::Value read_animation(const json::Object& request)
{
   AnimBank bank = AnimBank::read(bytes_of(*request.text("bank")));
   return json::Object{{"problems", json::Array::of(bank.problems())}, {"text", anim_assembler::disassemble(bank)}};
}

json::Value run_animation(const json::Object& request)
{
   AnimBank bank = AnimBank::read(bytes_of(*request.text("bank")));
   AnimRunOptions options;

   for (const auto& [name, lifetime] : *request.child("lifetimes"))
   {
      options.lifetimes[name] = lifetime_of(*lifetime.array());
   }

   options.default_lifetime = lifetime_of(*request.array("default"));
   options.sound_frames = static_cast<int>(request.integer("sound", 0));
   options.most_frames = static_cast<int>(request.integer("frames", 0));
   AnimRun run(bank, static_cast<int>(request.integer("script", 0)), options);
   json::Array states;
   json::Array events;
   json::Array visuals;
   json::Array alive;

   for (const AnimState& s : run.states())
   {
      states.add(json::Array{s.frame, s.pc, s.is_waiting, s.frames_to_wait, s.is_active, array_of(s.args),
                             array_of(s.stack), s.visuals, s.sounds, array_of(s.ran), s.error});
      alive.add(static_cast<int64_t>(run.alive_at(s.frame).size()));
   }

   for (const AnimEvent& e : run.events())
   {
      events.add(json::Array{e.frame, e.lane, e.address, e.name, e.text, e.note});
   }

   for (const AnimVisual& v : run.visuals())
   {
      visuals.add(json::Array{v.lane, v.name, v.made, v.finished ? json::Value(*v.finished) : json::Value(),
                              v.address});
   }

   return json::Object{{"states", states}, {"events", events}, {"visuals", visuals}, {"alive", alive}};
}

json::Value run_affine(const json::Object& request)
{
   const json::Object& data = *request.child("data");
   std::vector<std::string> problems = affine_animations::check(data);
   json::Object made = {{"problems", json::Array::of(problems)}};

   if (!problems.empty())
   {
      return made;
   }

   json::Array all;
   std::optional<AffineMatrix> matrix;
   made.set("source", affine_animations::export_header(data, *request.text("source")));

   for (const json::Object* animation : data.objects("anims"))
   {
      std::vector<AffineStep> steps = affine_run::run(affine_animations::compile_all(*animation));
      json::Array shown;

      for (const AffineStep& s : steps)
      {
         shown.add(json::Array{s.number, s.command, s.delay, s.loop, s.x_scale, s.y_scale, s.rotation, s.matrix.pa,
                               s.matrix.pb, s.matrix.pc, s.matrix.pd, s.is_ended, s.problem});
      }

      all.add(shown);
      matrix = matrix.value_or(steps.back().matrix);
   }

   made.set("steps", all);

   if (matrix)
   {
      json::Array pictures;

      for (const std::string& shape : affine_picture::shapes())
      {
         pictures.add(digest(affine_picture::draw(*matrix, shape, true)));
         pictures.add(digest(affine_picture::draw(*matrix, shape, false)));
      }

      made.set("pictures", pictures);
   }

   return made;
}

json::Value run_scanline(const json::Object& request)
{
   const json::Object& given = *request.child("effect");
   auto number = [&](const char* key) { return static_cast<int>(given.integer(key, 0)); };
   ScanlineEffect effect(ScanlineLimits::of(*request.text("engine")));
   effect.screen_register = *given.text("register");
   effect.source = *given.text("source");
   effect.start_line = number("start_line");
   effect.end_line = number("end_line");
   effect.frequency = number("frequency");
   effect.amplitude = number("amplitude");
   effect.delay = number("delay");
   effect.base = number("base");
   effect.period = number("period");
   effect.speed = number("speed");
   effect.radius = number("radius");
   effect.growth = number("growth");
   std::vector<std::string> problems = effect.problems();
   json::Object made = {{"problems", json::Array::of(problems)}};

   if (problems.empty())
   {
      std::vector<std::vector<int>> tables = effect.tables(static_cast<int>(request.integer("frames", 1)));
      json::Array shown;
      std::ranges::for_each(tables, [&](const std::vector<int>& table) { shown.add(array_of(table)); });
      made.set("tables", shown);
      made.set("picture", digest(effect.draw(tables.back())));
   }

   return made;
}

json::Value list_scenes(const json::Object& request)
{
   json::Array made;

   for (const AnimScene& scene : SceneViewer::scenes(*request.text("engine")))
   {
      made.add(json::Array{scene.index, scene.name, scene.first, scene.frames});
   }

   return made;
}

} // namespace jasper::probe
