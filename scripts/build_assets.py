"""
Extracts and adapts ALL authentic assets, 3D models, textures, 29 language files,
recipes, menu JSONs, original icon.png, and Rust core tables (1,025 Pokémon species,
500 blocks, pure items, 15 fossils, Campfire Pot & Brewing recipes) for the
Cobblemon 1.8.4 Horizon port directly from the read-only reference JAR
(`Cobblemon-fabric-1.8.4+1.21.1.jar`).
"""

import json
import os
import re
import shutil
import struct
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JAR_PATH = Path(
    sys.argv[1]
    if len(sys.argv) > 1
    else os.environ.get("COBBLEMON_JAR", str(ROOT.parent / "Cobblemon-fabric-1.8.4+1.21.1.jar"))
)
MOD_DIR = ROOT / "mod"
ASSETS = MOD_DIR / "assets" / "cobblemon"
DATA = MOD_DIR / "data" / "cobblemon"
CORE_SRC = ROOT / "crates" / "cobblemon-core" / "src"

VALID_PART_RE = re.compile(r"^[a-z0-9_.-]+$")
WIN_RESERVED = {
    "con", "prn", "aux", "nul",
    *(f"com{i}" for i in range(1, 10)),
    *(f"lpt{i}" for i in range(1, 10)),
}

# Exact mapping of Fabric/Common `c:` tags used in Cobblemon 1.8.4 recipes
C_TAG_MAP = {
    "c:bones": "minecraft:bone",
    "c:bricks/normal": "minecraft:brick",
    "c:buckets/empty": "minecraft:bucket",
    "c:chains": "minecraft:chain",
    "c:chests/wooden": "minecraft:chest",
    "c:concretes": "minecraft:white_concrete",
    "c:crops/wheat": "minecraft:wheat",
    "c:drinks/milk": "minecraft:milk_bucket",
    "c:dusts/glowstone": "minecraft:glowstone_dust",
    "c:dusts/redstone": "minecraft:redstone",
    "c:dyes/black": "minecraft:black_dye",
    "c:dyes/blue": "minecraft:blue_dye",
    "c:dyes/brown": "minecraft:brown_dye",
    "c:dyes/cyan": "minecraft:cyan_dye",
    "c:dyes/gray": "minecraft:gray_dye",
    "c:dyes/green": "minecraft:green_dye",
    "c:dyes/light_blue": "minecraft:light_blue_dye",
    "c:dyes/light_gray": "minecraft:light_gray_dye",
    "c:dyes/lime": "minecraft:lime_dye",
    "c:dyes/magenta": "minecraft:magenta_dye",
    "c:dyes/orange": "minecraft:orange_dye",
    "c:dyes/pink": "minecraft:pink_dye",
    "c:dyes/purple": "minecraft:purple_dye",
    "c:dyes/red": "minecraft:red_dye",
    "c:dyes/white": "minecraft:white_dye",
    "c:dyes/yellow": "minecraft:yellow_dye",
    "c:feathers": "minecraft:feather",
    "c:fertilizers": "minecraft:bone_meal",
    "c:foods/bread": "minecraft:bread",
    "c:foods/raw_meat": ["minecraft:beef", "minecraft:porkchop", "minecraft:chicken", "minecraft:mutton"],
    "c:gems/amethyst": "minecraft:amethyst_shard",
    "c:gems/diamond": "minecraft:diamond",
    "c:gems/lapis": "minecraft:lapis_lazuli",
    "c:gems/prismarine": "minecraft:prismarine_crystals",
    "c:gems/quartz": "minecraft:quartz",
    "c:gunpowders": "minecraft:gunpowder",
    "c:honey": "minecraft:honey_bottle",
    "c:ingots/copper": "minecraft:copper_ingot",
    "c:ingots/gold": "minecraft:gold_ingot",
    "c:ingots/iron": "minecraft:iron_ingot",
    "c:ingots/netherite": "minecraft:netherite_ingot",
    "c:leathers": "minecraft:leather",
    "c:milk": "minecraft:milk_bucket",
    "c:mushrooms": ["minecraft:brown_mushroom", "minecraft:red_mushroom"],
    "c:nuggets/gold": "minecraft:gold_nugget",
    "c:nuggets/iron": "minecraft:iron_nugget",
    "c:raw_materials/gold": "minecraft:raw_gold",
    "c:rods/blaze": "minecraft:blaze_rod",
    "c:rods/wooden": "minecraft:stick",
    "c:seeds": "minecraft:wheat_seeds",
    "c:slime_balls": "minecraft:slime_ball",
    "c:storage_blocks/iron": "minecraft:iron_block",
    "c:strings": "minecraft:string",
    "c:tools/knife": "minecraft:iron_sword",
    "c:tools/shield": "minecraft:shield",
}

