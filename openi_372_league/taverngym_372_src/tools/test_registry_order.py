# -*- coding: utf-8 -*-
"""Unit test of gen_carddb.registry_order (runs without the resource bundle):
python -m unittest tools/test_registry_order.py"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_carddb import registry_order  # noqa: E402


def cards(*ids):
    return [{"id": i} for i in ids]


class RegistryOrder(unittest.TestCase):
    def test_old_positions_kept_new_appended_sorted(self):
        out = registry_order(cards("A2", "B1", "A1", "C0"), ["B1", "C0", "A2"])
        self.assertEqual([c["id"] for c in out], ["B1", "C0", "A2", "A1"])

    def test_first_build_is_sorted(self):
        out = registry_order(cards("b", "a"), [])
        self.assertEqual([c["id"] for c in out], ["a", "b"])

    def test_removed_card_is_an_error(self):
        with self.assertRaises(SystemExit):
            registry_order(cards("A"), ["A", "B"])


if __name__ == "__main__":
    unittest.main()
