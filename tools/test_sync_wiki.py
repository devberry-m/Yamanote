"""Checks the player guide in docs/ and the wiki made from it. Needs neither the cartridge nor a build."""
import re
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import sync_wiki

REPO_URL = "https://github.com/devberry-m/Yamanote"


class WikiTests(unittest.TestCase):
    def test_links_are_rewritten(self):
        out = sync_wiki.rewrite_markdown(
            "[Saves](GETTING-STARTED.md#saves) [Settings](FEATURES.md#all-settings) [Readme](../README.md#controls) "
            "![Map](images/city.png)\n```md\n[Left alone](OPTIONS.md)\n```\n", REPO_URL, "main")
        self.assertIn("(Getting-Started#saves)", out)
        self.assertIn("(Home#all-settings)", out)
        self.assertIn(f"({REPO_URL}/blob/main/README.md#controls)", out)
        self.assertIn("(images/city.png)", out)
        self.assertIn("[Left alone](OPTIONS.md)", out)

    def test_wiki_builds_with_valid_links_and_pictures(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "wiki"
            sync_wiki.build_wiki(out, repo_web_url=REPO_URL)
            for name in ["Home.md", "_Sidebar.md", "_Footer.md"]:
                self.assertTrue((out / name).is_file(), name)

    def test_settings_table_matches_the_program(self):
        source = (ROOT / "src/settings.rs").read_text()
        guide = (ROOT / "docs/FEATURES.md").read_text()
        lists = {"SWITCH": ["Off", "On"], "MULTIPLIERS": ["1x", "1.5x", "2x", "3x"]}
        found = re.findall(r'^    \w+ [A-Z]+ "([\w-]+)" "([^"]+)" ([^\n]+), (\d),$', source, re.M)
        self.assertGreater(len(found), 20)
        for key, name, values, start in found:
            values = re.findall(r'"([^"]+)"', values) or lists[values]
            shown = ", ".join(f"**{v}**" if i == int(start) else v for i, v in enumerate(values))
            self.assertIn(f"| {name} | `{key}` | {shown} |", guide)


if __name__ == "__main__":
    unittest.main()