# Functional Cobblemon container/workstation blocks:
# block_id -> (total_slots, io_slots, gui_cols, kind)
CONTAINER_BLOCKS = {
    "healing_machine": (6, 6, 3, "healing_machine"),
    "pc": (27, 27, 9, "pc"),
    "pasture": (9, 9, 3, "pasture"),
    "fossil_analyzer": (3, 3, 3, "fossil_analyzer"),
    "restoration_tank": (3, 3, 3, "restoration_tank"),
    "monitor": (3, 3, 3, "monitor"),
    "display_case": (1, 1, 1, "display_case"),
    "campfire_pot_red": (10, 10, 5, "campfire_pot"),
    "campfire_pot_blue": (10, 10, 5, "campfire_pot"),
    "campfire_pot_green": (10, 10, 5, "campfire_pot"),
    "campfire_pot_yellow": (10, 10, 5, "campfire_pot"),
    "campfire_pot_pink": (10, 10, 5, "campfire_pot"),
    "campfire_pot_white": (10, 10, 5, "campfire_pot"),
    "campfire_pot_black": (10, 10, 5, "campfire_pot"),
    "gilded_chest": (27, 27, 9, "gilded_chest"),
    "blue_gilded_chest": (27, 27, 9, "gilded_chest"),
    "yellow_gilded_chest": (27, 27, 9, "gilded_chest"),
    "green_gilded_chest": (27, 27, 9, "gilded_chest"),
    "pink_gilded_chest": (27, 27, 9, "gilded_chest"),
    "white_gilded_chest": (27, 27, 9, "gilded_chest"),
    "black_gilded_chest": (27, 27, 9, "gilded_chest"),
}

FACING_BLOCKS = {
    "healing_machine", "pc", "pasture", "fossil_analyzer", "restoration_tank",
    "monitor", "damaged_monitor", "display_case", "lectern",
    "campfire_pot_red", "campfire_pot_blue", "campfire_pot_green",
    "campfire_pot_yellow", "campfire_pot_pink", "campfire_pot_white", "campfire_pot_black",
    "gilded_chest", "blue_gilded_chest", "yellow_gilded_chest", "green_gilded_chest",
    "pink_gilded_chest", "white_gilded_chest", "black_gilded_chest",
}

NON_OCCLUDING_HINTS = (
    "apricorn", "berry", "mint", "flower", "sapling", "pot", "potted",
    "healing_machine", "pc", "pasture", "fossil", "restoration", "monitor",
    "display", "chest", "campfire", "tumblestone", "cluster", "bud", "medicinal",
    "vivichoke", "galarica", "revival_herb", "energy_root", "big_root",
    "potion", "heal", "antidote", "awakening", "elixir", "ether", "remedy",
    "stairs", "slab", "wall", "fence", "door", "trapdoor", "button",
    "pressure_plate", "sign", "lantern", "torch", "leaves", "glass",
    "bar", "chain", "cake", "pie", "plush", "statue", "lectern", "incense",
    "sac", "honey", "litter", "vines", "kelp", "lily", "mushroom", "shrub",
    "fern", "grass", "crop", "seed", "bulb", "powder", "policy", "herb",
    "calcium", "carbos", "iron", "protein", "zinc", "hp_up", "pp_up",
)


def is_valid_rel_path(rel: str) -> bool:
    for part in rel.split("/"):
        if not part or part.endswith(".") or not VALID_PART_RE.match(part):
            return False
        stem = part.split(".")[0]
        if stem in WIN_RESERVED:
            return False
    return True


def write_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def write_bytes(path: Path, data: bytes):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def read_utf8_constants(data: bytes) -> list[str]:
    if data[:4] != b"\xca\xfe\xba\xbe":
        return []
    cp_count = struct.unpack(">H", data[8:10])[0]
    pos = 10
    strings = []
    i = 1
    while i < cp_count and pos < len(data):
        tag = data[pos]
        pos += 1
        if tag == 1:
            length = struct.unpack(">H", data[pos:pos + 2])[0]
            pos += 2
            strings.append(data[pos:pos + length].decode("utf-8", errors="ignore"))
            pos += length
        elif tag in (3, 4, 9, 10, 11, 12, 17, 18):
            pos += 4
        elif tag in (5, 6):
            pos += 8
            i += 1
        elif tag in (7, 8, 16, 19, 20):
            pos += 2
        elif tag == 15:
            pos += 3
        else:
            break
        i += 1
    return strings


def choose_template(block_id: str, bs_data: dict) -> tuple[str, str]:
    """Return (vanilla_template, state_kind) for a Cobblemon block."""
    if block_id.endswith("_stairs"):
        return ("minecraft:stone_stairs", "stairs")
    if block_id.endswith("_slab"):
        return ("minecraft:stone_slab", "slab")
    if block_id.endswith("_wall"):
        return ("minecraft:cobblestone_wall", "wall")
    if block_id.endswith("_fence_gate"):
        return ("minecraft:oak_fence_gate", "fence_gate")
    if block_id.endswith("_fence"):
        return ("minecraft:oak_fence", "multipart")
    if block_id.endswith("_door"):
        return ("minecraft:oak_door", "door")
    if block_id.endswith("_trapdoor"):
        return ("minecraft:oak_trapdoor", "trapdoor")
    if block_id.endswith("_button"):
        return ("minecraft:oak_button", "button")
    if block_id.endswith("_pressure_plate"):
        return ("minecraft:oak_pressure_plate", "pressure_plate")
    if block_id.endswith("_log") or block_id.endswith("_wood") or block_id.endswith("_pillar"):
        return ("minecraft:oak_log", "axis")
    if block_id.endswith("_leaves"):
        return ("minecraft:oak_leaves", "none")
    if block_id.endswith("_planks"):
        return ("minecraft:oak_planks", "none")
    if block_id.endswith("_ore"):
        return ("minecraft:iron_ore", "none")
    if block_id in FACING_BLOCKS:
        return ("minecraft:carved_pumpkin", "facing")
    if "variants" in bs_data and isinstance(bs_data["variants"], dict):
        keys = set()
        for k in bs_data["variants"]:
            for p in k.split(","):
                if "=" in p:
                    keys.add(p.split("=", 1)[0])
        if keys == {"axis"}:
            return ("minecraft:oak_log", "axis")
        if "facing" in keys and len(keys) <= 2:
            return ("minecraft:carved_pumpkin", "facing")
    if any(k in block_id for k in ("sapling", "flower", "mint", "herb", "berry", "seed", "crop")):
        return ("minecraft:oak_planks", "none")
    return ("minecraft:stone", "none")


