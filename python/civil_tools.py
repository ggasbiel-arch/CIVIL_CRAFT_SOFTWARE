"""Validation and inspection of .bim.json files; no temporary drawing tools."""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path


def read_project(path: Path) -> dict:
    with path.open(encoding="utf-8") as stream:
        project = json.load(stream)
    validate_project(project)
    return project


def valid_point(point: object) -> bool:
    return (isinstance(point, list) and len(point) == 2 and all(
        isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) for v in point
    ))


def polygon_area(poly: list[list[float]]) -> float:
    return abs(sum(
        poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1]
        for i in range(len(poly))
    )) / 2 if len(poly) >= 3 else 0.0


def validate_extrusion(element: dict, level_z: float) -> None:
    def bounded(value):
        return isinstance(value, (int, float)) and not isinstance(value, bool) and abs(value) <= 1e7

    profile = element.get("profile")
    pos = element.get("translation_m")
    height = element.get("height_m")
    if (not isinstance(profile, list) or not 3 <= len(profile) <= 128
            or not isinstance(pos, list) or len(pos) != 3 or not all(map(bounded, pos))
            or not bounded(height) or height <= 1e-7
            or not bounded(level_z + pos[2]) or not bounded(level_z + pos[2] + height)
            or not isinstance(element.get("properties", {}), dict)):
        raise ValueError("Extrusão inválida")
    for point in profile:
        if (not valid_point(point) or not all(map(bounded, point))
                or not all(bounded(p + t) for p, t in zip(point, pos))):
            raise ValueError("Coordenada de perfil inválida")
    orientation = None
    for i, a in enumerate(profile):
        j = (i + 1) % len(profile)
        b = profile[j]
        length = math.dist(a, b)
        if length <= 1e-7:
            raise ValueError("Aresta degenerada")
        for k, p in enumerate(profile):
            if k in (i, j):
                continue
            cross = (b[0]-a[0])*(p[1]-a[1]) - (b[1]-a[1])*(p[0]-a[0])
            if orientation is None:
                orientation = 1 if cross > 0 else -1
            if orientation * cross <= 1e-7 * length:
                raise ValueError("Perfil deve ser estritamente convexo")


# Contract for the parameters persisted by civil_core::kit. The Rust model
# remains responsible for geometric intersections, tessellation and drawing.
_BUILDING = {
    "column": ("point", 7), "beam": ("segment", 4), "slab": ("rect", 6),
    "roof": ("rect", 7), "shell": ("rect", 3), "terrain": ("rect", 6),
    "stair": ("segment", 5), "ramp": ("segment", 4), "railing": ("path", 5),
    "curtain_wall": ("segment", 6), "zone": ("polygon", 2), "morph": ("polygon", 5),
    "object": ("point", 5), "light": ("point", 4), "pipe": ("path", 4),
    "duct": ("path", 5), "cable_tray": ("path", 5), "terminal": ("point", 5),
    "equipment": ("point", 5), "valve": ("point", 3),
    "truss": ("segment", 5), "branch": ("segment", 6), "outlet": ("point", 5),
    "elbow": ("triple", 4), "transition": ("segment", 4),
}
_DRAFT = {
    "linear": ("segment", 1), "radial": ("segment", 0), "angular": ("triple", 0),
    "level": ("point", 1), "elevation": ("point", 1), "text": ("point", 0),
    "label": ("segment", 0), "hatch": ("polygon", 2), "polyline": ("path", 0),
    "spline": ("path", 0), "circle": ("segment", 0), "ellipse": ("rect", 0),
    "hotspot": ("point", 1), "axis": ("segment", 1), "grid": ("rect", 2),
    "revision": ("rect", 1), "north": ("segment", 0), "scale": ("segment", 1),
    "section": ("segment", 1), "facade": ("segment", 1), "interior": ("segment", 1), "detail": ("segment", 1),
    "worksheet": ("rect", 1), "point_load": ("point", 1), "line_load": ("segment", 1),
    "area_load": ("rect", 1),
    "point_support": ("point", 1), "line_support": ("segment", 1),
    "area_support": ("rect", 1), "structural_link": ("segment", 1),
}
_INPUT_COUNTS = {
    "point": (1, 1), "segment": (2, 2), "rect": (2, 2), "triple": (3, 3),
    "path": (2, 512), "polygon": (3, 512),
}
_REQUIRED_TEXT = {"zone", "text", "label", "axis", "revision", "section", "facade", "interior",
                  "detail", "worksheet", "camera"}
