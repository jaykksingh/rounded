"""Quick checks of the ctypes bindings. Run: python3 -m unittest discover python"""

import math
import unittest

import rounded


class Bindings(unittest.TestCase):
    def test_known_values(self):
        self.assertEqual(rounded.expf(1.0), 2.7182817459106445)  # float32 e
        self.assertEqual(rounded.exp2f(10.0), 1024.0)
        self.assertEqual(rounded.log2f(8.0), 3.0)
        self.assertEqual(rounded.logf(1.0), 0.0)

    def test_directions_bracket_the_value(self):
        for fn, x in [(rounded.expf, 0.7), (rounded.exp2f, 0.7), (rounded.logf, 7.0), (rounded.log2f, 7.0)]:
            lo, hi = fn(x, "rd"), fn(x, "ru")
            self.assertEqual(rounded.bits(hi), rounded.bits(lo) + 1)
            self.assertIn(rounded.bits(fn(x)), (rounded.bits(lo), rounded.bits(hi)))

    def test_specials(self):
        self.assertTrue(math.isnan(rounded.logf(-1.0)))
        self.assertEqual(rounded.logf(0.0), -math.inf)
        self.assertEqual(rounded.expf(math.inf), math.inf)
        self.assertEqual(rounded.exp2f(-math.inf), 0.0)
        self.assertEqual(rounded.exp2f(200.0, "rz"), 3.4028234663852886e38)

    def test_bad_mode(self):
        with self.assertRaises(ValueError):
            rounded.expf(1.0, "nearest")


if __name__ == "__main__":
    unittest.main()