def extract_first_model_entry(bs_data: dict, block_id: str) -> dict:
    if "variants" in bs_data and bs_data["variants"]:
        variants = bs_data["variants"]
        for pref in ("", "axis=y", "facing=north", "age=3", "age=2", "age=0", "stage=3", "stage=0"):
            if pref in variants:
                v = variants[pref]
                entry = v[0] if isinstance(v, list) else v
                if isinstance(entry, dict) and "model" in entry:
                    return dict(entry)
        for v in variants.values():
            entry = v[0] if isinstance(v, list) else v
            if isinstance(entry, dict) and "model" in entry:
                return dict(entry)
    if "multipart" in bs_data and bs_data["multipart"]:
        for part in bs_data["multipart"]:
            ap = part.get("apply")
            if isinstance(ap, list) and ap and isinstance(ap[0], dict) and "model" in ap[0]:
                return dict(ap[0])
            if isinstance(ap, dict) and "model" in ap:
                return dict(ap)
    return {"model": f"cobblemon:block/{block_id}"}


def project_blockstate(bs_data: dict, state_kind: str, block_id: str) -> dict:
    if state_kind in ("stairs", "slab", "wall", "door", "trapdoor", "fence_gate", "multipart", "button", "pressure_plate"):
        # Verify it's compatible; for safety if multipart or standard variants match vanilla, keep as-is
        return bs_data

    if state_kind == "axis":
        variants = bs_data.get("variants") or {}
        out = {}
        for axis in ("x", "y", "z"):
            chosen = None
            for k, v in variants.items():
                parts = dict(p.split("=", 1) for p in k.split(",") if "=" in p)
                if parts.get("axis") == axis:
                    chosen = dict(v[0] if isinstance(v, list) else v)
                    break
            if chosen is None:
                base = extract_first_model_entry(bs_data, block_id)
                if axis == "x":
                    base["x"] = 90
                    base["y"] = 90
                elif axis == "z":
                    base["x"] = 90
                chosen = base
            out[f"axis={axis}"] = chosen
        return {"variants": out}

    if state_kind == "facing":
        variants = bs_data.get("variants") or {}
        out = {}
        default_y = {"north": 0, "east": 90, "south": 180, "west": 270}
        for face in ("north", "east", "south", "west"):
            chosen = None
            for k, v in variants.items():
                parts = dict(p.split("=", 1) for p in k.split(",") if "=" in p)
                if parts.get("facing") == face:
                    chosen = dict(v[0] if isinstance(v, list) else v)
                    break
            if chosen is None:
                base = extract_first_model_entry(bs_data, block_id)
                y = default_y[face]
                if y:
                    base["y"] = y
                chosen = base
            out[f"facing={face}"] = chosen
        return {"variants": out}

    base = extract_first_model_entry(bs_data, block_id)
    return {"variants": {"": base}}


def sanitize_model(data: dict) -> dict:
    data = json.loads(json.dumps(data))
    data.pop("loader", None)
    data.pop("overrides", None)

    rt = data.get("render_type")
    if isinstance(rt, str) and rt.startswith("minecraft:"):
        data["render_type"] = rt[len("minecraft:"):]
    if data.get("render_type") == "cutout_mipped":
        data["render_type"] = "cutout"

    if "display" in data and isinstance(data["display"], dict):
        allowed = {
            "thirdperson_righthand", "thirdperson_lefthand",
            "firstperson_righthand", "firstperson_lefthand",
            "gui", "head", "ground", "fixed",
        }
        data["display"] = {k: v for k, v in data["display"].items() if k in allowed}

    if "textures" in data and isinstance(data["textures"], dict):
        tex_fixes = {
            "cobblemon:blocks/crops/white_mint": "cobblemon:block/crops/white_mint",
            "cobblemon:orb_life": "cobblemon:block/decorative/orb_life",
            "cobblemon:item/held_items/terrain_extruder": "cobblemon:item/held_items/terrain_extender",
        }
        for tk, tv in list(data["textures"].items()):
            if isinstance(tv, str) and tv in tex_fixes:
                data["textures"][tk] = tex_fixes[tv]

    if "elements" in data and isinstance(data["elements"], list):
        for elem in data["elements"]:
            faces = elem.get("faces")
            if isinstance(faces, dict):
                clean_faces = {}
                for fk, fv in faces.items():
                    if isinstance(fv, dict):
                        uv = fv.get("uv")
                        if isinstance(uv, list) and len(uv) == 4 and uv[0] == uv[2] and uv[1] == uv[3]:
                            continue
                        clean_faces[fk] = fv
                elem["faces"] = clean_faces
    return data


