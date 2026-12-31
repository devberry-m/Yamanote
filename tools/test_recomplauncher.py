"""Holds recomplauncher.json against src/settings.rs and live --prepare / --play invocations."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = json.loads((ROOT / "recomplauncher.json").read_text(encoding="utf-8"))
SETTINGS_RS = (ROOT / "src/settings.rs").read_text(encoding="utf-8")
MAIN_RS = (ROOT / "src/main.rs").read_text(encoding="utf-8")
OPTIONS_RS = (ROOT / "src/options.rs").read_text(encoding="utf-8")
BINARY = ROOT / "target/release/yamanote"
GAME = ROOT / "dump/dso-usa.decrypted.3ds"


def parse_settings_rs():
    """Extracts (key -> (name, values, default_value, about)) from src/settings.rs."""
    consts = {}
    for name, body in re.findall(r'const (\w+): &\[&str\] = &\[([^\]]+)\];', SETTINGS_RS):
        consts[name] = re.findall(r'"([^"]+)"', body)
    block = re.search(r"choices!\s*\{(.*?)\n\}", SETTINGS_RS, re.S).group(1)
    found = {}
    for entry in (e.strip() for e in block.split(";") if e.strip()):
        m = re.match(
            r'(\w+)\s+(\w+)\s+"([^"]+)"\s+"([^"]+)"\s+(.*?),\s*(\d+),\s*"([^"]+)"',
            entry,
            re.S,
        )
        assert m, f"Unparsed choices! entry: {entry}"
        _, _, key, label, raw_vals, start, about = m.groups()
        raw_vals = raw_vals.strip()
        vals = consts[raw_vals] if raw_vals in consts else re.findall(r'"([^"]+)"', raw_vals)
        found[key] = (label, vals, vals[int(start)], about)
    return found


class RecompLauncherManifestTests(unittest.TestCase):
    def test_config_and_settings_match_settings_rs(self):
        table = parse_settings_rs()
        self.assertEqual(len(table), 28)

        cfg = MANIFEST["config"][0]
        self.assertEqual(cfg["format"], "ini")
        self.assertEqual(cfg["file"], [{"path": "{data}/settings.txt"}])
        self.assertEqual(set(cfg["new"].keys()), set(table.keys()))
        for key, value in cfg["new"].items():
            self.assertEqual(value, table[key][2], f"config.new default mismatch for {key}")

        ids = []
        for setting in MANIFEST["settings"]:
            ids.append(setting["id"])
            self.assertTrue(setting.get("group"), f"Missing group on {setting['id']}")
            (key, default_val), = setting["defaults"].items()
            label, vals, expected_default, about = table[key]
            self.assertEqual(setting["label"], label)
            self.assertEqual(setting["help"], about)
            self.assertEqual(default_val, expected_default)
            self.assertEqual([c["label"] for c in setting["choices"]], vals)
            self.assertEqual([c["set"] for c in setting["choices"]], [{key: v} for v in vals])
        self.assertEqual(len(ids), len(set(ids)))

    def test_prepare_start_and_exit_codes_match_source(self):
        self.assertEqual(MANIFEST["format"], 1)
        self.assertEqual(MANIFEST["name"], "Yamanote")
        self.assertEqual(MANIFEST["prepare"]["program"], ["yamanote.exe", "yamanote"])
        self.assertEqual(MANIFEST["start"]["program"], ["yamanote.exe", "yamanote"])
        self.assertEqual(MANIFEST["prepare"]["args"], ["--prepare", "--game={input:game}"])
        self.assertEqual(MANIFEST["start"]["args"], ["--play", "--game={input:game}"])
        self.assertEqual(MANIFEST["start"]["opens"], "game")
        self.assertEqual(MANIFEST["prepare"]["done"], ["{data}/prepared.txt"])
        self.assertIn('"RECOMPLAUNCHER_DATA"', OPTIONS_RS)
        self.assertIn('"--prepare"', OPTIONS_RS)
        self.assertIn('"--play"', OPTIONS_RS)
        self.assertEqual(
            list(MANIFEST["exit_codes"]),
            re.findall(r"const EXIT_NOT_READY: i32 = (\d+);", MAIN_RS),
        )


@unittest.skipUnless(BINARY.is_file(), "needs release binary target/release/yamanote")
class RecompLauncherRuntimeTests(unittest.TestCase):
    def run_bin(self, args, data_dir: Path):
        env = os.environ.copy()
        env["RECOMPLAUNCHER"] = "1"
        env["RECOMPLAUNCHER_DATA"] = str(data_dir)
        return subprocess.run(
            [str(BINARY), *args],
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
        )

    def test_prepare_rejects_bad_or_missing_cartridge(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            data = tmp / "recompdata"
            bad = tmp / "not-a-3ds.3ds"
            bad.write_bytes(b"not a cartridge")

            r_bad = self.run_bin(["--prepare", f"--game={bad}"], data)
            self.assertNotEqual(r_bad.returncode, 0)
            self.assertIn("wrong-input game ", r_bad.stdout)
            self.assertFalse((data / "prepared.txt").exists())

            r_miss = self.run_bin(["--prepare", f"--game={tmp / 'missing.3ds'}"], data)
            self.assertNotEqual(r_miss.returncode, 0)
            self.assertIn("wrong-input game ", r_miss.stdout)

    def test_play_exits_20_when_cartridge_missing(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            r = self.run_bin(["--play", f"--game={tmp / 'missing.3ds'}"], tmp / "recompdata")
            self.assertEqual(r.returncode, 20, r.stderr)

    @unittest.skipUnless(GAME.is_file(), "needs decrypted USA cartridge")
    def test_prepare_accepts_verified_cartridge_without_clobbering_settings(self):
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "recompdata"
            data.mkdir(parents=True)
            custom = "column = Left\n"
            (data / "settings.txt").write_text(custom, encoding="utf-8")

            r = self.run_bin(["--prepare", f"--game={GAME}"], data)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("progress 1 Ready", r.stdout)
            self.assertTrue((data / "prepared.txt").is_file())
            self.assertEqual((data / "settings.txt").read_text(encoding="utf-8"), custom)


if __name__ == "__main__":
    unittest.main()
