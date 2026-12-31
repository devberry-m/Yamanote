"""Regression tests without the cartridge. Run with python3 -m unittest discover -s tools."""
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import run
import smoke
import target


class ToolTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        self.runs = self.root / 'work/runs'
        self.original = self.runs / 'existing'
        (self.original / 'user').mkdir(parents=True)
        (self.original / 'user/slot').write_text('original')
        (self.original / 'scene-10.local').write_bytes(b'state')
        (self.original / 'inputs.txt').write_text('clock 1\n')
        for name in ['run.py', 'live.sh', 'battle.py']:
            shutil.copy(run.ROOT / 'tools' / name, self.tools)
        self.player = self.root / 'target/release/yamanote'
        self.player.parent.mkdir(parents=True)
        self.player.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys
args = sys.argv
out = Path(args[args.index('--data') + 1])
slot = out / 'user/slot'
if '--option' in args:
    sys.exit(7)
if '--checkpoint' not in args:
    slot.write_text('changed in search')
    print('screen frame=150 City')
else:
    frame = args[args.index('--checkpoint') + 1]
    (out / f'scene-{frame}.local').write_text('complete')
""")
        self.player.chmod(0o755)

    def invoke(self, *args):
        return subprocess.run([sys.executable, self.tools / 'run.py', *args],
                              capture_output=True, text=True)

    def test_preserves_existing_run(self):
        (self.runs / 'alias').symlink_to(self.original)
        for args in [
            (), ('--after', 'existing', '--replace'), ('--saves', 'existing', '--replace'),
            ('--after', 'alias', '--replace'), ('--after', 'missing', '--replace'),
            ('bad-button', '--replace'), ('A:-2', '--replace'),
            ('--replace', '--option', 'fail'), ('--replace', '--option', 'fail', '--until', 'City'),
        ]:
            with self.subTest(args=args):
                self.assertNotEqual(self.invoke('existing', *args).returncode, 0)
                self.assertEqual((self.original / 'scene-10.local').read_bytes(), b'state')
                self.assertEqual((self.original / 'user/slot').read_text(), 'original')
        for name in ('', '.', '..', 'alias', 'child/run', str(self.original)):
            with self.assertRaises(ValueError), patch.object(run, 'ROOT', self.root):
                run.run_dir(name)

    def test_replace_requires_a_completed_checkpoint(self):
        self.player.write_text('#!/bin/sh\nexit 0\n')
        self.assertNotEqual(self.invoke('existing', '--replace').returncode, 0)
        self.assertTrue((self.original / 'scene-10.local').exists())

    def test_rollback_if_publish_fails(self):
        with self.assertRaises(FileNotFoundError):
            run.publish(self.runs / 'missing', self.original)
        self.assertEqual((self.original / 'user/slot').read_text(), 'original')

    def test_until_search_is_isolated(self):
        child = self.invoke('copy', 'w400', '--after', 'existing', '--until', 'City')
        self.assertEqual(child.returncode, 0, child.stderr)
        self.assertTrue((self.runs / 'copy/scene-210.local').exists())
        for name in ('existing', 'copy'):
            self.assertEqual((self.runs / name / 'user/slot').read_text(), 'original')
        child = self.invoke('copy', 'w20', '--after', 'existing', '--replace')
        self.assertEqual(child.returncode, 0, child.stderr)
        self.assertTrue((self.runs / 'copy/scene-90.local').exists())
        self.assertFalse((self.runs / 'copy/scene-210.local').exists())

    def test_live_propagates_player_exit(self):
        self.player.write_text('#!/bin/sh\nexit 7\n')
        press = self.tools / 'press.py'
        press.write_text('#!/bin/sh\nexit 0\n')
        press.chmod(0o755)
        child = subprocess.run(['bash', self.tools / 'live.sh', 'out', 'existing', '20', '10', ''])
        self.assertEqual(child.returncode, 7)

    def test_battle_records_stop_at_count(self):
        code = self.root / 'work/code'
        code.mkdir()
        (code / 'code.bin').touch()
        events = self.root / 'work/event'
        events.mkdir()
        data = bytearray(64 + 4 + 148 + 12 + 2 * 148)
        struct.pack_into('<4I', data, 0, len(data), 64, 0xffffffff, 216)
        data[16:44] = b'\xff' * 28
        struct.pack_into('<IHH', data, 64, 1, 6, 0xfffe)
        struct.pack_into('<I', data, 212, 123)
        struct.pack_into('<IBB', data, 216, 2, 75, 100)
        (events / 's_1234.dat').write_bytes(data)
        child = subprocess.run([sys.executable, self.tools / 'battle.py', '1234'],
                               text=True, capture_output=True, check=True)
        first, second, third = child.stdout.splitlines()
        self.assertEqual(first, '1234 0[7b000000] pool 1')
        self.assertIn('75%', second)
        self.assertIn('25%', third)

    def test_layer_labels(self):
        listing = self.root / 'draws.txt'
        listing.write_text('array dim=118f0f0 tex=1\narray dim=113f0f0 tex=2\n')
        result = subprocess.check_output([sys.executable, run.ROOT / 'tools/layers.py', listing],
                                         text=True)
        self.assertEqual([line.split()[0] for line in result.splitlines()[1:]], ['top', 'bottom'])

    def test_pin_mismatch_stops_build(self):
        shutil.copytree(run.ROOT / 'scripts', self.root / 'scripts')
        (self.root / 'engine/vendor').mkdir(parents=True)
        (self.root / 'engine_pin.txt').write_text('unused expected\n')
        for command, body in [('git', 'echo different'), ('cargo', 'touch built')]:
            executable = self.root / command
            executable.write_text('#!/bin/sh\n' + body + '\n')
            executable.chmod(0o755)
        child = subprocess.run([self.root / 'scripts/build.sh'], capture_output=True, text=True,
                               env=dict(os.environ, PATH=str(self.root) + ':' + os.environ['PATH']))
        self.assertNotEqual(child.returncode, 0)
        self.assertIn('expected', child.stderr)
        self.assertFalse((self.root / 'built').exists())


class ArchiveTests(unittest.TestCase):
    def test_names_guard_direct_buckets(self):
        archive = target.Target.__new__(target.Target)
        archive.paths = {'data/a.dat': 'Data/a.dat'}
        archive.index = struct.pack('<II', 1, 0) + (8 | 20 << 31).to_bytes(7, 'little')
        self.assertEqual(archive.find('/DATA\\a.dat'), (16, 20))
        self.assertIsNone(archive.find('data/missing.dat'))
        with self.assertRaises(FileNotFoundError):
            archive.read('data/missing.dat')

    def test_only_compressed_formats_are_decoded(self):
        archive = target.Target.__new__(target.Target)
        data = b'\x10\x05\0\0\0abcde'
        with patch.object(archive, 'stored', return_value=data):
            self.assertEqual(archive.read('s_0705.dat'), data)
            self.assertEqual(archive.read('b_0705.cmp'), b'abcde')

    def test_empty_directories_are_not_files(self):
        def leaf(name):
            return struct.pack('<H', len(name)) + name + bytes(4)
        tree = struct.pack('<H', 2) + leaf(b'Font') + leaf(b'font.cmp')
        self.assertEqual(target.names(tree), ['font.cmp'])


class SmokeTests(unittest.TestCase):
    def test_requires_battle_and_clean_exit(self):
        end = 'frames=12 direct=100 interpreted=0 unmapped=0\n'
        good = 'battle_start index=42\n' + end
        self.assertTrue(smoke.passed(0, good, 42))
        for status, log in [(0, end), (7, good), (0, good.replace('42', '43')),
                            (0, good.replace('unmapped=0', 'unmapped=1')),
                            (0, good + 'WARN\n'), (0, 'battle_start index=42\n')]:
            self.assertFalse(smoke.passed(status, log, 42))

    def test_failed_part_returns_nonzero(self):
        with tempfile.TemporaryDirectory() as tmp:
            events = Path(tmp) / 'work/event'
            events.mkdir(parents=True)
            for n in range(176):
                (events / f'b_{n:04}.cmp').touch()
            with patch.object(smoke, 'ROOT', Path(tmp)), patch.object(sys, 'argv', ['smoke', '0', '88', '--timeout', '230']):
                with patch.object(smoke, 'check', side_effect=[False, True]) as check:
                    self.assertEqual(smoke.main(), 1)
                    self.assertEqual(check.call_count, 2)
                    check.assert_any_call('0000', '', 230)
