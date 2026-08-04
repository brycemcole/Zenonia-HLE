import importlib.util
from pathlib import Path
import unittest


SCRIPT = Path(__file__).with_name("zenonia3-option-mode.py")
SPEC = importlib.util.spec_from_file_location("zenonia3_option_mode", SCRIPT)
MODULE = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(MODULE)


class Zenonia3OptionModeTests(unittest.TestCase):
    def test_accepts_known_option_file_shape(self):
        data = MODULE.EXPECTED_PREFIX + b"\x00" + bytes(MODULE.EXPECTED_SIZE - 4)
        MODULE.validate(data)

    def test_rejects_unknown_size(self):
        with self.assertRaisesRegex(ValueError, "expected 712 bytes"):
            MODULE.validate(MODULE.EXPECTED_PREFIX + b"\x00")

    def test_rejects_unknown_prefix(self):
        with self.assertRaisesRegex(ValueError, "unexpected option.sav prefix"):
            MODULE.validate(bytes(MODULE.EXPECTED_SIZE))

    def test_rejects_unknown_mode(self):
        data = MODULE.EXPECTED_PREFIX + b"\x03" + bytes(MODULE.EXPECTED_SIZE - 4)
        with self.assertRaisesRegex(ValueError, "unexpected quality value"):
            MODULE.validate(data)


if __name__ == "__main__":
    unittest.main()
