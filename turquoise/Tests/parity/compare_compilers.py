#!/usr/bin/env python3
"""!Checks that Turquoise's ports of the engine's compilers answer as the originals do.

Each check makes random requests from the engine's own sample data, damages some of them, and asks both the engine's
Python tools and Turquoise's probe (Sources/TurquoiseProbe). The answers, and the words of every refusal, must be the
same. The map and tileset compilers have their own comparison (jade/tests/parity/compare_with_onyx.py).

   python3 compare_compilers.py --engine ENGINE --probe .build/debug/TurquoiseProbe [--rounds N] [--seed N]
                               [--only CHECK ...]
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## A check: makes a request and works out the engine's answer to it.
Check = Callable[[random.Random], tuple[JsonDict, Any]]
## Values put into a damaged request.
BROKEN_VALUES = (None, True, -1, 0, 3, 99999, 1.5, "", "nothing", "a:b", [], [1], {}, {"x": 1}, "0x41", "0xFF")
## One request in this many stays undamaged.
WHOLE_ONE_IN = 3
## Most damages to one request.
MAX_DAMAGES = 2
## Pieces random texts are made of.
TEXT_PIECES = ("Hello", " ", "\n", "é", "e\u0301", "ñ", "{user}", "{value}", "{prompt}", "{page}", "{color:3}",
               "{colors:1,0x2, 3}", "{bgm:300}", "{bgm:255}", "{pause:}", "{pause:x}", "{#star}", "{#none}", "{@item}",
               "{@item:many}", "{@item:few}", "{@none}", "{", "}", "{str:1}", "{hero}", "0", "9", "漢", "{:}",
               "\U0001F600", "\u0301")
## Fields random events get, with values that may suit them.
EVENT_FIELDS: dict[str, dict[str, tuple[Any, ...]]] = {
   "warps": {"to": ("dynamic",), "warp": (0, 1, 2), "trigger": ("step", "press", "arrow", "door", "none"),
             "direction": ("up", "left"), "transition": ("fade", "none", "x"), "door": ("door:a", "door:", "a")},
   "triggers": {"run": ("step", "immediate"), "value": (0, 1, 300), "elevation": (0, 3, 15, 16)},
   "signs": {"facing": ("any", "down", "north"), "elevation": (0, 3)}}
## Fields random objects and their pages get.
OBJECT_FIELDS: dict[str, tuple[Any, ...]] = {
   "movement": ("static", "look_around", "schedule", "approach", "custom", "turn", "roam", "rotate", "patrol",
                "circuit", "mirror", "in_place", "invisible"),
   "movement_args": ({}, {"choices": ["up", "down"]}, {"choices": ["up"]}, {"delays": "short", "choices": ["left"] * 4},
                     {"clockwise": True}, {"watch_runner": True}, {"legs": ["up", "left", "down", "right"]},
                     {"keep_to": "foot", "facing": "left"}, {"keep_to": "bike"}, {"pace": "run"},
                     {"keep_facing": True}),
   "range": ([0, 0], [2, 3], [16, 1], [1]), "speed": (1, 4, 5), "frequency": (1, 5, 6),
   "options": ({"through": True}, {"walk_anim": False, "on_top": True}, {"x": True}),
   "trigger": ("action", "player_touch", "event_touch", "autorun", "parallel"), "facing": ("left", "x"),
   "sprite": ("sprite:a", "sprite:", "a"), "hidden": (True, False), "self_switches": (True,), "kind": ("sign", "x"),
   "spotter": ({"sight": 3}, {"sight": 9, "until": "x"}), "pages": ([{"when": {"self": "A"}, "hidden": True}],
                                                                    [{"when": {"self": ["B", "D"]}, "facing": "up"}])}
## Keys of a world its encounters look at.
WILD_KEYS = {"vehicle_classes", "maps", "battle", "encounter_methods", "encounter_conditions", "encounter_tables",
             "map_kinds"}
## How often a script check takes a whole source, and how often it damages what it took.
SOURCE_CHANCE, DAMAGE_CHANCE = 0.1, 0.6
## Tokens changed in a damaged source.
MAX_TOKEN_CHANGES = 3
## What replaces tokens of a damaged source.
SCRIPT_WORDS = ("var", "(", ")", "{", "}", ";", ":", "->", "7", "-3", "0x1F", "300", '"text"', "text:a", "self", "at",
                "item", "species", "alive", "buffer", "\\", "/*", "//", "é", "yes", "on", "all", "u8", "1.5", "map", "end",
                "x:u8", 'a:"b\\n"', '"\\q"', "nowait", "to", "of", "[", "]", ",", "..", "daily", "default", "&&", "||", "!")
## Declarations the statements below use, and settings of a scripts manifest.
SCRIPT_NAMES = ("var a : u8 map;\nvar b : u16 permanent 0..500;\nvar v : u16 session;\nvar s : u32 daily;\n"
                "flag f : area;\nmart m { 1, 2 }\nconst LIMIT = 4;\n")
## Blocks of statements and map triggers around a script's name SCRIPT and a condition TEST.
SCRIPT_BLOCKS = (
   "if TEST { call SCRIPT; } else { goto SCRIPT; }", "while TEST { call SCRIPT loose; }", "goto SCRIPT;",
   "if TEST { return; } else { end; }", "call SCRIPT;", "call var(a) of [SCRIPT, added];", "goto top; delay 1;",
   "switch var(a) { case 1, 2: call SCRIPT; case 3: goto top; default: end; }", "top: if !(TEST) { goto top; }",
   "switch var(b) { case 1: case 1: delay 1; }", "encounter set a 1 self after SCRIPT then SCRIPT;", "set self(A);",
   "if TEST { yesno -> var(b); }", "set var(b) = 700;", "random(9) -> var(s);", "set var(a) /= 0;", "top: top: end;",
   "random(600) -> var(b);", "menu list:a -> var(a) style text_box:b cancel 1;", 'choice ["A", "B"] cancel 5 -> var(a);')
SCRIPT_TRIGGERS = ("on_frame TEST -> SCRIPT;", "on_warp_into TEST -> SCRIPT;", "on_load -> SCRIPT;", "on_resume -> SCRIPT;",
                   "on_transition -> SCRIPT;", "on_return -> SCRIPT;")
SCRIPT_TESTS = ("flag(f)", "!flag(f) && var(a) == 3", "var(a) > 2 || flag(f) && !(var(b) <= var(v))", "self(A)",
                "pos_x(player) == 4", "1 == 1", "2 < 1", "var(b) != steps", "facing(self) == 2 && var(v) >= 70000")
## What replaces a number of a statement.
EDGE_NUMBERS = ("0", "1", "2", "8", "9", "15", "16", "17", "31", "32", "63", "64", "127", "128", "255", "256", "5999",
                "6000", "32767", "32768", "65535", "65536", "65537", "-1", "-32768", "-32769", "2147483647", "2147483648")
SCRIPT_SETTINGS: JsonDict = {
   "stack_depth": 2, "warn_unused": False, "object_base": 1, "glitches": {"swap": True}, "name_kinds": ["hat", "star"],
   "counters": {"coins": {"var": "b", "label": "Coins"}, "gems": {"var": "nothing"}}, "vm": {"random": "modulo"},
   "stats": {"wins": {}, "walks": {"max": 500}, "talks": {"var": "v"}}, "games": ["base", "other"],
   "terms": {"star": {"one": "star", "many": "stars"}, "item": "Item"},
   "placeholders": {"player": {"name": 7}, "count": {"var": "v"}, "star": {"term": "star", "form": "many"},
                    "level": {"record": "level", "slot": 1}, "nick": {"record": "nickname"}}}
## Statements put into random scripts, besides those of the engine's sources.
STATEMENTS = (
   "party count alive except 2 -> var(v);", "party has type 3 -> var(v);", "party find move 3 -> var(a) species var(b);",
   "party find species 3 -> var(a);", "party give 3 5 item item:potion -> var(a);", "party give egg 3 -> var(a);",
   "party heal;", "party lead -> var(a);", "party count hatched -> var(a);", "member 2 species -> var(a);",
   "member var(s) data 3 -> var(a);", "dex seen regional -> var(a);", "dex caught species 3 -> var(a);",
   "dex enable national;", 'dex param "a" height -> var(a);', "dex tier a b 3 -> var(a);", "dex held item a 1 -> var(a);",
   "dex held chance a 1 -> var(a);", "dex in region a region(Hill) -> var(a);", "dex raise a b 3 -> var(a);",
   "dex raise a b;", "dex research points a -> var(a);", "dex number a b -> var(a);", "dex complete -> var(a);",
   "clock hour -> var(a);", "clock wait 3 -> var(a);", "clock reset;", "clock events;", "save -> var(a);",
   "boxes free -> var(a);", "boxes find move 33 -> var(a);", "party forget 2 1;", "stat get steps -> var(a);",
   "stat get wins -> var(a);", "stat get talks -> var(s);", "member 1 owner -> var(a);",
   "role_get(1, 3) bits 0 8 -> var(a);", "role_get(1, 1) bits 16 8 -> var(b);", "role_get(1, ribbons) bits 3 9 -> var(v);",
   "plot at self -> var(a);", "plot 3 plant 2 -> var(a);", "plot var(p) pick -> var(a);",
   "plot 3 visit;", "plot 3 water;", "picture show 1 2 3;", "picture hide;", "screen 3;", "screen NAME;",
   "flight record hill;", "flight visit hill fade;", "flight menu -> var(a);", "escape;", "escape fade -> var(a);",
   "field_action available cut -> var(a);", "encounter clear;", "encounter select a;", "encounter select var(a);",
   'encounter set a 3 self beaten flag(f) intro "x" defeat text:b after s then t pair mode 3;', "encounter next;",
   "encounter get party -> var(a);", "encounter text intro nowait instant;", "battle prepare 1 2 item 3 event;",
   "battle outcome -> var(a);", "battle rematch due -> var(a);", "battle rematch -> var(a);", "battle party;",
   "battle unowned 1 2 3 -> var(a);", "battle scripted 3;", "nursery deposit 3 in ranch -> var(a);",
   "nursery withdraw 3 pay var(m) -> var(a);", "nursery pick -> var(a);", "contact role list 2 nickname -> var(a);",
   "contact call m 2 pay var(m) -> var(a);", "contact pick list -> var(a);", "contact meet list 2 3 -> var(a);",
   'combine run m (1, box 2, "Potion") at 3 -> var(a);', "combine open m -> var(a);", "combine option m (1) -> var(a);",
   "combine option m (box, box) at 1 -> var(a);", "darkness 3 fade;", "darkness NAME;", "map redraw;", "map layout 3;",
   "animation arg 1 2;", "animation start 1;", "camera detach;", "camera shake 1 2 3 4 silent;", "field_effect start r 3;",
   "field_effect active r -> var(a);", "give_item(3, 4) -> var(a);", 'take_item("Potion");', "count_item(3) -> var(a);",
   "item_room(3) -> var(a);", "deposit_box(3) -> var(a);", "open_boxes -> var(a);", "open_bag -> var(a);",
   "time_of_day -> var(a);", 'shop "Mart" money var(m);', "transform(3) -> var(a);", "role_get(1, 3) -> var(a);",
   "role_get(1, nickname, 2) -> var(a);", "role_set(1, nickname, 2, 3);", "role_set(1, 3, 4);", "vehicle bike;",
   "vehicle 3;", "lock all;", "release;", "wait_msg;", "remove self;", "visible 3 off;", "set_template 3 pos 1 2;",
   "set_template 3 movement 1;", "door open 1 2;", "door wait;", "weather set 3;", "weather apply;", "fade in speed 3 swap;",
   "set_metatile 1 2 3 4;", "set_metatiles 1 2 3;", "flicker_metatile 1 2 3 4 5 6 7;", "respawn 3;",
   "prop place 1 sprite:a 1 2 3 down;", "prop face 1 up;", "prop remove 1;", "counter show box at 1 2;",
   "counter hide box;", "stat add steps 3;", "stat add wins;", 'name hero = "Bo";', "name hero = list:a 3;",
   "name hero = number 3;", "name hero = move 3 count 2;", "name a:b = buffer(3);",
   "menu list:a at 1 2 default 1 columns 2 rows 3 delay 4 cancel 5 noback fadewait style text_box:a -> var(a);",
   "menu list:a show var(m) anchor end wide -> var(a);", "menu list:a columns 0 -> var(a);", "order self 3;",
   "order 3 reset;", "override apply doors;", "set_warp next town 1 2;", "sound play song:a 1 2;", "wait_sound song;",
   "mart shop 2;", "warp to dynamic fade;", "warp town 1 2 up fade nowait;", "place self 1 2 up;", "scroll back speed 3;",
   "scroll up 3;", "tint off 3;", "tint 1 2 3 4 5;", "flash 1 2 3 4;", "shake 1 2;", "timer start 3;", "timer stop;",
   "encounters roll 3 -> var(a);", "encounters off;", "move camera up 3 checked -> var(a);", "move self left;",
   "face player opposite_player;", "route 3 repeat { up; down 2; }", "route selected walk nowait;", "wait_moves last;",
   "input_number 3 -> var(a);", "wait_key -> var(a);", "msg_pos top;", 'msgbox npc "x";', "msgbox yesno text:a -> var(v);",
   'msg "x" autoscroll;', 'choice ["a", text:b, buffer(1)] cancel 1 -> var(v);', "call var(a) of [b, c];", "call s loose;",
   "when not game(a, b) { end; } else { return; }", 'when glitch("g") { end; }', "clear self(A);", "set self(B);",
   "if self(A) && !flag(f) || (var(a) >= facing(3)) { l: goto l; } else if pos_x == map(Town) { } else { }",
   "while var(a) < script(s) { delay 3; }", "switch var(a) { case 1, 2 { } default { } }", "var(a) = random(3);",
   "var(a) %= -0x10;", "native n(1, yes) -> var(a);", "if party_count > 3 { }")
## A sequence that uses macros, loops, labels and combos.
SEQUENCE: JsonDict = {
   "schema": "capsule.sequence/1", "id": "x", "exits": ["done", "back"], "conditions": ["day"], "lists": ["people"],
   "macros": {"blink": {"params": ["slot", "frames"], "body": [
      {"op": "label", "name": "again"}, {"op": "spr_show", "slot": "$slot"}, {"op": "wait", "frames": "$frames"},
      {"op": "if", "cond": "day", "to": "again"}]}},
   "stages": [{"name": "a", "flags": ["exit_on_song_end"], "skip": ["a", "START"], "timeout": 90,
               "on": {"done": "stage:b", "skip": "exit:back", "timeout": "exit:done", "song_end": "stage:b"},
               "fast_forward": {"keys": ["B"], "speed": 4, "cond": "day"},
               "combos": [{"held": ["L"], "pressed": ["A"], "to": "exit:done"}, {"pressed": ["B"], "to": "stage:b"}],
               "tracks": [[{"op": "use", "macro": "blink", "slot": 1, "frames": 4}, {"op": "goto", "to": "stage:b"}],
                          [{"op": "for_each", "list": "people", "max": 3}, {"op": "bg_load", "bg": 1, "asset": "$item"},
                           {"op": "wait", "frames": 2}, {"op": "next"}]]},
              {"name": "b", "tracks": [[{"op": "wait_for", "what": "cond", "cond": "day"}]]}]}
## Commands put into random sequences.
SEQUENCE_COMMANDS: tuple[JsonDict, ...] = (
   {"op": "fade", "dir": "in", "color": "white", "frames": 16}, {"op": "fade", "dir": "x"},
   {"op": "video_mode", "mode": 2}, {"op": "video_mode", "mode": 3}, {"op": "bg_pos", "bg": 3, "x": -5, "y": "7"},
   {"op": "bg_scroll", "bg": 0, "vx": 0.5, "vy": -1.25}, {"op": "bg_scroll", "bg": 4}, {"op": "bg_hide", "bg": 1},
   {"op": "blend", "mode": "alpha", "src": 8, "tgt": 16, "src_layers": ["bg0", "obj"], "tgt_layers": ["backdrop"]},
   {"op": "blend", "mode": "x"}, {"op": "blend_ramp", "src": 17, "tgt": 0, "frames": 2},
   {"op": "blend_ramp", "src": 1, "tgt": 0, "frames": 2}, {"op": "spr_load", "slot": 15, "asset": "sprite:a"},
   {"op": "spr_load", "slot": 16, "asset": "sprite:a"}, {"op": "spr_move", "slot": 2, "vx": -0.1, "vy": 127.99,
                                                         "frames": 9}, {"op": "spr_move", "slot": 2, "vx": 200},
   {"op": "spr_pos", "slot": 1, "x": 40000}, {"op": "spr_anim", "slot": 1, "anim": 3},
   {"op": "spr_obj_window", "slot": 1, "on": False}, {"op": "spr_blend", "slot": 0},
   {"op": "spr_affine", "slot": 1, "scale": 1.5, "angle": 90, "frames": 3}, {"op": "spr_affine", "slot": 4},
   {"op": "spr_affine", "slot": 0, "angle": 360}, {"op": "emitter", "slot": 1, "asset": "fx:a"},
   {"op": "emitter", "slot": 1}, {"op": "pal_anim", "slot": 0, "on": False}, {"op": "scanline", "bg": 2,
                                                                             "asset": "a"},
   {"op": "pal_fade", "palettes": ["bg:0-3", "obj:5"], "color": "#ff8000", "amount": 9, "frames": 3},
   {"op": "pal_fade", "palettes": ["bg:3-1"], "amount": 1}, {"op": "pal_fade", "palettes": ["bg:x"], "amount": 1},
   {"op": "pal_fade", "palettes": [], "amount": 1}, {"op": "pal_fade", "palettes": ["bg:all"], "amount": 17},
   {"op": "window", "win": 1, "flags": 3, "x0": 1, "y0": 2, "x1": 3, "y1": 4}, {"op": "window", "win": 2},
   {"op": "window_move", "win": 0, "x0": 1, "y0": 2, "x1": 3, "y1": 256, "frames": 1},
   {"op": "text_box", "x": 1, "y": 2, "w": 3, "h": 4}, {"op": "text_box", "open": False}, {"op": "text_box"},
   {"op": "text_style", "style": 2}, {"op": "text", "target": "bg3", "align": "center", "typed": True,
                                      "asset": "text:a"}, {"op": "text", "x": 3, "y": 4, "asset": "text:a"},
   {"op": "text_clear", "target": "bg1", "row": 2, "rows": 3}, {"op": "text_clear", "target": "x"},
   {"op": "map_show", "asset": "map:a"}, {"op": "map_hide"}, {"op": "map_camera", "x": 4, "y": 5},
   {"op": "map_scroll", "vx": 1}, {"op": "song", "asset": "song:a", "fade_in": 4}, {"op": "song_stop"},
   {"op": "song_fade", "frames": 70000}, {"op": "sfx", "asset": "$item"}, {"op": "label", "name": "l"},
   {"op": "jump", "to": "l"}, {"op": "repeat", "count": 2}, {"op": "next"}, {"op": "wait", "frames": 0},
   {"op": "wait_for", "what": "input", "keys": ["A"]}, {"op": "wait_for", "what": "input"},
   {"op": "wait_for", "what": "sprite", "slot": 2}, {"op": "wait_for", "what": "song_frame", "frame": 8},
   {"op": "goto", "to": "exit:nowhere"}, {"op": "goto", "to": "b"}, {"op": "end"}, {"op": "dance"})
## Map names the sections are checked with.
MAP_NAMES = ["a", "b"]
## The scripts' names the sections are checked with.
NAMES_TABLE = {"scripts": {"talk": 3, "sit": 4}, "flags": {"seen": 7}, "source": "scripts.json"}
## Keys of the world each section reads, where it is more than its own name.
SECTION_KEYS = {"vehicles": ("vehicle_classes",), "behaviors": ("vehicle_classes", "behaviors"),
                "elevations": ("elevations", "elevation_priority"),
                "interactions": ("vehicle_classes", "behaviors", "interactions")}
## Sample values of a world's own sections, besides those of the engine's worlds.
SECTIONS: dict[str, list[JsonDict]] = {
   "vehicles": [{"vehicle_classes": ["foot", {"name": "bike", "speeds": {"walk": 2, "run": 4.0}, "can_run": False,
                                              "first_animation": 8, "passable": ["normal"], "dismount": True,
                                              "turn_frames": 4, "bumps": True}]}, {}],
   "behaviors": [{"vehicle_classes": ["foot", {"name": "bike", "passable": ["ledge"]}],
                  "behaviors": [{"name": "normal"}, {"name": "ledge", "ledge": "down", "walls": ["up", "left"]},
                                {"name": "ice", "slide": True, "passable": ["foot"]}, {"name": "rock", "solid": 1},
                                {"name": "belt", "push": "right"}, {"name": "desk", "counter": True}]}],
   "elevations": [{"elevation_priority": [2] * 15 + [1]}, {},
                  {"elevations": [{"name": f"l{i}", "meets": ["l3", i] if i % 2 else "all", "on_arrive": "keep"}
                                  for i in range(16)]}],
   "clock": [{"clock": {"periods": [0, 6, 18], "start": {"hour": 8}, "wait": {"cooldown": c, "max_hours_per_use": 12},
                        "seasons": {"names": ["dry", "wet"], "mode": "calendar_month", "length_days": 30}}}
             for c in ("30m", "2h", 90, "9999999999d", "m", "x", "-3s", "4294967295s")],
   "start": [{"start": {"map": "a", "x": 3, "y": -4, "facing": "left"}}, {"start": {"map": "b", "x": 40000, "y": 0}}],
   "map_groups": [{"map_groups": [{"name": "x", "maps": ["a"], "groups": [{"name": "y", "maps": ["b"]}]}]},
                  {"map_groups": [{"name": "x", "maps": ["a"]}, {"name": "x"}]}, {"map_groups": [{"name": "p/q"}]}],
   "flight_points": [{"flight_points": [{"name": "home", "map": "a", "x": 1, "y": 2},
                                        {"name": "away", "label": "Far", "map": "b", "x": 1, "y": 2, "facing": "up"}]}],
   "draw_order": [{"draw_order": {"elevation_base": [3] * 16, "bias": -8, "row_pixels": 8, "wrap": 128, "add": 2}},
                  {"draw_order": {"row_pixels": 12}}, {}],
   "interactions": [{"behaviors": [{"name": "normal"}, {"name": "desk"}],
                     "interactions": [{"behavior": "desk", "script": "talk", "facing": "up", "vehicle": "foot"},
                                      {"behavior": "normal", "script": "sit", "flag": "seen", "same_level": True,
                                       "after_actions": True}]}],
   "spotters": [{"spotters": {"script": "talk", "positions": 2, "order": "local"}}, {"spotters": {"script": "x"}}, {}],
   "doors": [{"doors": [{"tileset": "*", "metatile": "door", "door": "door:Wood"},
                        {"tileset": "t", "metatile": "grass", "door": "door:x"}]}],
   "plots": [{"plots": {"storage": "game", "types": [{"id": "soil", "stages": 4, "water": True, "sprite": "sprite:s"},
                                                     {"id": "pot", "stages": 2, "ripe_hours": 5, "replant": True}],
                        "crops": [{"id": "corn", "item": "seed", "type": "soil", "stage_hours": 3, "yield": [1, 4],
                                   "sprite": "sprite:corn"},
                                  {"id": "herb", "item": 7, "type": "pot", "stage_hours": 1, "yield": 2,
                                   "sprite": "sprite:herb"}],
                        "places": [{"map": "a", "object": "x", "type": "soil", "name": "first", "start": "corn"},
                                   {"map": "a", "object": 1, "type": "pot"}, {"map": "b", "object": 0, "type": "pot",
                                                                              "start": "herb"}]}}, {}]}
## Odds random encounter tables get.
RATES = ("1/10", " 3 / 4 ", "12.5%", "33.333%", "4/3", "1/0", "x", "", 0, 1, 2, -1, 0.1, 0.333333, 1e-7, 0.99999999,
         1.5, [1, 3], [3, 1], [1], [0, 0], "1/70000", "69999/70000", "0.001%", True, None, {}, "50 %", "%", "-1/2")
## Fields random encounter entries get.
ENTRY_FIELDS: dict[str, tuple[Any, ...]] = {
   "species": ("x", "", " ", 1), "levels": (5, 0, [2, 4], [4, 2], [1], [1, 300], True), "weight": (1, 0, 65535, 65536),
   "requires": ([], ["day"], ["x"], "day"), "excludes": (["day", "night"], None),
   "modifiers": ([{"when": "day", "multiply": 1.5}], [{"when": "night", "multiply": "1/3"},
                                                     {"when": "day", "multiply": 127}],
                 [{"when": "day", "multiply": 128}], [{"when": "day", "multiply": 127.998}], [{"when": "x"}],
                 [{"when": "day", "multiply": "150%"}], [{"when": "day", "multiply": -1}], [{"when": "day"}] * 9)}
## Steps random routes are made of.
ROUTE_STEPS = ("up", "down 3", "left 0", "right 256", "random", "toward", "forward 1", "jump 1 -2", "jump 9 0",
               "wait 16", "wait", "wait 0x10", "face up", "face away", "face x", "turn left", "turn", "speed 3",
               "speed 9", "frequency 5", "walk_anim off", "through on", "through", "sprite sprite:b", "sprite b",
               "show", "hide 1", "in_place up 3", "in_place up", "in_place", "step dance", "set no_flag", "", "fly", 3)
## Most steps in a random route.
MAX_STEPS = 4
## Terms the random texts may use.
TERMS = {"item": {"one": "thing", "many": "things\u0301"}, "plain": "text"}
## Most pieces in a random text.
MAX_PIECES = 6
## Folders the probe resolves a world and its maps in.
WORLD_FOLDER, MAP_FOLDER = "/w/data", "/w/maps"
## Mismatches shown before the rest are only counted.
MAX_SHOWN = 10
## Characters shown of a mismatch, and how many of them lie before the first difference.
SHOWN_LENGTH, CONTEXT = 200, 60


def damage(rng: random.Random, value: Any) -> None:
   """!Replaces, removes or adds something at a random place.
   @param rng    the random source
   @param value  the object or list to change
   @return None
   """
   places = []

   def walk(at: Any) -> None:
      """!Collects every container.
      @param at  a value
      @return None
      """
      if isinstance(at, (dict, list)):
         places.append(at)
         for child in at.values() if isinstance(at, dict) else at:
            walk(child)

   walk(value)
   place = rng.choice([p for p in places if p] or [value])
   if not place:
      return
   key = rng.choice(list(place)) if isinstance(place, dict) else rng.randrange(len(place))
   action = rng.choice(("replace", "remove", "add", "repeat"))
   if action == "replace":
      place[key] = copy.deepcopy(rng.choice(BROKEN_VALUES))
   elif action == "remove":
      del place[key]
   elif action == "repeat" and isinstance(place, list):
      place.append(copy.deepcopy(place[key]))
   elif isinstance(place, dict):
      place["extra"] = 1


class Engine:
   """!The engine's tools and sample data."""

   def __init__(self, root: Path) -> None:
      """!Loads them.
      @param root  the engine checkout
      """
      sys.path.insert(0, str(root / "tools"))
      import map_compiler
      import text_encoder
      import encounter_compiler
      import event_compiler
      import location_compiler
      import script_compiler
      import sequence_compiler
      import object_compiler
      import script_compiler
      import world_tree
      import display_names
      self.maps, self.text, self.tree, self.names = map_compiler, text_encoder, world_tree, display_names
      self.events, self.objects, self.scripts = event_compiler, object_compiler, script_compiler
      self.encounters = encounter_compiler
      ## Code pages of the engine and its tests.
      self.pages = [json.loads(p.read_text(encoding="utf-8")) for p in sorted(root.glob("**/*.codepage.json"))]
      ## (world, {map name: map}) of every world with a worlds tree.
      self.worlds = []
      for path in sorted(root.glob("**/world.json")):
         world = map_compiler.load_json(path, "world")
         if "worlds" in world:
            maps = {n: map_compiler.load_json(path.parent / rel, n) for n, rel in world["maps"].items()}
            for m in maps.values():   # their cells and layers don't matter here
               for key in ("chunks", "layers", "metatiles", "border", "objects"):
                  m.pop(key, None)
            self.worlds.append((world, maps))
      self.locations, self.sequence, self.script = location_compiler, sequence_compiler, script_compiler
      ## The engine's folder.
      self.root = root
      ## Where record layout files are written; removed at the end.
      self.layouts = tempfile.TemporaryDirectory()
      ## Every script source.
      self.sources = [path.read_text(encoding="utf-8") for path in sorted(root.glob("**/*.cscript"))]
      ## Their statements, a line each, and the ones no source uses.
      self.statements = [line for text in self.sources for line in text.split("\n")
                         if line.startswith((" ", "\t")) and line.rstrip().endswith(";")] + list(STATEMENTS)
      ## Every game's scripts with what they take from its other manifests.
      self.games = [self.game(path) for path in sorted(root.glob("**/scripts.json"))
                    if '"capsule.scripts/1"' in path.read_text(encoding="utf-8")]
      ## Every sequence manifest.
      self.sequences = [data for path in sorted(root.glob("**/*.json"))
                        if '"capsule.sequence/1"' in path.read_text(encoding="utf-8", errors="replace")
                        and isinstance(data := json.loads(path.read_text(encoding="utf-8")), dict)
                        and data.get("schema") == "capsule.sequence/1"]
      ## (world, folder, {map name: map}, {path: sequence}) of every world with locations.
      self.places = [self.place(path) for path in sorted(root.glob("**/world.json"))
                     if "locations" in json.loads(path.read_text(encoding="utf-8"))]
      ## Every world manifest, for its own sections.
      self.sections = [map_compiler.load_json(path, "world") for path in sorted(root.glob("**/world.json"))]
      ## (world, {map name: path}, {path: manifest}) of every world with encounters, moved to WORLD_FOLDER.
      self.wilds = [self.wild(path) for path in sorted(root.glob("**/world.json"))
                    if "battle" in json.loads(path.read_text(encoding="utf-8"))]
      ## (world, {map name: map}, names) of every world with events or objects.
      self.stages = [stage for path in sorted(root.glob("**/world.json")) if (stage := self.stage(path))]

   def game(self, path: Path) -> SimpleNamespace:
      """!Reads a game's scripts and compiles them once, for what the tool takes from the other manifests.
      @param path  the scripts manifest
      @return manifest, sources, the finished compile, and the request's assets, world, battle and bestiary
      """
      manifest = json.loads(path.read_text(encoding="utf-8"))
      done = self.script.compile_file(path)
      if done.errors():
         raise SystemExit(f"{path}: {done.errors()[0].message}")
      battle = None
      if "battle" in manifest:
         from battlec.combine import expression_texts
         from battlec.field import prompt_text
         battle = {
            "party_size": done.field.party_size, "items": done.inventory_names[0], "shops": done.inventory_names[1],
            "roles": [{"name": n, "id": i, "width": w, "count": c} for n, (i, w, c) in done.field.roles.items()],
            "field_effects": done.field_effects, "step_effects": done.step_effects, "eggs": done.eggs,
            "field_actions": [{**a, "question": prompt_text(a) if a["ask"] else None} for a in done.field_actions],
            "combine_methods": [{k: m[k] for k in ("name", "min", "max", "offers", "from_boxes", "records")}
                                for m in done.combine_methods],
            "expressions": [*expression_texts([m["source"] for m in done.combine_methods]), *done.eggs["texts"],
                            *done.calls["texts"]],
            "calls": done.calls}
      sources = {name: (path.parent / name).read_text(encoding="utf-8") for name in manifest["sources"]}
      world = str((path.parent / manifest["world"]).resolve()) if "world" in manifest else None
      return SimpleNamespace(
         manifest=manifest, sources=sources, done=done, folder=path.parent, battle=battle, world=world,
         bestiary=done.bestiary, assets=done.asset_keys,
         lines=[line for text in sources.values() for line in text.split("\n")
                if line.startswith(" ") and line.rstrip().endswith(";") and not line.lstrip().startswith("on_")])

   def place(self, path: Path) -> tuple[JsonDict, Path, dict[str, JsonDict], dict[str, JsonDict]]:
      """!Reads a world with the sequences of its locations' previews.
      @param path  the world manifest
      @return (world, its folder, {map name: map}, {path: sequence})
      """
      world = self.maps.load_json(path, "world")
      maps = {n: {k: v for k, v in self.maps.load_json(path.parent / rel, n).items() if k == "location"}
              for n, rel in world["maps"].items()}
      files = {}
      for location in world["locations"].values():
         for variant in location.get("preview", {}).get("sequences", []):
            source = (path.parent / variant["sequence"]).resolve()
            files[str(source)] = json.loads(source.read_text(encoding="utf-8"))
      keep = ("locations", "banner_styles", "transition", "advanced", "encounter_conditions")
      return {k: world[k] for k in keep if k in world}, path.parent.resolve(), maps, files

   def wild(self, path: Path) -> tuple[JsonDict, dict[str, str], dict[str, JsonDict]]:
      """!Reads a world with the files its encounters need.
      @param path  the world manifest
      @return (world, {map name: path}, {path: manifest}), every path below WORLD_FOLDER's parent
      """
      world = self.maps.load_json(path, "world")
      files: dict[str, JsonDict] = {}

      def add(source: Path, target: Path) -> JsonDict:
         """!Reads one file and gives it a short place."""
         files[str(target)] = self.maps.load_json(source, "file")
         return files[str(target)]

      folder = Path(WORLD_FOLDER)
      battle_path = path.parent / world["battle"]
      battle = add(battle_path, folder / "battle.json")
      add(battle_path.parent / battle["structure"], folder / "structure.json")
      world["battle"], battle["structure"] = "battle.json", "structure.json"
      if "encounter_tables" in world:
         add(path.parent / world["encounter_tables"], folder / "shared.json")
         world["encounter_tables"] = "shared.json"
      map_paths = {}
      for name, rel in world["maps"].items():
         m = add(path.parent / rel, Path(MAP_FOLDER) / f"{name}.json")
         map_paths[name] = f"{MAP_FOLDER}/{name}.json"
         files[map_paths[name]] = {k: v for k, v in m.items() if k == "encounters"}
         if "encounters" in m:
            add((path.parent / rel).parent / m["encounters"], Path(MAP_FOLDER) / f"{name}.enc.json")
            files[map_paths[name]]["encounters"] = f"{name}.enc.json"
      for manifest in files.values():   # what no check here reads
         for key in ("moves", "effects", "messages", "texts", "parties", "chart", "presenters"):
            if key in manifest:
               manifest[key] = []
         for one in manifest.get("species", []):
            for key in set(one) - {"name"}:
               del one[key]
      return {k: v for k, v in world.items() if k in WILD_KEYS}, map_paths, files

   def stage(self, path: Path) -> tuple[JsonDict, dict[str, JsonDict], JsonDict | None] | None:
      """!Reads a world with its scripts' names.
      @param path  the world manifest
      @return (world, {map name: map}, names table or None), or None for a world without events and objects
      """
      world = self.maps.load_json(path, "world")
      maps = {n: self.maps.load_json(path.parent / rel, n) for n, rel in (world.get("maps") or {}).items()}
      if not any(m.get("events") or m.get("objects") for m in maps.values()):
         return None
      for m in maps.values():   # only what the events look at
         for key in set(m) - {"chunks", "events", "objects", "area", "unpainted_events", "stacked_objects",
                              "object_view"}:
            del m[key]
         m["chunks"] = [{"at": c["at"], "cells": [[None if v is None else 0 for v in row] for row in c["cells"]]}
                        for c in m.get("chunks") or []]
      page = self.text.DEFAULT
      if "scripts" in world:
         for page_path in (path.parent.parent / "project.json", path.parent / "project.json"):
            if page_path.exists() and "codepage" in (project := json.loads(page_path.read_text(encoding="utf-8"))):
               page = self.text.load(page_path.parent / project["codepage"])
      target = (path.parent / world["scripts"]).resolve() if "scripts" in world else None
      names = self.events.load_names(target, [], self.scripts, page)
      table = None if names.scripts is None else {
         "scripts": names.scripts, "flags": names.flags, "source": names.source,
         "variables": {n: list(v) for n, v in names.variables.items()},
         "self_scripts": sorted(names.self_scripts), "waiting": sorted(names.waiting)}
      keep = {k: world[k] for k in ("maps", "vehicle_classes", "object_kinds", "step_hooks") if k in world}
      return keep, maps, table

   def page_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A code page, often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      page = copy.deepcopy(rng.choice(self.pages))
      for _ in range(0 if rng.randrange(WHOLE_ONE_IN) == 0 else rng.randint(1, MAX_DAMAGES)):
         damage(rng, page)

      def answer() -> Any:
         """!The engine's answer.
         @return codes and font span
         """
         made = self.text.CodePage(page, "page")
         return [made.glyph_codes(), made.named_codes(), list(made.font_span())]

      return {"call": "page", "page": page}, self.attempt(answer)

   def encode_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A random text on a sample code page.
      @param rng  the random source
      @return (request, answer)
      """
      page = copy.deepcopy(rng.choice(self.pages))
      page.setdefault("names", {})["star"] = [1, 2]
      page.setdefault("map", {}).setdefault("0x02", "漢")
      text = "".join(rng.choice(TEXT_PIECES) for _ in range(rng.randint(0, MAX_PIECES)))
      request: JsonDict = {"call": "encode", "page": page, "text": text, "terms": rng.choice(({}, TERMS))}
      if rng.random() < 0.5:
         request["field"] = rng.sample(["hero", "str:1", "place", "color", "Bad", "hero"], rng.randint(0, 2))
      if rng.random() < 0.5:
         request["placeholders"] = rng.sample(["user", "value", "item"], rng.randint(0, 3))
      if rng.random() < 0.2:
         request["markup"] = False

      def answer() -> Any:
         """!The engine's answer.
         @return [codes, decoded text, missing characters]
         """
         made = self.text.CodePage(page, "page")
         field = self.text.field_placeholders(request.get("field", []))
         has_field = "field" in request
         allowed = set(request.get("placeholders", [])) | (set(field) if has_field else set())
         codes = made.encode(text, "text", allowed, request["terms"],
                             known=field if has_field else self.text.PLACEHOLDERS,
                             markup=request.get("markup", True), controls=has_field)
         return [codes, made.decode(codes, field), made.missing(text)]

      return request, self.attempt(answer)

   def tree_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A world with a worlds tree and its maps, often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      world, maps = copy.deepcopy(rng.choice(self.worlds))
      for _ in range(0 if rng.randrange(WHOLE_ONE_IN) == 0 else rng.randint(1, MAX_DAMAGES)):
         part = rng.choice((world, {"worlds": world.get("worlds")}, {"maps": rng.choice(list(maps.values()))}))
         damage(rng, part)
      if rng.random() < 0.5:
         own = rng.choice(list(maps.values()))
         own[rng.choice(list(self.tree.PROPERTIES))] = rng.choice(
            ("all", "region", "fade", {"replace": ["a", "b"]}, ["a", "c"], [{"out": "white"}], 1, True))
      if rng.random() < 0.3:
         world["advanced"] = rng.choice(({"duplicate_display_names": True}, {"x": 1}, 3, {}))

      def answer() -> Any:
         """!The engine's answer.
         @return [resolved maps, rules with their sources, rule modules]
         """
         wt = self.tree
         if any(not isinstance(tag, str) for m in maps.values() if isinstance(m.get("tags"), (list, dict))
                for tag in (m["tags"] if isinstance(m["tags"], list) else m["tags"].get("replace") or [])):
            raise ValueError("a tag that is no text: both leave its refusal to the map compiler, in their own form")
         self.names.advanced(world)
         tree = wt.load_tree(world, list(maps))
         if tree is None:
            return None
         resolved = {n: wt.resolved_map(tree, n, m, Path(MAP_FOLDER) / n, Path(WORLD_FOLDER) / "world.json")
                     for n, m in maps.items()}
         wt.map_module_masks(tree, maps)
         wt.map_fades(tree, maps)
         wt.scoped_fades(tree)
         rules = {n: {k: [self.rule_value(k, v), src] for k, (v, src) in wt.resolve(tree, n, m).items()}
                  for n, m in maps.items()}
         return [resolved, rules, tree.modules]

      return {"call": "tree", "world": world, "maps": maps}, self.attempt(answer)

   def events_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A world's events, objects and step hooks, changed and often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      world, maps, table = copy.deepcopy(rng.choice(self.stages))
      for _ in range(rng.randint(0, MAX_DAMAGES)):
         self.change_event(rng, rng.choice(list(maps.values())), table)
      if rng.random() < 0.3:
         world["step_hooks"] = [rng.choice(({"name": n, "period": 4}, {"name": n, "period": 4, "phase": 0},
                                            {"name": n, "period": 3}, {"name": "a", "period": 1}, {"name": "1"}))
                                for n in rng.sample("abcd", rng.randint(0, 4))]
      if rng.random() < 0.3:
         m = rng.choice(list(maps.values()))
         parts = [{"events": m.get("events")}, {"objects": m.get("objects")}, world,
                  {k: v for k, v in m.items() if k != "chunks"}]
         damage(rng, rng.choice([p for p in parts if any(p.values())]))
      if rng.random() < 0.05:
         table = None

      def answer() -> Any:
         """!The engine's answer, by the order compile_world_events() works in.
         @return per map [area, events, warps, ranges, objects, pages, routes]; hooks; self switches
         """
         mc, ev, ob = self.maps, self.events, self.objects
         names = ev.Names() if table is None else ev.Names(
            table["scripts"], table["flags"], {n: tuple(v) for n, v in table["variables"].items()}, table["source"],
            table["self_scripts"], table["waiting"])
         order = list(maps)
         parsed = {n: ev.parse_map(n, m, order) for n, m in maps.items()}
         painted = lambda n, x, y: mc.event_cell_ok(maps[n], x, y)   # noqa: E731
         chunks = lambda n: mc.raw_chunk_positions(maps[n])   # noqa: E731
         events = ev.compile_events(order, parsed, names, painted, chunks)
         hooks = ev.compile_hooks(world.get("step_hooks"))
         objects = ob.compile_objects(order, {n: ob.parse_objects(n, m) for n, m in maps.items()}, names, painted,
                                      chunks, mc.object_kinds(world), mc.vehicle_class_names(world))
         bits = objects.pop("_self_bits")
         ev.check_ids(order, hooks, {n: o["names"] for n, o in objects.items()})
         return [{n: self.stage_value(events[n], objects[n]) for n in order}, hooks, bits]

      return {"call": "events", "world": world, "maps": maps, "names": table}, self.attempt(answer)

   def encounters_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A world's encounters, changed and often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      world, map_paths, files = copy.deepcopy(rng.choice(self.wilds))
      tables = [t for f in files.values() for t in f.get("tables", [])]
      entries = [e for t in tables for e in t.get("entries") or []]
      for _ in range(rng.randint(0, MAX_DAMAGES)):
         if tables and rng.random() < 0.5:
            rng.choice(tables)["rate"] = copy.deepcopy(rng.choice(RATES))
         elif entries:
            entry = rng.choice(entries)
            key, values = rng.choice(list(ENTRY_FIELDS.items()))
            entry[key] = copy.deepcopy(rng.choice(values))
      if rng.random() < 0.6:
         damage(rng, rng.choice([world, {"tables": tables}, *files.values()]))
      classes = [c for c in self.maps.vehicle_class_names(world) if isinstance(c, str)]

      def answer() -> Any:
         """!The engine's answer.
         @return [methods, conditions, tables, tables per map, species, shared names]
         """
         made = self.encounters.compile_encounters(world, Path(WORLD_FOLDER) / "world.json", classes,
                                                   {n: Path(p) for n, p in map_paths.items()}, [],
                                                   {Path(p): f for p, f in files.items()})
         return [[[m["name"], m["trigger"], m["vehicles"]] for m in made["methods"]], made["conditions"],
                 made["tables"], made["refs"], made["species"], made["shared"]]

      return {"call": "encounters", "world": world, "maps": map_paths, "files": files,
              "classes": classes}, self.attempt(answer)

   def parse_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A script source: a real one or random statements, often with tokens lost, doubled, swapped or replaced.
      @param rng  the random source
      @return (request, answer)
      """
      if rng.random() < SOURCE_CHANCE:
         source = rng.choice(self.sources)
      else:
         lines = [rng.choice(self.statements) for _ in range(rng.randint(1, MAX_STEPS))]
         source = "script s {\n" + "\n".join(lines) + "\n}\n"
      if rng.random() < DAMAGE_CHANCE:
         tokens = re.split(r"(\W)", source)
         for _ in range(rng.randint(1, MAX_TOKEN_CHANGES)):
            i, j = rng.randrange(len(tokens)), rng.randrange(len(tokens))
            tokens[i] = rng.choice(("", tokens[i] * 2, tokens[j], rng.choice(SCRIPT_WORDS)))
         source = "".join(tokens)

      def answer() -> Any:
         """!The engine's answer.
         @return the declarations
         """
         return [plain_node(node) for node in self.script.Parser(source, "x.cscript").file_items()]

      return {"call": "parse", "source": source, "engine": str(self.root)}, self.attempt(answer)

   def record_layout(self, rng: random.Random) -> Path:
      """!Writes a record layout file, sometimes a damaged one.
      @param rng  the random source
      @return the file
      """
      layout = {"schema": "capsule.record-layout/1", "stats": ["hp", "speed"],
                "monster_layout": {"party_size": rng.randint(1, 6), "move_slots": 2,
                                   "roles": ["species_key", "level", "stat_genes", {"custom": "ribbons", "width": 27}]}}
      if rng.random() < 0.3:
         damage(rng, layout)
      path = Path(self.layouts.name) / f"layout{rng.randrange(1 << 30)}.json"
      path.write_text(json.dumps(layout), encoding="utf-8")
      return path

   def scripts_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A game's scripts with random statements added, its manifest and sources sometimes damaged.
      @param rng  the random source
      @return (request, answer)
      """
      game = rng.choice(self.games)
      manifest, sources = copy.deepcopy(game.manifest), dict(game.sources)
      # Statements of its own mostly fit; others name what it lacks.
      own = game.lines or self.statements
      lines = [rng.choice(rng.choice((own, own, self.statements)))
               for _ in range(rng.randint(0, MAX_STEPS))]
      lines = [self.varied(rng, line) for line in lines]
      name = rng.choice(list(sources))
      scripts = re.findall(r"^script (\w+)", sources[name], re.MULTILINE) + ["added", "added", "missing"]

      def filled(pieces: tuple[str, ...], most: int) -> list[str]:
         """!Random blocks with a script and a condition put in."""
         return [rng.choice(pieces).replace("SCRIPT", rng.choice(scripts)).replace("TEST", rng.choice(SCRIPT_TESTS))
                 for _ in range(rng.randint(0, most))]

      lines += filled(SCRIPT_BLOCKS, 3)
      rng.shuffle(lines)
      added = SCRIPT_NAMES * (rng.random() < 0.8) + "script added {\n" + "\n".join(lines) + "\n}\n"
      if rng.random() < 0.4:
         place = rng.choice(sorted(game.done.map_names or ["Nowhere"]))
         added += f"map_scripts {place} {{\n" + "\n".join(filled(SCRIPT_TRIGGERS, 4)) + "\n}\n"
      sources[name] = sources[name] + "\n" + added if rng.random() < 0.7 else added
      if rng.random() < 0.1:
         tokens = re.split(r"(\W)", sources[name])
         i, j = rng.randrange(len(tokens)), rng.randrange(len(tokens))
         tokens[i] = rng.choice(("", tokens[j], rng.choice(SCRIPT_WORDS)))
         sources[name] = "".join(tokens)
      manifest.update(copy.deepcopy({k: v for k, v in SCRIPT_SETTINGS.items() if rng.random() < 0.2}))
      if "placeholders" in manifest and rng.random() < 0.9:
         manifest.setdefault("terms", copy.deepcopy(SCRIPT_SETTINGS["terms"]))
      if rng.random() < 0.1:   # the manifests it names stay: reading those is another check's work
         kept = {k: manifest.pop(k) for k in ("assets", "world", "battle", "bestiary", "save_history", "editor")
                 if k in manifest}
         damage(rng, manifest)
         manifest.update(kept)
      if rng.random() < 0.15:   # a game without battle data, its roles in a file of their own
         manifest["record_layout"] = str(self.record_layout(rng))
         if rng.random() < 0.9:
            manifest.pop("battle", None)
      page = rng.choice(self.pages)

      def answer() -> Any:
         """!The engine's answer.
         @return [errors and warnings, the bank or None with errors]
         """
         made = self.script.Compiler(manifest, game.folder, sources, game.assets, game.done.map_names,
                                     codepage=self.text.CodePage(page, "page"))
         made.world_uses, made.vehicle_names = game.done.world_uses, game.done.vehicle_names
         made.world_field = game.done.world_field
         made.run()
         # The operating system's own words differ in every language
         found = [[d.severity, re.sub("^(cannot read .*: ).*$", r"\1", d.message), d.file, d.line, d.col]
                  for d in made.diags]
         return [found, None if made.errors() else self.script_bank(made)]

      return {"call": "scripts", "engine": str(self.root), "manifest": manifest, "sources": sources, "page": page,
              "world": game.world, "battle": game.battle, "bestiary": game.bestiary,
              "assets": None if game.assets is None else {str(k): v for k, v in game.assets.items()}
              }, self.attempt(answer)

   @staticmethod
   def varied(rng: random.Random, line: str) -> str:
      """!A statement, sometimes with another number or with two of its words swapped.
      @param rng   the random source
      @param line  the statement
      @return the statement
      """
      tokens = re.split(r"(\W)", line)
      numbers = [k for k, t in enumerate(tokens) if t.isdigit()]
      if numbers and rng.random() < 0.5:
         tokens[rng.choice(numbers)] = rng.choice(EDGE_NUMBERS)
      words = [k for k, t in enumerate(tokens) if t.isidentifier()]
      if words and rng.random() < 0.1:
         i, j = rng.choice(words), rng.choice(words)
         tokens[i], tokens[j] = tokens[j], tokens[i]
      return "".join(tokens)

   @staticmethod
   def script_bank(made: Any) -> JsonDict:
      """!The bank of a finished compile, in the probe's form.
      @param made  the engine's compiler
      @return its parts by name
      """
      bank = made.result
      same = ("scripts", "names", "text", "flag_first", "flag_bytes", "var_bytes", "vars", "maps", "triggers", "deps",
              "flag_names", "var_names", "natives", "script_count", "placeholders", "name_bytes", "field_effects",
              "hatch", "calls")

      def flat(record: Any) -> list[int]:
         """!A record's numbers in one row, without its name."""
         return [n for part in record if not isinstance(part, str) for n in (part if isinstance(part, list) else [part])]

      return {**{k: bank[k] for k in same}, "code": list(bank["code"]), "uses_self": sorted(bank["uses_self"]),
              "step_effects": [flat(r) for r in bank["step_effects"]],
              "field_actions": [flat(r) for r in bank["field_actions"]],
              "refs": [flat(r) for r in bank["field_action_refs"]],
              "flight_points": [flat(r) for r in bank["flight_points"]],
              "hatch": flat(bank["hatch"]) if bank["hatch"] else None,
              "calls": flat(bank["calls"]) if bank["calls"] else None, "save_bytes": made.save_bytes(),
              "counts": sorted([k, v] for k, v in made.op_counts.items() if v)}

   def sequence_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A sequence, with random commands and often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      sequence = copy.deepcopy(rng.choice(self.sequences + [SEQUENCE]))
      tracks = [t for s in sequence["stages"] for t in s.get("tracks", [])]
      for _ in range(rng.randint(0, MAX_STEPS)):
         track = rng.choice(tracks)
         track.insert(rng.randint(0, len(track)), copy.deepcopy(rng.choice(SEQUENCE_COMMANDS)))
      for _ in range(rng.choice((0, 0, 1, 2))):
         damage(rng, sequence)
      page = rng.choice(self.pages)

      def answer() -> Any:
         """!The engine's answer.
         @return [commands, tracks, stages, combos, start, warnings]
         """
         if not containers_hold(sequence):
            raise TypeError("the tool walks texts and objects here as if they were lists")
         made = self.sequence.Compiler(sequence, codepage=self.text.CodePage(page, "page")).run()
         made.blobs()   # what no field of the engine's records can hold is no answer
         return [made.cmds, made.tracks, made.stage_recs, made.combos, made.start, made.warnings]

      return {"call": "sequence", "sequence": sequence, "page": page}, self.attempt(answer)

   def locations_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A world's locations, changed and often damaged.
      @param rng  the random source
      @return (request, answer)
      """
      world, folder, maps, files = copy.deepcopy(rng.choice(self.places))
      conditions = [c for c in world.pop("encounter_conditions", []) if isinstance(c, str)]
      names = [entry for entry in world["locations"].values() if isinstance(entry, dict)]
      if rng.random() < 0.5:
         rng.choice(names)["name"] = "".join(rng.choice(TEXT_PIECES) for _ in range(rng.randint(1, 2 * MAX_PIECES)))
      if rng.random() < 0.2:
         rng.choice(names)["name"] = names[0]["name"]
      for _ in range(rng.choice((0, 1, 2))):
         damage(rng, rng.choice((world, world, {"maps": maps})))
      page_data = rng.choice(self.pages)
      page = self.text.CodePage(page_data, "page")
      widths = {"hero": 7, "place": 12} if rng.random() < 0.5 else None

      def answer() -> Any:
         """!The engine's answer.
         @return [styles, locations, previews' conditions, location per map, transition]
         """
         codes = self.text.field_placeholders(widths or {})
         field = None if widths is None else SimpleNamespace(
            codes=codes, widths=widths,
            encode=lambda text, where: self.text.encode_field(text, where, codes, {}, codepage=page))
         made = self.locations.compile_locations(world, folder, maps, [], conditions, codepage=page, field=field)
         styles = [[s["name"], [v for tile in s["tiles"] or [] for row in tile for v in row], s["palette"], s["frames"],
                    s["slide"]] for s in made["styles"]]
         places = [[v["name"], v["codes"], v["banner"], v["rule"], v["first"], v["count"]] for v in made["locations"]]
         return [styles, places, [p["mask"] for p in made["previews"]], made["map_location"],
                 made["default_transition"]]

      return {"call": "locations", "world": world, "folder": str(folder), "maps": maps, "files": files,
              "conditions": conditions, "page": page_data, "field": widths}, self.attempt(answer)

   def section_check(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!One of a world's own sections, damaged.
      @param rng  the random source
      @return (request, answer)
      """
      name = rng.choice(list(SECTIONS))
      world = copy.deepcopy(rng.choice(SECTIONS[name] + [{k: w[k] for k in SECTION_KEYS.get(name, (name,)) if k in w}
                                                         for w in self.sections]))
      for _ in range(rng.choice((0, 1, 1, 2, 3))):
         damage(rng, world)
      if rng.random() < 0.3 and world:   # a value from another sample
         other = copy.deepcopy(rng.choice(SECTIONS[name]))
         world.update(other)
         damage(rng, world)
      request: JsonDict = {"call": "section", "section": name, "world": world, "map_names": MAP_NAMES,
                           "names": NAMES_TABLE, "objects": {"a": ["x", "y"], "b": ["z"]},
                           "items": rng.choice((None, ["seed", "berry"])),
                           "maps": {"a": ["t/grass", "u/grass", "t/door"], "b": ["u/door"]}}
      return request, self.attempt(lambda: self.section_value(name, world, request))

   def section_value(self, name: str, w: JsonDict, request: JsonDict) -> Any:
      """!The engine's answer for one section.
      @param name     the section
      @param w        the world
      @param request  the request, for the tables around it
      @return plain JSON
      """
      mc = self.maps
      names = self.events.Names(NAMES_TABLE["scripts"], NAMES_TABLE["flags"], {}, NAMES_TABLE["source"])
      if name == "vehicles":
         return [list(v.values()) for v in mc.compile_vehicle_classes(w)]
      if name in ("behaviors", "start"):   # inside compile_world(): run it up to there
         return self.world_part(name, w)
      if name == "elevations":
         return [list(e) for e in mc.compile_elevations(w)]
      if name == "clock":
         made = mc.compile_clock(w)
         return made and list(made.values())
      if name == "map_groups":
         return mc.check_map_groups(w.get("map_groups", []), MAP_NAMES)
      if name == "flight_points":
         return [list(p.values()) for p in mc.compile_flight_points(w, MAP_NAMES)]
      if name == "draw_order":
         made = mc.compile_draw_order(w)
         return made and [*made["base"], *list(made.values())[1:]]
      if name == "interactions":
         behaviors = self.world_part("behaviors", w)
         classes = [v["name"] for v in mc.compile_vehicle_classes(w)]
         return [list(r.values())[:6] for r in mc.compile_interactions(w, {b[3]: i for i, b in enumerate(behaviors)},
                                                                       classes, names)]
      if name == "spotters":
         made = mc.compile_spotters(w, names)
         return made and list(made.values())
      if name == "doors":
         maps = [{"name": n, "dictionary": d} for n, d in request["maps"].items()]
         return {n: [[k, i] for k, i, *_rest in found] for n, found in mc.compile_door_bindings(w, maps, {}).items()}
      w = dict(w, battle="battle.json")
      known, mc.plot_items = mc.plot_items, lambda _w, _base: request["items"]
      try:
         made = mc.compile_plots(w, Path("."), MAP_NAMES, {n: {"names": o} for n, o in request["objects"].items()},
                                 MAP_NAMES)
      finally:
         mc.plot_items = known
      return made and [made["engine"], [list(t.values()) for t in made["types"]],
                       [list(c.values()) for c in made["crops"]],
                       [[p["map"], p["local"], p["type"], p["start"]] for p in made["places"]], made["place_names"],
                       made["crop_ids"]]

   def world_part(self, name: str, w: JsonDict) -> Any:
      """!A section compile_world() reads itself, from a compile that is stopped right after it.
      @param name  "behaviors" or "start"
      @param w     the world
      @return the section's value
      """
      path = Path(WORLD_FOLDER) / "world.json"
      world = {"schema": "capsule.world/1", "maps": {n: f"{n}.json" for n in MAP_NAMES},
               **{k: v for k, v in w.items() if k != "extra"}}
      frames: dict[str, Any] = {}

      class Stop(Exception):
         """!Ends the compile."""

      def stop(*_args: Any) -> None:
         """!Keeps the compile's variables and ends it."""
         frames.update(sys._getframe(1).f_locals)   # pylint: disable=protected-access
         raise Stop

      hook = {"behaviors": "compile_elevations", "start": "compile_flight_points"}[name]
      known = {n: getattr(self.maps, n) for n in (hook, "compile_map")}
      setattr(self.maps, hook, stop)
      self.maps.compile_map = lambda n, *_a, **_k: {"name": n, "key": n}
      try:
         self.maps.compile_world(path, [], {path: world})
      except Stop:
         pass
      finally:
         for n, function in known.items():
            setattr(self.maps, n, function)
      if name == "start":
         return list(frames["start"])
      return [[*b, wall] for b, wall in zip(frames["behs"], frames["walls"])]

   def change_event(self, rng: random.Random, m: JsonDict, table: JsonDict | None) -> None:
      """!Gives an event, an object or a page of a map a field.
      @param rng    the random source
      @param m      the map
      @param table  the names table, or None
      @return None
      """
      scripts, flags, variables = (list(table[k]) if table else ["x"] for k in ("scripts", "flags", "variables"))
      named = {"script": scripts + ["x"], "flag": flags + ["x"], "var": variables + ["x"]}
      kind = rng.choice(("warps", "triggers", "signs", "objects", "objects", "objects"))
      items = (m if kind == "objects" else m.get("events", {})).get(kind)
      if not isinstance(items, list) or not items:
         return
      item = rng.choice(items)
      if kind == "objects" and item.get("pages") and rng.random() < 0.4:
         item = rng.choice(item["pages"])
         if rng.random() < 0.4:
            item["when"] = rng.choice(({"flag": rng.choice(named["flag"])},
                                       {"self": rng.choice(("A", "E", ["A", "C"]))},
                                       {"var": rng.choice(named["var"]), "value": rng.choice((0, 5, 70000)),
                                        "equal": rng.random() < 0.5}, {}))
      choice = rng.random()
      if choice < 0.2:
         key = rng.choice(("script", "flag") if kind == "objects" else ("script", "var", "flag"))
         item[key] = rng.choice(named[key])
      elif choice < 0.3:
         item["at"] = [rng.randint(-20, 40), rng.randint(-20, 40)]
      elif choice < 0.5 and kind == "objects":
         item["movement"] = "custom"
         steps = [rng.choice(ROUTE_STEPS) for _ in range(rng.randint(0, MAX_STEPS))]
         item["route"] = {"steps": steps + rng.choice(([], [f"set {rng.choice(named['flag'])}"])),
                          "repeat": rng.random() < 0.5, "skip": rng.random() < 0.5}
      else:
         fields = OBJECT_FIELDS if kind == "objects" else EVENT_FIELDS[kind]
         for key in rng.sample(list(fields), rng.randint(1, MAX_DAMAGES)):
            item[key] = copy.deepcopy(rng.choice(fields[key]))

   def stage_value(self, events: JsonDict, objects: JsonDict) -> list[Any]:
      """!A map's compiled events and objects in the probe's form.
      @param events   compile_events()'s entry
      @param objects  compile_objects()'s entry
      @return plain lists
      """
      moves = ("movement", "range", "route", "movement_arg", "movement_flags")
      warps = [[*t, transition, number, *origin] for t, transition, number, origin in
               zip(events["warps"], events["transitions"], events["numbers"], events["origins"])]
      record = ("sprite", "x", "y", "elevation", "facing", *moves, "motion", "options", "trigger", "script", "flag",
                "kind", "sight", "until", "pair", "self_base", "page_first", "page_count")
      page = ("flag", "var", "value", "cond", "self_mask", "fields", "sprite", "script", *moves, "facing", "trigger",
              "motion", "options")
      return [events["area"], events["events"], warps, [[i, *r] for i, r in sorted(events["ranges"].items())],
              [[int(o[k]) for k in record] for o in objects["objects"]],
              [[int(p[k]) for k in page] for p in objects["pages"]], [list(r) for r in objects["routes"]]]

   def rule_value(self, key: str, value: Any) -> Any:
      """!A resolved value in the probe's form.
      @param key    the property
      @param value  resolve()'s value
      @return plain JSON
      """
      if key != "fade_rules":
         return value
      return [[r["from"], r["to"], r["white_out"], r["white_in"], r["text"]] for r, _src in value]

   def attempt(self, answer: Callable[[], Any]) -> Any:
      """!Runs the engine's side.
      @param answer  the call
      @return {"ok": answer}, {"error": message}, or None when the engine's tool itself fails on the damage
      """
      try:
         return {"ok": json.loads(json.dumps(answer()))}
      except (self.text.TextError, self.tree.TreeError, self.names.AdvancedError, self.maps.ManifestError,
              self.events.EventError, self.encounters.ManifestError,
              self.sequence.ManifestError, self.locations.LocationError,
              self.script.ScriptError) as e:
         return {"error": str(e)}
      except Exception:   # pylint: disable=broad-except   # damage the tool has no check for
         return None


def plain_node(value: Any, key: str = "") -> Any:
   """!A parsed script part as JSON holds it: whether a word was there, not the word's token; sets in order.
   @param value  the part
   @param key    the field it is in
   @return the same part in JSON's types
   """
   if key in ("fade", "hatched", "checked"):
      return bool(value)
   if isinstance(value, dict):
      return {k: plain_node(v, k) for k, v in value.items()}
   if isinstance(value, (set, frozenset)):
      return sorted(value)
   if isinstance(value, (list, tuple)):
      return [plain_node(v) for v in value]
   return value


def containers_hold(sequence: JsonDict) -> bool:
   """!Whether a damaged sequence's tracks, flags, targets and macro parameters still are lists and objects.
   @param sequence  the manifest
   @return whether they are, or are missing
   """
   stages = sequence.get("stages")
   macros = sequence.get("macros")
   for stage in stages if isinstance(stages, list) else []:
      if isinstance(stage, dict):
         tracks = stage.get("tracks", [])
         if not (isinstance(tracks, list) and all(isinstance(t, list) for t in tracks)
                 and isinstance(stage.get("flags", []), list) and isinstance(stage.get("on", {}), dict)
                 and isinstance(stage.get("combos", []), list)):
            return False
   return all(isinstance(m.get("params", []), list) and isinstance(m.get("body", []), list)
              for m in (macros.values() if isinstance(macros, dict) else []) if isinstance(m, dict))


def without_system_words(answer: Any) -> Any:
   """!Cuts the operating system's own words off an error; every language puts them differently.
   @param answer  an answer
   @return the answer, or the error up to the unreadable file's name
   """
   if isinstance(answer, dict) and ": cannot read " in answer.get("error", ""):
      return {"error": ": ".join(answer["error"].split(": ")[:2])}
   return answer


def main() -> int:
   """!Runs every check.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Turquoise's compilers with the engine's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=2000)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--only", nargs="*", help="names of the checks to run, such as events; all without it")
   options = parser.parse_args()
   engine = Engine(options.engine.resolve())
   failed = 0

   checks = {"page": engine.page_check, "encode": engine.encode_check, "tree": engine.tree_check,
             "events": engine.events_check, "encounters": engine.encounters_check,
             "section": engine.section_check, "scripts": engine.scripts_check, "parse": engine.parse_check, "sequence": engine.sequence_check,
             "locations": engine.locations_check}

   for check in (checks[name] for name in options.only or checks):
      rng = random.Random(options.seed)
      asked = [check(rng) for _ in range(options.rounds)]
      lines = "".join(json.dumps(request, ensure_ascii=False) + "\n" for request, _answer in asked)
      done = subprocess.run([str(options.probe.resolve())], input=lines, capture_output=True, text=True,
                            encoding="utf-8", check=False)
      # JSON text may hold line separators splitlines() would break at
      answers = [json.loads(line) for line in done.stdout.split("\n") if line]
      if len(answers) != len(asked):
         print(f"{check.__name__}: the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}")
         print(json.dumps(asked[len(answers)][0], ensure_ascii=False)[:2000])
         return 1
      bad = [(q, a, b) for (q, a), b in zip(asked, answers)
             if a is not None and without_system_words(a) != without_system_words(b)]
      refused = sum(1 for _q, a in asked if a is not None and "error" in a)
      skipped = sum(1 for _q, a in asked if a is None)
      print(f"{check.__name__}: {len(asked)} asked, {refused} refused, {skipped} skipped, {len(bad)} mismatches")
      for _q, a, b in bad[:MAX_SHOWN]:
         engine_text, own_text = json.dumps(a, ensure_ascii=False), json.dumps(b, ensure_ascii=False)
         start = max(0, next((i for i, (x, y) in enumerate(zip(engine_text, own_text)) if x != y), 0) - CONTEXT)
         print(f"   engine:    {engine_text[start:start + SHOWN_LENGTH]}\n"
               f"   turquoise: {own_text[start:start + SHOWN_LENGTH]}")
      failed += len(bad)

   return 1 if failed else 0


if __name__ == "__main__":
   sys.exit(main())
