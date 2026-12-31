"""Local integration tests with the USA cartridge and disposable copies of known checkpoints."""
from filecmp import cmp
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import run
import target


GAME = run.ROOT / 'dump/dso-usa.decrypted.3ds'
PLAYER = run.ROOT / 'target/release/yamanote'


def snapshot(folder, address):
    return next((folder / 'captures').glob(f'mem-*-{address:08x}.bin')).read_bytes()


@unittest.skipUnless(GAME.is_file(), 'needs the USA cartridge')
class CartridgeTests(unittest.TestCase):
    def test_archive_covers_each_stored_file_once(self):
        archive = target.Target(GAME)
        self.addCleanup(archive.rom.fd.close)
        self.assertEqual(len(archive.names), 10123)
        self.assertIsNone(archive.find('Data/Tex/Font'))
        self.assertIsNone(archive.find('Data/Event/s_08122.dat'))
        end = 0
        for offset, size in sorted(archive.find(n) for n in archive.names):
            self.assertEqual(offset, end)
            end += (size + 3) & ~3
        self.assertEqual(end, archive.rom.files['Target.bin'][1])
        for number, size, teams in [('0705', 1296, 7), ('7832', 2320, 9)]:
            data = archive.read(f'Data/Event/s_{number}.dat')
            self.assertEqual(len(data), size)
            at = int.from_bytes(data[4:8], 'little')
            self.assertEqual(int.from_bytes(data[at:at+4], 'little'), teams)


@unittest.skipUnless(GAME.is_file() and PLAYER.is_file(), 'needs the game and release build')
class PlayerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.runs = self.root / 'work/runs'
        self.runs.mkdir(parents=True)
        (self.root / 'tools').mkdir()
        shutil.copy(run.ROOT / 'tools/run.py', self.root / 'tools')
        for name in ['target', 'dump']:
            (self.root / name).symlink_to(run.ROOT / name, target_is_directory=True)

    def fixture(self, name, frame):
        source = run.run_dir(name)
        scene = f'scene-{frame}.local'
        if not (source / scene).is_file():
            self.skipTest(f'needs {name}/{scene}')
        dest = self.runs / name
        dest.mkdir()
        for file in [scene, 'inputs.txt']:
            shutil.copy(source / file, dest)
        shutil.copytree(source / 'user', dest / 'user')

    def play(self, name, parent, script, *options):
        child = subprocess.run([sys.executable, self.root / 'tools/run.py', name, script,
                                '--after', parent, *options], capture_output=True, text=True)
        self.assertEqual(child.returncode, 0, child.stdout + child.stderr)
        self.assertIn('unmapped=0', child.stdout)
        return self.runs / name

    def test_price_stays_quoted(self):
        self.fixture('c2L', 253905)
        for i, (quoted, next_mode, balance, cost) in enumerate([
            ('Free', 'Default', 1, 0),
            ('Default', 'Free', 412, 412),
            ('Half Price', 'Default', 500, 206),
        ]):
            with self.subTest(quoted=quoted, balance=balance):
                shop = self.play(f'shop{i}', 'c2L', 'w300', '--poke', '5:3b5efe:2f',
                                 '--option', f'compendium={quoted}')
                # The hook must still apply when tracing the price calculator.
                prompt = self.play(f'prompt{i}', shop.name, 'A w100 A w5',
                                   '--trace', '1db528', '--option', f'compendium={quoted}',
                                   '--poke', '1:82229f8:' + balance.to_bytes(4, 'little').hex(),
                                   '--snapshot', '8222700:270')
                self.assertIn('call 1db528', (prompt / 'log.txt').read_text())
                paid = self.play(f'paid{i}', prompt.name, 'A w115 A w40',
                                 '--option', f'compendium={next_mode}', '--snapshot', '8222700:270,82229f8:4')
                self.assertEqual(int.from_bytes(snapshot(paid, 0x82229f8), 'little'), balance - cost)
                # A rejected summon would also leave the balance untouched in free mode.
                for folder, count in [(prompt, 3), (paid, 4)]:
                    roster = snapshot(folder, 0x8222700)
                    self.assertEqual(sum(roster[j:j+2] != b'\xff\xff' for j in range(0, len(roster), 26)), count)

    def test_refunding_dependent_rewards(self):
        self.fixture('ng3', 255320)
        # Selected rewards, points earned and points spent in this particular scene.
        for result, parent, script, selected in [
            ('one', 'ng3', 'up w20 up w20 A w50', 1),
            ('four', 'one', 'down w20 A w40', 3),
            ('undo', 'four', 'A w35 up w25 A w35', 0),
        ]:
            mode = 'Free' if result == 'one' else 'Default'
            out = self.play(result, parent, script, '--option', f'new-game-plus={mode}',
                            '--snapshot', '82249bc:4,838d294:8')
            self.assertEqual(int.from_bytes(snapshot(out, 0x82249bc), 'little'), selected)
            self.assertEqual(snapshot(out, 0x838d294), bytes(8))

    def test_draw_logging_preserves_first_resumed_frame(self):
        self.fixture('bb3', 228794)
        for name, options in [('normal', []), ('logged', ['--draws'])]:
            out = self.play(name, 'bb3', '', '--layout', 'right', '--size', '1920x800',
                            '--dump', '228796', *options)
            self.assertIn('screen frame=228795 Status', (out / 'log.txt').read_text())
        image = 'captures/one-228796.bmp'
        self.assertTrue(cmp(self.runs / 'normal' / image, self.runs / 'logged' / image, shallow=False))

    def test_exploration_replays_from_identical_checkpoint(self):
        self.fixture('bb3', 228794)
        generated = self.play('generated', 'bb3', 'w200', '--explore', '4321', '--layout', 'right')
        recording = (generated / 'inputs.txt').read_text()
        self.assertTrue(recording.endswith((generated / 'explored.txt').read_text()))
        replay = self.runs / 'replay'
        shutil.copytree(self.runs / 'bb3/user', replay / 'user')
        child = subprocess.run([PLAYER, '--game', GAME, '--headless', '--data', replay,
                                '--replay', generated / 'inputs.txt', '--resume', self.runs / 'bb3/scene-228794.local',
                                '--frames', '229054', '--dump', '229054', '--layout', 'right'],
                               capture_output=True, text=True)
        self.assertEqual(child.returncode, 0, child.stdout + child.stderr)
        for name in ('one-229054.bmp', 'top-229054.ppm', 'bottom-229054.ppm'):
            self.assertTrue(cmp(generated / 'captures' / name, replay / 'captures' / name, shallow=False), name)