_POSITIVE = {
    "column": (0, 1, 2), "beam": (0, 1), "slab": (0,), "roof": (1,), "shell": (0, 1),
    "terrain": (5,), "stair": (0, 1, 3), "ramp": (0, 2), "railing": (0, 1, 2),
    "curtain_wall": (0, 3, 4), "zone": (0,), "morph": (0, 2), "object": (0, 1, 2),
    "light": (0, 1, 2), "pipe": (0, 3), "duct": (0, 1, 4), "cable_tray": (0, 1, 4),
    "terminal": (0, 1, 2), "equipment": (0, 1, 2), "valve": (0,),
    "hotspot": (0,), "axis": (0,), "section": (0,), "facade": (0,), "interior": (0,), "detail": (0,),
    "worksheet": (0,), "hatch": (0,), "revision": (0,),
    "point_support": (0,), "line_support": (0,), "area_support": (0,), "structural_link": (0,),
    "truss": (0, 1, 2), "branch": (0, 1, 2, 3, 4), "outlet": (0, 1, 2),
    "elbow": (0, 1, 3), "transition": (0, 1, 2),
}
_LAYOUTS = {
    "roof": ("gable_x", "gable_y", "hip"),
    "stair": ("left", "right", "return_left", "return_right"),
}
_INTEGERS = {
    "truss": [(3, 1, 64)],
    "stair": [(2, 1, 128)], "curtain_wall": [(1, 1, 24), (2, 1, 12)],
    "grid": [(0, 2, 26), (1, 2, 26)], "scale": [(0, 1, 20)],
}


def _number(v: object) -> bool:
    return type(v) in (float, int) and abs(v) <= 1e7


def _validate_multi_roof(layout: str, points: list[list[float]], values: list[float]) -> None:
    margin = 1e-4
    if values[0] < margin:
        raise ValueError("Informe uma inclinação positiva para todas as águas")
    span_x, span_y = (abs(a - b) for a, b in zip(*points))
    if min(values[1], span_x, span_y) < margin:
        raise ValueError("Confira as dimensões da cobertura e sua espessura")
    width, depth, dx, dy = values[-4:]
    if not width:
        return
    half_x, half_y = span_x / 2, span_y / 2
    if min(width, depth, half_x - abs(dx) - width / 2, half_y - abs(dy) - depth / 2) < margin:
        raise ValueError("Confira as medidas da claraboia e sua distância ao beiral")
    if layout == "gable_x":
        fits = abs(dy) >= depth / 2 + margin
    elif layout == "gable_y":
        fits = abs(dx) >= width / 2 + margin
    else:
        # Em quatro águas, o mesmo beiral deve ser o mais próximo nos quatro cantos.
        distances = [(half_x + x, half_x - x, half_y + y, half_y - y)
                     for x in (dx - width / 2, dx + width / 2)
                     for y in (dy - depth / 2, dy + depth / 2)]
        fits = any(all(d[i] + margin <= d[j] for d in distances for j in range(4) if j != i)
                   for i in range(4))
    if not fits:
        raise ValueError("Posicione a claraboia em uma única água, longe da cumeeira e dos espigões")