def load_cobblemon_item_tags(jar: zipfile.ZipFile, names: list[str]) -> dict[str, list[str]]:
    raw_tags: dict[str, list[str]] = {}
    prefix = "data/cobblemon/tags/item/"
    for n in names:
        if n.startswith(prefix) and n.endswith(".json"):
            tag_name = "cobblemon:" + n[len(prefix):-5]
            try:
                d = json.loads(jar.read(n).decode("utf-8"))
                vals = []
                for v in d.get("values", []):
                    if isinstance(v, str):
                        vals.append(v)
                    elif isinstance(v, dict) and "id" in v:
                        vals.append(v["id"])
                raw_tags[tag_name] = vals
            except Exception:
                pass

    resolved: dict[str, list[str]] = {}

    def expand(tag_name: str, seen: set[str]) -> list[str]:
        if tag_name in resolved:
            return resolved[tag_name]
        if tag_name in seen:
            return []
        seen = seen | {tag_name}
        out = []
        for entry in raw_tags.get(tag_name, []):
            if entry.startswith("#"):
                sub = entry[1:]
                if sub in raw_tags:
                    out.extend(expand(sub, seen))
                elif sub in C_TAG_MAP:
                    m = C_TAG_MAP[sub]
                    out.extend(m if isinstance(m, list) else [m])
                elif sub.startswith("minecraft:"):
                    out.append(entry)
            else:
                out.append(entry)
        dedup = list(dict.fromkeys(out))
        resolved[tag_name] = dedup
        return dedup

    for t in list(raw_tags.keys()):
        expand(t, set())
    return resolved


def is_known_item(it: str, valid_ids: set[str]) -> bool:
    if it.startswith("#minecraft:") or it.startswith("minecraft:"):
        return True
    if it.startswith("cobblemon:"):
        return it[len("cobblemon:"):] in valid_ids
    return False


def resolve_ingredient(ing, valid_ids: set[str], cobble_tags: dict[str, list[str]]):
    if isinstance(ing, str):
        return ing if is_known_item(ing, valid_ids) else None
    if isinstance(ing, list):
        out = []
        for sub in ing:
            r = resolve_ingredient(sub, valid_ids, cobble_tags)
            if r is None:
                continue
            if isinstance(r, list):
                out.extend(r)
            else:
                out.append(r)
        dedup = list(dict.fromkeys(out))
        if not dedup:
            return None
        return dedup[0] if len(dedup) == 1 else dedup
    if isinstance(ing, dict):
        if "item" in ing:
            it = ing["item"]
            return it if is_known_item(it, valid_ids) else None
        if "tag" in ing:
            tag = ing["tag"]
            if tag in C_TAG_MAP:
                return C_TAG_MAP[tag]
            if tag in cobble_tags:
                items = [x for x in cobble_tags[tag] if is_known_item(x, valid_ids)]
                if not items:
                    return None
                return items[0] if len(items) == 1 else items
            if tag.startswith("minecraft:"):
                return f"#{tag}"
            return None
    return None


def resolve_result_item(res, valid_ids: set[str]):
    if isinstance(res, str):
        return (res, 1) if is_known_item(res, valid_ids) else None
    if isinstance(res, dict):
        rid = res.get("id") or res.get("item")
        if not rid or not is_known_item(rid, valid_ids):
            return None
        cnt = int(res.get("count", 1))
        return (rid, max(1, min(cnt, 64)))
    return None


def convert_vanilla_recipe(rdata: dict, valid_ids: set[str], cobble_tags: dict[str, list[str]]):
    rtype = rdata.get("type", "")
    if rtype == "minecraft:crafting_shaped":
        pattern = rdata.get("pattern")
        key = rdata.get("key")
        res = resolve_result_item(rdata.get("result"), valid_ids)
        if not pattern or not key or res is None:
            return None
        new_key = {}
        for k, v in key.items():
            rv = resolve_ingredient(v, valid_ids, cobble_tags)
            if rv is None:
                return None
            new_key[k] = rv
        return {
            "type": "minecraft:crafting_shaped",
            "pattern": pattern,
            "key": new_key,
            "result": {"id": res[0], "count": res[1]},
        }

    if rtype == "minecraft:crafting_shapeless":
        ings = rdata.get("ingredients")
        res = resolve_result_item(rdata.get("result"), valid_ids)
        if not ings or res is None:
            return None
        new_ings = []
        for v in ings:
            rv = resolve_ingredient(v, valid_ids, cobble_tags)
            if rv is None:
                return None
            new_ings.append(rv)
        return {
            "type": "minecraft:crafting_shapeless",
            "ingredients": new_ings,
            "result": {"id": res[0], "count": res[1]},
        }

    if rtype in ("minecraft:smelting", "minecraft:blasting", "minecraft:smoking", "minecraft:campfire_cooking"):
        ing = resolve_ingredient(rdata.get("ingredient"), valid_ids, cobble_tags)
        res = resolve_result_item(rdata.get("result"), valid_ids)
        if ing is None or res is None:
            return None
        return {
            "type": rtype,
            "ingredient": ing,
            "result": {"id": res[0], "count": res[1]},
            "experience": float(rdata.get("experience", 0.1)),
            "cookingtime": int(rdata.get("cookingtime", 200)),
        }

    if rtype == "minecraft:stonecutting":
        ing = resolve_ingredient(rdata.get("ingredient"), valid_ids, cobble_tags)
        res = resolve_result_item(rdata.get("result"), valid_ids)
        if ing is None or res is None:
            return None
        return {
            "type": "minecraft:stonecutting",
            "ingredient": ing,
            "result": {"id": res[0], "count": res[1]},
        }

    if rtype == "minecraft:smithing_transform":
        tpl = resolve_ingredient(rdata.get("template"), valid_ids, cobble_tags)
        base = resolve_ingredient(rdata.get("base"), valid_ids, cobble_tags)
        add = resolve_ingredient(rdata.get("addition"), valid_ids, cobble_tags)
        res = resolve_result_item(rdata.get("result"), valid_ids)
        if tpl is None or base is None or add is None or res is None:
            return None
        return {
            "type": "minecraft:smithing_transform",
            "template": tpl,
            "base": base,
            "addition": add,
            "result": {"id": res[0], "count": res[1]},
        }

    return None


