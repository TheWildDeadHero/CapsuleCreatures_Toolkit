using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Effects.EffectLimits;
using static Jade.Core.Compilers.Effects.EffectRefs;

namespace Jade.Core.Compilers.Effects;

/// <summary>How a ref is read.</summary>
internal enum RefForm
{
   Get, Has, Role, ItemQuery,
}

/// <summary>A ref with the numbers of what it names.</summary>
/// <param name="form">How it is read.</param>
/// <param name="spec">What it is.</param>
/// <param name="subject">Who it is about.</param>
/// <param name="first">Its argument, or the kind of "has".</param>
/// <param name="second">The index of a role, or the name of "has".</param>
internal sealed record ResolvedRef(RefForm form, RefSpec spec, int subject, int first, int second = 0);

/// <summary>Finds out what refs and subjects are.</summary>
internal sealed partial class EffectCompiler
{
   private const string INPUT_PREFIX = INPUT + ".";
   private const string SLOTS = "combine_slots";
   private const int BYTE_MASK = 0xFF;

   /// <summary>Looks a name up; says what is wrong and gives 0 when it isn't there.</summary>
   private int lookup(string list, string name, object? node, string what, int limit = MAX_ID8)
   {
      if (!catalog.has_list(list))
      {
         error("no-list", node, ("list", list), ("name", name));
         return 0;
      }

      if (catalog.find(list, name) is not int id)
      {
         error("unknown-id", node, ("what", what), ("name", name));
         return 0;
      }

      if (id > limit)
      {
         error("id-range", node, ("what", what), ("name", name), ("id", id), ("limit", limit));
         return 0;
      }

      return id;
   }

   private int subject(string name, object node)
   {
      int number = Battles.Checks.position(BATTLERS, name);

      if (number >= 0)
      {
         return number;
      }

      if (name.StartsWith(INPUT_PREFIX, StringComparison.Ordinal))
      {
         return input_subject(name, node);
      }

      if (scope.find(name) is EffectLocal local)
      {
         return EffectSubjects.LOCAL + local.slot;
      }

      error("unknown-subject", node, ("name", name));
      return EffectSubjects.HOLDER;
   }

   private int input_subject(string name, object node)
   {
      check_combines(name, node);
      string which = name[INPUT_PREFIX.Length..];
      OrderedDictionary<string, int?> slots = catalog.slots_of(SLOTS);
      int? index = which.Length > 0 && which.All(char.IsAsciiDigit)
         ? int.TryParse(which, out int given) ? given : null
         : slots.GetValueOrDefault(which);

      if (index is >= 0 and < MAX_COMBINE_INPUTS)
      {
         return EffectSubjects.INPUT + index.Value;
      }

      error("unknown-input", node, ("name", name), ("limit", MAX_COMBINE_INPUTS), ("roles", clear_names(slots)));
      return EffectSubjects.INPUT;
   }

   private int item_slot(string name, object node)
   {
      check_combines("field.combine_item", node);
      OrderedDictionary<string, int?> slots = catalog.slots_of(COMBINE_ITEMS);

      if (slots.GetValueOrDefault(name) is int index)
      {
         return index;
      }

      error("unknown-item-slot", node, ("name", name), ("roles", clear_names(slots)));
      return 0;
   }

   private void check_combines(string what, object node)
   {
      if (context.hook != EffectHooks.COMBINE)
      {
         error("combine-context", node, ("what", what));
      }
   }

   private static string clear_names(OrderedDictionary<string, int?> slots)
   {
      List<string> names = slots.Where(one => one.Value is not null).Select(one => one.Key).Order(PythonText.order)
         .ToList();
      return names.Count > 0 ? string.Join(", ", names) : NONE;
   }

   /// <summary>Who a ref is about and the rest of it; a slot of a combination can have a point in its name.</summary>
   private (string head, string field) split_ref(string name)
   {
      string[] parts = name.Split('.');

      if (parts[0] != INPUT || parts.Length == 1)
      {
         return (parts[0], string.Join('.', parts[1..]));
      }

      int words = parts.Length > 2 && catalog.slots_of(SLOTS).ContainsKey($"{parts[1]}.{parts[2]}") ? 3 : 2;
      return (string.Join('.', parts[..words]), string.Join('.', parts[words..]));
   }

   /// <summary>What a ref is, without its argument; null when there is no such ref.</summary>
   private RefSpec? spec_of(string name)
   {
      (string head, string field) = split_ref(name);
      return field.Length == 0 && !head.Contains('.') ? GLOBAL.GetValueOrDefault(name)
         : table_of(head).GetValueOrDefault(field);
   }

   /// <summary>A ref with its numbers, or null when it has a mistake.</summary>
   internal ResolvedRef? resolve(JsonObject node)
   {
      string name = node.text("ref")!;
      (string head, string field) = split_ref(name);

      if (field.Length == 0)
      {
         return resolve_global(node, name);
      }

      int subject;

      switch (head)
      {
         case "move":
            subject = EffectSubjects.MOVE;
            break;

         case "field":
            subject = field_subject(field, node);
            break;

         case "side":
            if (node.text("of") is not string of)
            {
               refuse_argument(node, "needs side(subject)");
               return null;
            }

            subject = this.subject(of, node) | EffectSubjects.SIDE;
            break;

         default:
            subject = this.subject(head, node);
            break;
      }

      if (!table_of(head).TryGetValue(field, out RefSpec? spec))
      {
         error("unknown-ref", node, ("ref", name));
         return null;
      }

      return spec.has is not null ? resolve_has(spec, subject, node)
         : field == "role" ? resolve_role(spec, subject, node)
         : field == TRANSFORMS_WITH ? resolve_item(spec, subject, node)
         : new ResolvedRef(RefForm.Get, spec, subject, argument_of(spec, node));
   }