def validate_part(element: dict) -> None:
    tool = element.get("tool")
    if not isinstance(tool, dict) or not element["id"].strip():
        raise ValueError("Ferramenta ou identificação inválida")
    family, kind = tool.get("family"), tool.get("kind")
    if family in ("camera", "figure") and "kind" not in tool:
        kind = family
        shape, size = ("segment", 3) if family == "camera" else ("rect", 0)
    elif family in ("building", "draft") and isinstance(kind, str):
        catalog = _BUILDING if family == "building" else _DRAFT
        if kind not in catalog:
            raise ValueError(f"Ferramenta desconhecida em {family}")
        shape, size = catalog[kind]
    else:
        raise ValueError("Família de ferramentas inválida")

    layout = element.get("layout", "standard")
    if layout != "standard" and (family != "building" or layout not in _LAYOUTS.get(kind, ())):
        raise ValueError("Forma incompatível com a ferramenta")
    text = element.get("text")
    if (not isinstance(text, str) or len(text) > 240
            or (kind in _REQUIRED_TEXT and not text.strip())
            or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in text)):
        raise ValueError("Texto do elemento inválido")
    color = element.get("color")
    if color is not None and (not isinstance(color, list) or len(color) != 3
                              or any(type(c) is not int or not 0 <= c <= 255 for c in color)):
        raise ValueError("Cor do elemento inválida")
    figure = element.get("figure")
    if family == "figure":
        png_hex = figure.get("png_hex") if isinstance(figure, dict) else None
        if (not isinstance(png_hex, str) or not 66 <= len(png_hex) <= 10 * 1024 * 1024
                or len(png_hex) % 2 or not png_hex.isascii()):
            raise ValueError("Figura ausente ou inválida")
        png = bytes.fromhex(png_hex)
        if (len(png) * 2 != len(png_hex) or not png.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                or not 0 < int.from_bytes(png[16:20], "big") <= 1024
                or not 0 < int.from_bytes(png[20:24], "big") <= 1024):
            raise ValueError("Confira a prévia PNG da figura")
    elif figure is not None:
        raise ValueError("Figura associada a outra ferramenta")

    points = element.get("points")
    low, high = _INPUT_COUNTS[shape]
    if family == "building":
        high = {"path": 64, "polygon": 256}.get(shape, high)
    if (not isinstance(points, list) or not low <= len(points) <= high
            or any(not isinstance(p, list) or len(p) != 2 or not all(map(_number, p)) for p in points)
            or any(math.dist(a, b) < 1e-6 for a, b in zip(points, points[1:]))):
        raise ValueError("Verifique os pontos do elemento")
    if shape == "rect" and any(abs(a - b) < 1e-5 for a, b in zip(*points)):
        raise ValueError("São necessários dois cantos opostos")
    if shape == "polygon" and points[0] == points[-1]:
        raise ValueError("O fechamento do polígono é automático")

    values = element.get("values")
    if (not isinstance(values, list) or len(values) != size or not all(map(_number, values))
            or any(values[i] <= 0 for i in _POSITIVE.get(kind, ()))
            or any(not lo <= values[i] <= hi or values[i] % 1 for i, lo, hi in _INTEGERS.get(kind, ()))):
        raise ValueError("Confira os parâmetros da ferramenta")
    if family == "camera" and not 10 <= values[2] <= 140:
        raise ValueError("Campo de visão inválido")
    if kind == "stair" and layout != "standard":
        width, rise, count, thickness, _ = values
        if count < 2:
            raise ValueError("Use pelo menos dois degraus na escada com patamar")
        if min(width, thickness, rise * (count // 2) / count, math.dist(*points)) < 1e-4:
            raise ValueError("Confira a largura, a espessura, o comprimento e o desnível dos lances")
    if kind in ("slab", "roof"):
        width, depth, dx, dy = values[-4:]
        if (width < 0 or depth < 0 or (width and (
                not depth or width + 2 * abs(dx) >= abs(points[0][0] - points[1][0])
                or depth + 2 * abs(dy) >= abs(points[0][1] - points[1][1])))):
            raise ValueError("Abertura fora do contorno")
        if layout != "standard":
            _validate_multi_roof(layout, points, values)


def validate_fittings(element: dict) -> None:
    caps = element.get("caps_m", [0, 0])
    holes = element.get("openings", [])
    if (not isinstance(caps, list) or len(caps) != 2
            or any(not _number(x) or (x != 0 and not 0.001 <= x <= 1) for x in caps)
            or not isinstance(holes, list)):
        raise ValueError("Confira as terminações e aberturas da parede")
    for hole in holes:
        if (not isinstance(hole, dict)
                or not all(_number(hole.get(k)) for k in ("start", "width", "sill", "height"))
                or min(hole["start"], hole["sill"]) < 0 or min(hole["width"], hole["height"]) <= 0):
            raise ValueError("Abertura inválida")
        if "sash" not in hole:
            continue  # Legacy opening with no fitted frame
        sash = hole["sash"]
        if (not isinstance(sash, dict) or sash.get("kind") not in ("void", "window", "door")
                or any(type(sash.get(k)) is not bool for k in ("double", "back", "hinge_end"))
                or not all(_number(sash.get(k)) for k in ("frame_m", "plan_deg", "swing_deg"))):
            raise ValueError("Esquadria inválida")
        if sash["kind"] != "void":
            frame = sash["frame_m"]
            if (not 0.005 <= frame <= 0.5 or not 0 <= sash["plan_deg"] <= 90
                    or not 0 <= sash["swing_deg"] <= 90 or hole["height"] < 2 * frame + 0.1
                    or hole["width"] < 2 * frame + (0.2 if sash["double"] else 0.1)):
                raise ValueError("Medidas ou ângulos da esquadria inválidos")



def validate_project(project: dict) -> None:
    if project.get("schema_version") != 1:
        raise ValueError("Versão do schema não suportada")
    if not isinstance(project.get("name"), str) or not project["name"].strip():
        raise ValueError("Nome de projeto inválido")
    levels = project.get("levels")
    elements = project.get("elements")
    if not isinstance(levels, list) or not levels or not isinstance(elements, list):
        raise ValueError("Pavimentos ou elementos ausentes")
    ids = set()
    for level in levels:
        lid = level["id"]
        if not isinstance(lid, str) or not lid or lid in ids or not isinstance(level.get("name"), str) or not level["name"].strip():
            raise ValueError("Pavimento inválido ou repetido")
        if not isinstance(level.get("elevation_m"), (int, float)) or not math.isfinite(level["elevation_m"]):
            raise ValueError("Cota de pavimento inválida")
        ids.add(lid)
    buildings = project.get("buildings", {})
    scopes = project.get("level_buildings", {})
    if not isinstance(buildings, dict) or not isinstance(scopes, dict) or any(
        not name.strip() or not isinstance(z, (float, int)) or not math.isfinite(z)
        for name, z in buildings.items()
    ) or any(level not in ids or building not in buildings for level, building in scopes.items()):
        raise ValueError("Referência de edificação inválida")
    level_ids = ids.copy()
    ids.clear()
    for element in elements:
        eid = element["id"]
        if not isinstance(eid, str) or not eid or eid in ids or element.get("level_id") not in level_ids:
            raise ValueError("Elemento com ID duplicado ou pavimento inválido")
        ids.add(eid)
        kind = element.get("type")
        if kind == "part":
            validate_part(element)
            continue
        if kind == "sketch":
            points = element.get("points", [])
            form = element.get("kind")
            depth = element.get("depth", 0)
            if (element.get("plane") not in ("XY", "XZ", "YZ") or not isinstance(points, list)
                    or not all(valid_point(p) for p in points)
                    or not isinstance(depth, (int, float)) or not math.isfinite(depth)
                    or not isinstance(element.get("offset"), (int, float)) or not math.isfinite(element["offset"])
                    or form not in ("Line", "Arc", "Face") or (form != "Face" and depth != 0)):
                raise ValueError("Desenho inválido")
            if form == "Line" and (len(points) != 2 or math.dist(*points) <= 1e-7):
                raise ValueError("Linha inválida")
            if form == "Arc" and (len(points) != 3 or polygon_area(points) < 1e-12):
                raise ValueError("Arco inválido")
            if form == "Face" and (not 3 <= len(points) <= 512 or polygon_area(points) < 1e-10):
                raise ValueError("Face inválida")
            continue
        if kind == "extrusion":
            if not eid.strip():
                raise ValueError("ID de extrusão vazio")
            level = next(l for l in levels if l["id"] == element["level_id"])
            validate_extrusion(element, level["elevation_m"])
            continue
        if kind == "wall":
            validate_fittings(element)
            if not valid_point(element.get("start")) or not valid_point(element.get("end")):
                raise ValueError(f"Coordenadas da parede {eid} inválidas")
            center = element.get("circle_center")
            if center is not None and (not valid_point(center) or element["start"] != element["end"] or math.dist(center, element["start"]) <= 1e-7):
                raise ValueError(f"Centro ou raio inválido na parede {eid}")
            if center is None and math.dist(element["start"], element["end"]) < 0.01:
                raise ValueError(f"Parede {eid} sem comprimento")
            dims = (element.get("thickness_m"), element.get("height_m"))
        elif kind == "slab":
            poly = element.get("polygon")
            if not isinstance(poly, list) or len(poly) < 3 or not all(valid_point(p) for p in poly) or polygon_area(poly) < 0.0001:
                raise ValueError(f"Polígono da laje {eid} inválido")
            dims = (element.get("thickness_m"),)
        else:
            raise ValueError(f"Tipo de elemento não suportado: {kind}")
        if not all(isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) and v > 0 for v in dims):
            raise ValueError(f"Dimensões de {eid} inválidas")



def project_summary(project: dict) -> dict:
    validate_project(project)
    return {
        "name": project["name"],
        "levels": len(project["levels"]),
        "elements": len(project["elements"]),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Inspeção de projetos CAD/BIM")
    subs = parser.add_subparsers(dest="command", required=True)
    for action in ("validate", "summary"):
        command = subs.add_parser(action)
        command.add_argument("file", type=Path)
    args = parser.parse_args()
    project = read_project(args.file)
    if args.command == "validate":
        print(f"OK: {project['name']} | {len(project['elements'])} elementos")
    elif args.command == "summary":
        print(json.dumps(project_summary(project), indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