def pick_item_template(iid: str) -> str:
    if iid.endswith("_rod"):
        return "minecraft:fishing_rod"
    if iid.endswith("_berry") or iid.endswith("_candy") or iid.endswith("_cookie") or iid.endswith("_malasada") or iid.endswith("_cone") or iid.endswith("_puff") or iid.endswith("_doughnut") or iid.endswith("_cake") or iid.endswith("_bread") or iid.endswith("_tea") or iid.endswith("_juice") or iid.endswith("_brew") or iid.endswith("_milk") or iid.endswith("_soda") or iid.endswith("_water") or iid.endswith("_lemonade") or iid.endswith("_tail"):
        return "minecraft:apple"
    if iid.endswith("_ball"):
        return "minecraft:snowball"
    if iid.endswith("_potion") or iid == "potion" or iid.endswith("_heal") or iid in ("antidote", "awakening", "full_restore", "elixir", "max_elixir", "ether", "max_ether", "medicinal_brew", "remedy", "fine_remedy", "superb_remedy"):
        return "minecraft:glass_bottle"
    if iid.startswith("pokedex"):
        return "minecraft:book"
    if iid.endswith("_boots"):
        return "minecraft:iron_boots"
    if iid.endswith("_helmet"):
        return "minecraft:iron_helmet"
    if iid.endswith("_sword"):
        return "minecraft:iron_sword"
    return "minecraft:iron_ingot"


