#!/usr/bin/env python3
"""tools/smoke.py PART OF [OPTIONS] starts USA battles from the cem2 checkpoint.
Run parts 0 8 through 7 8 concurrently. Failed runs keep their logs and captures.
"""
import argparse
import re
import shutil
import subprocess
import sys
from uuid import uuid4

from run import ROOT, battle, run_dir

SCRIPT = 'A w100 B w60 up w40 A w90 A w90 ' + ' '.join(['up w4 A w12'] * 150)


def passed(status, log, expected):
    starts = re.findall(r'^battle_start index=(\d+)$', log, re.M)
    summary = re.search(r'^frames=\d+ direct=\d+ interpreted=\d+ unmapped=0$', log, re.M)
    return (status == 0 and starts[:1] == [str(expected)] and bool(summary)
            and not re.search(r'panic|error|warn|unknown|^fault ', log, re.I | re.M))


def check(number, options, timeout):
    expected = battle(number)
    name = f'sm{number}-{uuid4().hex[:10]}'
    path = run_dir(name)
    child = subprocess.run([sys.executable, ROOT / 'tools/run.py', name, SCRIPT,
                            '--after', 'cem2', '--battle', number, '--fixes', 'all',
                            '--option', options, '--every', '1500', '--start', '221700',
                            '--timeout', str(timeout)], capture_output=True, text=True)
    log = path / 'log.txt'
    if log.is_file() and passed(child.returncode, log.read_text(), expected):
        print(number, 'ok', flush=True)
        shutil.rmtree(path)
        return True
    print(number, 'BAD', path, child.returncode, child.stderr[-400:], flush=True)
    return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('part', type=int)
    parser.add_argument('of', type=int)
    parser.add_argument('options', nargs='?', default='')
    parser.add_argument('--timeout', type=int, default=180, help='seconds per battle (default 180)')
    args = parser.parse_args()
    if args.timeout < 1:
        parser.error('Expected a positive timeout')
    numbers = sorted(f.stem[2:] for f in (ROOT / 'work/event').glob('b_*.cmp') if f.is_file())
    if len(numbers) != 176:
        parser.error(f'Expected 176 battle scripts, found {len(numbers)}')
    if not 0 <= args.part < args.of <= len(numbers):
        parser.error('Expected 0 <= PART < OF <= number of battles')
    failures = 0
    for number in numbers[args.part::args.of]:
        if not check(number, args.options, args.timeout):
            failures += 1
    return int(failures != 0)


if __name__ == '__main__':
    sys.exit(main())
