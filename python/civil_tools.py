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