def rust_escape(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"')


def extract_species(jar: zipfile.ZipFile, names: list[str]) -> list[dict]:
    species_list = []
    for n in sorted(names):
        if not (n.startswith("data/cobblemon/species/") and n.endswith(".json")):
            continue
        try:
            d = json.loads(jar.read(n).decode("utf-8"))
        except Exception:
            continue
        dex = int(d.get("nationalPokedexNumber", 0))
        if dex <= 0:
            continue
        sp_id = n.split("/")[-1][:-5].lower()
        name = str(d.get("name", sp_id.title()))
        ptype = str(d.get("primaryType", "normal")).lower()
        stype = str(d.get("secondaryType", "")).lower() if d.get("secondaryType") else ""
        bs = d.get("baseStats") or {}
        hp = int(bs.get("hp", 50))
        atk = int(bs.get("attack", 50))
        dfn = int(bs.get("defence", 50))
        spa = int(bs.get("special_attack", 50))
        spd = int(bs.get("special_defence", 50))
        spe = int(bs.get("speed", 50))
        catch_rate = int(d.get("catchRate", 45))
        base_exp = int(d.get("baseExperienceYield", 64))

        evo_level = 0
        evo_target = ""
        evo_item = ""
        evo_item_target = ""
        for ev in d.get("evolutions", []) or []:
            if not isinstance(ev, dict):
                continue
            variant = ev.get("variant", "")
            result_raw = str(ev.get("result", "")).split()[0].lower()
            if not result_raw:
                continue
            if variant == "level_up" and not evo_target:
                lvl = 0
                for req in ev.get("requirements", []) or []:
                    if isinstance(req, dict) and req.get("variant") == "level":
                        lvl = int(req.get("minLevel", 16))
                if lvl > 0:
                    evo_level = lvl
                    evo_target = result_raw
            elif variant == "item_interact" and not evo_item:
                req_ctx = ev.get("requiredContext", "")
                if isinstance(req_ctx, str) and req_ctx:
                    evo_item = req_ctx if ":" in req_ctx else f"cobblemon:{req_ctx}"
                    evo_item_target = result_raw

        species_list.append({
            "dex": dex,
            "id": sp_id,
            "name": name,
            "ptype": ptype,
            "stype": stype,
            "hp": hp,
            "atk": atk,
            "def": dfn,
            "spa": spa,
            "spd": spd,
            "spe": spe,
            "catch_rate": catch_rate,
            "base_exp": base_exp,
            "evo_level": evo_level,
            "evo_target": evo_target,
            "evo_item": evo_item,
            "evo_item_target": evo_item_target,
        })
    species_list.sort(key=lambda x: (x["dex"], x["id"]))
    return species_list


def main():
    if not JAR_PATH.exists():
        raise SystemExit(f"Cobblemon JAR not found: {JAR_PATH}")

    # Clean generated asset & data directories (keep mod/src, Cargo.toml, horizon-mod.toml)
    for d in (ASSETS, DATA):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)
    CORE_SRC.mkdir(parents=True, exist_ok=True)

    with zipfile.ZipFile(JAR_PATH, "r") as jar:
        names = jar.namelist()
        name_set = set(names)

        # 1. Exact original Cobblemon icon.png (128x128 PNG)
        write_bytes(MOD_DIR / "icon.png", jar.read("assets/cobblemon/icon_cobblemon.png"))

        # 2. All 29 original language files
        lang_count = 0
        en_us = {}
        for n in names:
            if n.startswith("assets/cobblemon/lang/") and n.endswith(".json"):
                rel = n[len("assets/cobblemon/"):]
                raw = jar.read(n)
                write_bytes(ASSETS / rel, raw)
                lang_count += 1
                if n.endswith("/en_us.json"):
                    en_us = json.loads(raw.decode("utf-8"))
        print(f"Copied {lang_count} language files.")

        # 3. Copy authentic textures needed for blocks, items, GUIs, berries, poke_balls, fossils
        tex_prefixes = (
            "assets/cobblemon/textures/block/",
            "assets/cobblemon/textures/item/",
            "assets/cobblemon/textures/gui/",
            "assets/cobblemon/textures/berries/",
            "assets/cobblemon/textures/poke_balls/",
            "assets/cobblemon/textures/fossils/",
        )
        tex_count = 0
        for n in names:
            if n.startswith(tex_prefixes) and (n.endswith(".png") or n.endswith(".png.mcmeta")):
                rel = n[len("assets/cobblemon/"):]
                if is_valid_rel_path(rel):
                    write_bytes(ASSETS / rel, jar.read(n))
                    tex_count += 1
        print(f"Copied {tex_count} authentic textures.")

        # 4. Copy and sanitize all block & item models
        model_count = 0
        for n in names:
            if n.startswith("assets/cobblemon/models/") and n.endswith(".json"):
                rel = n[len("assets/cobblemon/"):]
                if not is_valid_rel_path(rel):
                    continue
                try:
                    mdata = json.loads(jar.read(n).decode("utf-8"))
                    write_json(ASSETS / rel, sanitize_model(mdata))
                    model_count += 1
                except Exception:
                    pass
        print(f"Sanitized and copied {model_count} models.")

        # 5. Determine exact authentic Blocks & Pure Items from JAR ground truth
        bs_files = sorted(
            n for n in names
            if n.startswith("assets/cobblemon/blockstates/") and n.endswith(".json") and n.count("/") == 3
        )
        block_ids = sorted(n.split("/")[-1][:-5] for n in bs_files)
        block_set = set(block_ids)

        # Item IDs from CobblemonItems.class + en_us.json + recipes + tags
        class_item_strs = set()
        if "com/cobblemon/mod/common/CobblemonItems.class" in name_set:
            class_item_strs = set(
                s for s in read_utf8_constants(jar.read("com/cobblemon/mod/common/CobblemonItems.class"))
                if re.match(r"^[a-z][a-z0-9_]{1,60}$", s)
            )
        lang_items = set(
            k[len("item.cobblemon."):]
            for k in en_us
            if k.startswith("item.cobblemon.") and "." not in k[len("item.cobblemon."):]
        )
        ref_items = set()
        for n in names:
            if (n.startswith("data/cobblemon/recipe/") or n.startswith("data/cobblemon/tags/item/")) and n.endswith(".json"):
                txt = jar.read(n).decode("utf-8", errors="ignore")
                for m in re.findall(r"cobblemon:([a-z0-9_]+)", txt):
                    ref_items.add(m)
        im_top_ids = set(
            n.split("/")[-1][:-5]
            for n in names
            if n.startswith("assets/cobblemon/models/item/") and n.endswith(".json") and n.count("/") == 4
        )
        # Authentic pure items: in item models AND referenced by CobblemonItems/lang/recipes/tags, not a block, not internal _model/_cast/_marker
        pure_item_ids = sorted(
            iid for iid in im_top_ids
            if iid not in block_set
            and not iid.endswith("_model")
            and not iid.endswith("_cast")
            and not iid.endswith("_marker")
            and (iid in class_item_strs or iid in lang_items or iid in ref_items)
        )
        valid_ids = block_set | set(pure_item_ids)
        print(f"Identified {len(block_ids)} Cobblemon blocks and {len(pure_item_ids)} pure Cobblemon items.")

        # 6. Project blockstates and write Horizon 26.3 items/<id>.json for blocks
        block_specs = []
        for bid in block_ids:
            bs_path = f"assets/cobblemon/blockstates/{bid}.json"
            bs_data = json.loads(jar.read(bs_path).decode("utf-8"))
            tpl, state_kind = choose_template(bid, bs_data)
            proj = project_blockstate(bs_data, state_kind, bid)
            write_json(ASSETS / "blockstates" / f"{bid}.json", proj)

            # Ensure item model & items/<bid>.json exist
            if f"assets/cobblemon/models/item/{bid}.json" in name_set:
                item_model_ref = f"cobblemon:item/{bid}"
            else:
                first_m = extract_first_model_entry(proj, bid).get("model", f"cobblemon:block/{bid}")
                item_model_ref = first_m
            write_json(
                ASSETS / "items" / f"{bid}.json",
                {"model": {"type": "minecraft:model", "model": item_model_ref}},
            )
            non_occ = any(h in bid for h in NON_OCCLUDING_HINTS) or state_kind != "none"
            block_specs.append((bid, tpl, non_occ))

        # 7. Write Horizon 26.3 items/<id>.json for pure items
        item_specs = []
        for iid in pure_item_ids:
            write_json(
                ASSETS / "items" / f"{iid}.json",
                {"model": {"type": "minecraft:model", "model": f"cobblemon:item/{iid}"}},
            )
            item_specs.append((iid, pick_item_template(iid)))

        # 8. Write menu JSONs for all functional Cobblemon container blocks
        for bid, (total_slots, _io, _cols, _kind) in sorted(CONTAINER_BLOCKS.items()):
            if bid in block_set:
                write_json(DATA / "horizon" / "menu" / f"{bid}.json", {"slots": total_slots})

        # 9. Load all Cobblemon item tags & convert recipes
        cobble_tags = load_cobblemon_item_tags(jar, names)
        vanilla_rec_count = 0
        campfire_recipes = []
        brewing_recipes = []

        for n in sorted(names):
            if not (n.startswith("data/cobblemon/recipe/") and n.endswith(".json")):
                continue
            try:
                rdata = json.loads(jar.read(n).decode("utf-8"))
            except Exception:
                continue
            rtype = rdata.get("type", "")

            if rtype.startswith("minecraft:"):
                conv = convert_vanilla_recipe(rdata, valid_ids, cobble_tags)
                if conv is not None:
                    rel = n[len("data/cobblemon/"):]
                    if is_valid_rel_path(rel):
                        write_json(DATA / rel, conv)
                        vanilla_rec_count += 1
                continue

            if rtype in ("cobblemon:cooking_pot", "cobblemon:cooking_pot_shapeless"):
                res = resolve_result_item(rdata.get("result"), valid_ids)
                if res is None:
                    continue
                ings = []
                ok = True
                if rtype == "cobblemon:cooking_pot":
                    key = rdata.get("key") or {}
                    pattern = rdata.get("pattern") or []
                    for row in pattern:
                        for ch in row:
                            if ch == " ":
                                continue
                            rv = resolve_ingredient(key.get(ch), valid_ids, cobble_tags)
                            if rv is None:
                                ok = False
                                break
                            it = rv[0] if isinstance(rv, list) else rv
                            if it.startswith("#"):
                                ok = False
                                break
                            ings.append(it)
                        if not ok:
                            break
                else:
                    for v in rdata.get("ingredients") or []:
                        rv = resolve_ingredient(v, valid_ids, cobble_tags)
                        if rv is None:
                            ok = False
                            break
                        it = rv[0] if isinstance(rv, list) else rv
                        if it.startswith("#"):
                            ok = False
                            break
                        ings.append(it)
                if ok and ings:
                    campfire_recipes.append((ings, res[0], res[1]))

            elif rtype == "cobblemon:brewing_stand":
                bottle = resolve_ingredient(rdata.get("bottle"), valid_ids, cobble_tags)
                inp = resolve_ingredient(rdata.get("input"), valid_ids, cobble_tags)
                res = resolve_result_item(rdata.get("result"), valid_ids)
                if bottle and inp and res:
                    b_it = bottle[0] if isinstance(bottle, list) else bottle
                    i_it = inp[0] if isinstance(inp, list) else inp
                    if not b_it.startswith("#") and not i_it.startswith("#"):
                        brewing_recipes.append((b_it, i_it, res[0], res[1]))

        print(f"Converted {vanilla_rec_count} Horizon 26.3 vanilla recipes.")
        print(f"Extracted {len(campfire_recipes)} Campfire Pot recipes & {len(brewing_recipes)} Brewing Stand recipes.")

        # 10. Extract all 15 authentic Fossils
        fossils = []
        for n in sorted(names):
            if n.startswith("data/cobblemon/fossils/") and n.endswith(".json"):
                d = json.loads(jar.read(n).decode("utf-8"))
                res_sp = str(d.get("result", "")).split()[0].lower()
                flist = [str(x) for x in (d.get("fossils") or []) if isinstance(x, str)]
                if res_sp and flist:
                    fossils.append((res_sp, flist))
        print(f"Extracted {len(fossils)} Fossil revival recipes.")

        # 11. Extract all 1,025 authentic Pokémon species
        species_list = extract_species(jar, names)
        print(f"Extracted {len(species_list)} Pokémon species.")

        # 12. Generate crates/cobblemon-core/src/catalog_gen.rs
        cat_lines = [
            "//! Auto-generated exact catalog of Cobblemon 1.8.4 blocks, items, and containers.",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct BlockDef {",
            "    pub id: &'static str,",
            "    pub template: &'static str,",
            "    pub non_occluding: bool,",
            "}",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct ItemDef {",
            "    pub id: &'static str,",
            "    pub template: &'static str,",
            "}",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct ContainerDef {",
            "    pub block_id: &'static str,",
            "    pub total_slots: usize,",
            "    pub io_slots: usize,",
            "    pub gui_cols: usize,",
            "    pub kind: &'static str,",
            "}",
            "",
            "pub const BLOCKS: &[BlockDef] = &[",
        ]
        for bid, tpl, non_occ in block_specs:
            cat_lines.append(
                f'    BlockDef {{ id: "{bid}", template: "{tpl}", non_occluding: {"true" if non_occ else "false"} }},'
            )
        cat_lines.append("];")
        cat_lines.append("")
        cat_lines.append("pub const PURE_ITEMS: &[ItemDef] = &[")
        for iid, itpl in item_specs:
            cat_lines.append(f'    ItemDef {{ id: "{iid}", template: "{itpl}" }},')
        cat_lines.append("];")
        cat_lines.append("")
        cat_lines.append("pub const CONTAINERS: &[ContainerDef] = &[")
        for bid, (ts, io, cols, kind) in sorted(CONTAINER_BLOCKS.items()):
            if bid in block_set:
                cat_lines.append(
                    f'    ContainerDef {{ block_id: "{bid}", total_slots: {ts}, io_slots: {io}, gui_cols: {cols}, kind: "{kind}" }},'
                )
        cat_lines.append("];")
        (CORE_SRC / "catalog_gen.rs").write_text("\n".join(cat_lines) + "\n", encoding="utf-8")

        # 13. Generate crates/cobblemon-core/src/species_gen.rs
        sp_lines = [
            "//! Auto-generated exact catalog of all 1,025 Cobblemon 1.8.4 Pokémon species.",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct SpeciesDef {",
            "    pub dex: u16,",
            "    pub id: &'static str,",
            "    pub name: &'static str,",
            "    pub primary_type: &'static str,",
            "    pub secondary_type: &'static str,",
            "    pub hp: u16,",
            "    pub atk: u16,",
            "    pub def: u16,",
            "    pub spa: u16,",
            "    pub spd: u16,",
            "    pub spe: u16,",
            "    pub catch_rate: u16,",
            "    pub base_exp: u16,",
            "    pub evo_level: u8,",
            "    pub evo_target: &'static str,",
            "    pub evo_item: &'static str,",
            "    pub evo_item_target: &'static str,",
            "}",
            "",
            "pub const SPECIES: &[SpeciesDef] = &[",
        ]
        for s in species_list:
            sp_lines.append(
                f'    SpeciesDef {{ dex: {s["dex"]}, id: "{rust_escape(s["id"])}", name: "{rust_escape(s["name"])}", '
                f'primary_type: "{rust_escape(s["ptype"])}", secondary_type: "{rust_escape(s["stype"])}", '
                f'hp: {s["hp"]}, atk: {s["atk"]}, def: {s["def"]}, spa: {s["spa"]}, spd: {s["spd"]}, spe: {s["spe"]}, '
                f'catch_rate: {s["catch_rate"]}, base_exp: {s["base_exp"]}, '
                f'evo_level: {s["evo_level"]}, evo_target: "{rust_escape(s["evo_target"])}", '
                f'evo_item: "{rust_escape(s["evo_item"])}", evo_item_target: "{rust_escape(s["evo_item_target"])}" }},'
            )
        sp_lines.append("];")
        (CORE_SRC / "species_gen.rs").write_text("\n".join(sp_lines) + "\n", encoding="utf-8")

        # 14. Generate crates/cobblemon-core/src/recipes_gen.rs
        rec_lines = [
            "//! Auto-generated Cobblemon 1.8.4 Campfire Pot, Brewing Stand, and Fossil Revival recipes.",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct CampfireRecipe {",
            "    pub inputs: &'static [&'static str],",
            "    pub output: &'static str,",
            "    pub count: u8,",
            "}",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct BrewingRecipe {",
            "    pub bottle: &'static str,",
            "    pub reagent: &'static str,",
            "    pub output: &'static str,",
            "    pub count: u8,",
            "}",
            "",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
            "pub struct FossilRecipe {",
            "    pub species_id: &'static str,",
            "    pub fossils: &'static [&'static str],",
            "}",
            "",
            "pub const CAMPFIRE_RECIPES: &[CampfireRecipe] = &[",
        ]
        for ings, out_id, cnt in campfire_recipes:
            in_str = ", ".join(f'"{rust_escape(i)}"' for i in ings)
            rec_lines.append(
                f'    CampfireRecipe {{ inputs: &[{in_str}], output: "{rust_escape(out_id)}", count: {cnt} }},'
            )
        rec_lines.append("];")
        rec_lines.append("")
        rec_lines.append("pub const BREWING_RECIPES: &[BrewingRecipe] = &[")
        for b_it, i_it, out_id, cnt in brewing_recipes:
            rec_lines.append(
                f'    BrewingRecipe {{ bottle: "{rust_escape(b_it)}", reagent: "{rust_escape(i_it)}", output: "{rust_escape(out_id)}", count: {cnt} }},'
            )
        rec_lines.append("];")
        rec_lines.append("")
        rec_lines.append("pub const FOSSIL_RECIPES: &[FossilRecipe] = &[")
        for sp_id, flist in fossils:
            f_str = ", ".join(f'"{rust_escape(f)}"' for f in flist)
            rec_lines.append(
                f'    FossilRecipe {{ species_id: "{rust_escape(sp_id)}", fossils: &[{f_str}] }},'
            )
        rec_lines.append("];")
        (CORE_SRC / "recipes_gen.rs").write_text("\n".join(rec_lines) + "\n", encoding="utf-8")

        print("Cobblemon 1.8.4 asset & Rust table generation complete!")


if __name__ == "__main__":
    main()