   private ResolvedRef? resolve_global(JsonObject node, string name)
   {
      if (!GLOBAL.TryGetValue(name, out RefSpec? spec))
      {
         error("unknown-ref", node, ("ref", name));
         return null;
      }

      if (context.in_point && name is ("dealt" or "owner"))
      {
         error("pure", node, ("what", $"reading {name}"));
      }

      return new ResolvedRef(RefForm.Get, spec, EffectSubjects.NONE, argument_of(spec, node));
   }

   private int field_subject(string field, JsonObject node)
   {
      if (field == STEP_EFFECT)
      {
         if (context.hook != EffectHooks.STEPS)
         {
            error("steps-context", node);
         }

         return EffectSubjects.NONE;
      }

      if (field is not (COMBINE_METHOD or COMBINE_INPUTS))
      {
         return EffectSubjects.FIELD;
      }

      check_combines($"field.{field}", node);
      return EffectSubjects.NONE;
   }

   private ResolvedRef? resolve_role(RefSpec spec, int subject, JsonObject node)
   {
      if (node.text("arg") is not string role)
      {
         refuse_argument(node, "needs a role name");
         return null;
      }

      if (!catalog.roles.TryGetValue(role, out int id))
      {
         error("unknown-id", node, ("what", "role"), ("name", role));
         return null;
      }

      return new ResolvedRef(RefForm.Role, spec, subject, id & BYTE_MASK, (int)node.integer("index", 0));
   }

   private ResolvedRef? resolve_item(RefSpec spec, int subject, JsonObject node)
   {
      if (node.text("arg") is not string item || node.ContainsKey("index"))
      {
         refuse_argument(node, "needs an item name");
         return null;
      }

      return new ResolvedRef(RefForm.ItemQuery, spec, subject, lookup("items", item, node, "item", MAX_ID16));
   }

   private ResolvedRef? resolve_has(RefSpec spec, int subject, JsonObject node)
   {
      if (node.text("arg") is not string name)
      {
         refuse_argument(node, "needs a name");
         return null;
      }

      (string kind, string list) = spec.has == ANY
         ? HAS_LISTS.FirstOrDefault(one => catalog.find(one.list, name) is not null)
         : (spec.has!, spec.argument!);

      if (kind is null)
      {
         error("unknown-id", node, ("what", "volatile, tag or status"), ("name", name));
         return null;
      }

      return new ResolvedRef(RefForm.Has, spec, subject, Battles.Checks.position(HAS_KINDS, kind),
                             lookup(list, name, node, kind.Replace('_', ' ')));
   }

   private void refuse_argument(JsonObject node, string need) =>
      error("ref-arg", node, ("ref", node["ref"]), ("need", need));

   private int argument_of(RefSpec spec, JsonObject node)
   {
      object? given = node.get("arg");
      string? list = spec.argument;

      if (node.ContainsKey("index"))
      {
         refuse_argument(node, "takes one argument");
      }

      if (list is null || given is null)
      {
         if (list is not null || given is not null)
         {
            refuse_argument(node, list is null ? "takes no argument" : $"needs an argument ({list})");
         }

         return 0;
      }

      if (list == "index")
      {
         if (EffectNumbers.of(given) is { } number && number >= 0 && number < MAX_ACTION_ARGUMENTS)
         {
            return (int)number;
         }

         refuse_argument(node, $"takes a slot number 0-{MAX_ACTION_ARGUMENTS - 1}");
         return 0;
      }

      if (given is not string name)
      {
         refuse_argument(node, $"takes a name ({list})");
         return 0;
      }

      return list switch
      {
         COMBINE_ITEMS => item_slot(name, node),
         "counters" => volatile_slot(catalog.counters, "counter", name, node),
         "words" => volatile_slot(catalog.words, "word", name, node),
         _ => lookup(list, name, node, list.TrimEnd('s').Replace('_', ' ')),
      };
   }

   private int volatile_slot(OrderedDictionary<string, int> slots, string what, string name, JsonObject node)
   {
      if (slots.TryGetValue(name, out int slot))
      {
         return slot;
      }

      lookup("volatiles", name, node, "volatile");

      if (catalog.find("volatiles", name) is not null)
      {
         refuse_argument(node, $"needs a volatile with a {what} ({JsonText.repr(name)} has none)");
      }

      return 0;
   }

   private void read(ResolvedRef found)
   {
      switch (found.form)
      {
         case RefForm.Has:
            assembler.emit("Has", found.first, found.subject, found.second);
            break;

         case RefForm.Role:
            assembler.emit("RoleGet", found.subject, found.first, found.second);
            break;

         case RefForm.ItemQuery:
            assembler.push(found.first);
            assembler.emit("TransformsWith", found.subject);
            break;

         default:
            assembler.emit("Get", Battles.Checks.position(REFS, found.spec.name), found.subject, found.first);
            break;
      }
   }
}
