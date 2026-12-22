"""Fixtures for the serialized tagged tool variants used by the desktop."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))
from civil_tools import project_summary, read_project, validate_project  # noqa: E402

POINT = [[1, 1]]
LINE = [[0, 0], [6, 4]]
POLYGON = [[0, 0], [6, 0], [6, 4], [0, 4]]
PNG = {
    "png_hex": (
        "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c02"
        "0000000b4944415478da6364f80f00010501012718e3660000000049454e44ae426082"
    )
}


def part(family, kind, points, values, text=""):
    tool = {"family": family}
    if kind is not None:
        tool["kind"] = kind
    return dict(type="part", id=kind or family, level_id="P0", tool=tool, points=points,
                values=values, text=text, color=[40, 90, 150])


class KitInspection(unittest.TestCase):
    def setUp(self):
        self.project = read_project(ROOT / "samples" / "projeto_vazio.bim.json")

    def assert_invalid(self, item):
        with self.assertRaises(ValueError):
            validate_project({**self.project, "elements": [item]})

    def test_tool_families_and_lengths(self):
        fixtures = [
            part("building", "column", POINT, [.25, .4, 3, 0, 45, 0, 0]),
            part("building", "beam", LINE, [.2, .45, 3, 0]),
            part("building", "slab", LINE, [.15, 0, 1, 2, 0, -.4]),
            part("building", "roof", LINE, [-10, .15, 3, 1, 1.2, 0, .2]),
            part("building", "shell", LINE, [1.5, .08, 3]),
            part("building", "terrain", LINE, [0, .3, .4, .6, .2, .5]),
            part("building", "stair", LINE, [1.1, 2.88, 16, .1, 0]),
            part("building", "ramp", LINE, [1.2, -.4, .1, 0]),
            part("building", "railing", POLYGON, [1.1, 1.2, .05, 0, .4]),
            part("building", "curtain_wall", LINE, [3, 4, 2, .05, .1, 0]),
            part("building", "zone", POLYGON, [2.8, 0], "Sala"),
            part("building", "morph", POLYGON, [1, 0, 75, 0, 0]),
            part("building", "object", POINT, [1.6, .8, .75, 0, 0]),
            part("building", "light", POINT, [.35, .18, .5, 2.8]),
            part("building", "pipe", LINE, [.1, .5, 0, .004]),
            part("building", "duct", LINE, [.4, .25, 2.6, 0, .002]),
            part("building", "cable_tray", LINE, [.2, .08, 2.5, 0, .002]),
            part("building", "terminal", POINT, [.6, .3, .08, 2.6, 0]),
            part("building", "equipment", POINT, [.85, .4, .6, 0, 0]),
            part("building", "valve", POINT, [.1, .5, 0]),
            part("building", "truss", LINE, [.65, .1, .05, 6, 3]),
            part("building", "branch", LINE, [.4, .25, .25, .9, .002, 2.6]),
            part("building", "outlet", POINT, [.08, .12, .02, .3, 0]),
            part("building", "elbow", POLYGON[:3], [.1, .25, .5, .004]),
            part("building", "transition", LINE, [.1, .06, .004, .5]),
            part("camera", None, LINE, [1.6, 1.4, 55], "Entrada"),
            dict(part("figure", None, LINE, []), figure=PNG),
        ]
        for name, points, values in [
            ("linear", LINE, [.5]), ("radial", LINE, []), ("angular", POLYGON[:3], []),
            ("level", POINT, [0]), ("elevation", POINT, [-.2]), ("text", POINT, []),
            ("label", LINE, []), ("hatch", POLYGON, [.2, 45]), ("polyline", POLYGON, []),
            ("spline", POLYGON, []), ("circle", LINE, []), ("ellipse", LINE, []),
            ("hotspot", POINT, [.12]), ("axis", LINE, [.28]), ("grid", LINE, [4, 3]),
            ("revision", LINE, [.45]), ("north", LINE, []), ("scale", LINE, [4]),
            ("section", LINE, [.28]), ("facade", LINE, [.28]), ("interior", LINE, [.28]), ("detail", LINE, [.28]),
            ("worksheet", LINE, [.28]), ("point_load", POINT, [-1]), ("line_load", LINE, [-1]),
            ("area_load", LINE, [-1]),
            ("point_support", POINT, [.3]), ("line_support", LINE, [.3]),
            ("area_support", LINE, [.3]), ("structural_link", LINE, [.1]),
        ]:
            fixtures.append(part("draft", name, points, values, "A"))
        self.project["elements"] = fixtures
        self.assertEqual(project_summary(self.project)["elements"], 57)
        for item in fixtures:
            with self.subTest(tool=item["tool"]):
                self.assert_invalid({**item, "values": item["values"] + [0]})
                self.assert_invalid({**item, "points": []})
                validate_project({**self.project, "elements": [dict(item, layout="standard")]})

    def test_layout_matches_tool(self):
        roof = part("building", "roof", LINE, [25, .12, 3, 0, 1, 0, 0])
        for layout in (None, [], {}, 1, True, "", "left", "gable_z"):
            with self.subTest(layout=layout):
                self.assert_invalid(dict(roof, layout=layout))
        for item in [
            part("building", "slab", LINE, [.15, 0, 0, 1, 0, 0]),
            part("building", "stair", LINE, [1, 3, 16, .12, 0]),
            part("draft", "ellipse", LINE, []),
            part("camera", None, LINE, [1.6, 1.4, 55], "Entrada"),
        ]:
            self.assert_invalid(dict(item, layout="hip"))

    def test_stair_landings(self):
        stair = part("building", "stair", LINE, [1, 2.88, 1, .12, 0])
        validate_project({**self.project, "elements": [stair]})
        for values in ([.00001, 3, 16, .12, 0], [1, .00025, 3, .12, 0], [1, 3, 16, .00001, 0]):
            self.assert_invalid(dict(stair, layout="left", values=values))
        self.assert_invalid(dict(stair, layout="right", points=[[0, 0], [.00001, 0]],
                                 values=[1, 3, 16, .12, 0]))
        for layout in ("left", "right", "return_left", "return_right"):
            for count in (1, 2, 15, 16.5, 128, 129):
                with self.subTest(layout=layout, count=count):
                    item = dict(stair, layout=layout, values=[1, 2.88, count, .12, 0])
                    if count in (2, 15, 128):
                        validate_project({**self.project, "elements": [item]})
                    else:
                        self.assert_invalid(item)

    def test_roof_layouts_and_skylight(self):
        # Ordem invertida e centro deslocado para detectar dependência da origem global.
        roof = part("building", "roof", [[16, 24], [10, 20]], [25, .12, 3, 0, 1, 0, 0])
        for layout in ("gable_x", "gable_y", "hip"):
            item = dict(roof, layout=layout)
            validate_project({**self.project, "elements": [item]})
            self.assert_invalid(dict(item, points=[[0, 0], [4, .00005]]))
            self.assert_invalid(dict(item, values=[25, .00001, 3, 0, 1, 0, 0]))
            for slope in (-10, 0, .00001):
                self.assert_invalid(dict(item, values=[slope, .12, 3, 0, 1, 0, 0]))
            self.assert_invalid(dict(item, values=[25, .12, 3, 1, 1, 0, 0]))
        for layout, dx, dy, fits in [
            ("gable_x", 0, -.5001, True), ("gable_x", 1, .50005, False),
            ("gable_y", .5001, 0, True), ("gable_y", -.5, 1, False),
            ("hip", 0, 1, True), ("hip", 0, -1, True),
            ("hip", 2.25, 0, True), ("hip", -2.25, 0, True),
            ("hip", 2, 0, False), ("hip", -2.00005, 0, False),
            ("hip", 1.75, 1, False), ("hip", 0, 1.49999, False),
        ]:
            with self.subTest(layout=layout, dx=dx, dy=dy):
                item = dict(roof, layout=layout, values=[25, .12, 3, 1, 1, dx, dy])
                if fits:
                    validate_project({**self.project, "elements": [item]})
                else:
                    self.assert_invalid(item)

    def test_bad_data(self):
        zone = part("building", "zone", POLYGON, [3, 0], "Sala")
        for key, value in [
            ("tool", {"family": "draft", "kind": "zone"}), ("tool", {"family": "missing"}),
            ("text", "\n"), ("text", " "), ("color", [255, 0, 256]), ("figure", PNG),
            ("points", POLYGON + [[float("nan"), 3]]), ("points", POLYGON + [POLYGON[0]]),
            ("values", [True, 0]), ("values", [float("inf"), 0]), ("values", [1, 10**400]),
        ]:
            with self.subTest(key=key, value=value):
                self.assert_invalid({**zone, key: value})
        self.assert_invalid(part("figure", None, LINE, []))
        self.assert_invalid(dict(part("figure", None, LINE, []), figure={"png_hex": "xyz"}))
        self.assert_invalid(part("camera", None, LINE, [1.6, 1.4, 200], "Vista"))
        self.assert_invalid(part("building", "slab", LINE, [.2, 0, 1, 1, 2.5, 0]))
        self.assert_invalid(part("building", "stair", LINE, [1, 3, 16.5, .15, 0]))
        self.assert_invalid(part("draft", "grid", LINE, [80, 3]))

    def test_legacy_and_fitted_openings(self):
        sash = dict(kind="door", double=False, back=False, hinge_end=False, frame_m=.05,
                    plan_deg=90, swing_deg=30)
        opening = dict(start=.5, width=.9, sill=0, height=2.1)
        wall = dict(type="wall", id="W1", level_id="P0", start=[0, 0], end=[4, 0],
                    thickness_m=.2, height_m=3, caps_m=[.03, 0],
                    openings=[opening, dict(opening, start=2, sash=sash)])
        validate_project({**self.project, "elements": [wall]})
        self.assert_invalid(dict(wall, caps_m=[.03, -1]))
        for key, value in [("kind", "lamp"), ("swing_deg", 110), ("double", 1), ("frame_m", .5)]:
            with self.subTest(field=key):
                bad = dict(opening, sash={**sash, key: value})
                self.assert_invalid(dict(wall, openings=[bad]))


if __name__ == "__main__":
    unittest.main()
