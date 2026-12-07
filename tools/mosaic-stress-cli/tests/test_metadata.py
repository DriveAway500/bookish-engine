from __future__ import annotations

import random
import unittest

from mosaic_stress.metadata import make_canvas, validate_canvas_object


class MetadataTests(unittest.TestCase):
    def test_generated_canvas_has_unique_ids_and_valid_endpoints(self) -> None:
        canvas = make_canvas(
            ["a.md", "b.md", "nested"],
            connection_count=12,
            graph_shape="random",
            rng=random.Random(4),
        )
        self.assertEqual(validate_canvas_object(canvas), [])
        ids = [item["id"] for item in canvas["connections"]]
        self.assertEqual(len(ids), len(set(ids)))

    def test_empty_canvas_is_valid(self) -> None:
        canvas = make_canvas([], rng=random.Random(1))
        self.assertEqual(validate_canvas_object(canvas), [])


if __name__ == "__main__":
    unittest.main()
