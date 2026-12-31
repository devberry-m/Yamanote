#!/usr/bin/env python3
"""Play a scripted session without a window and make one picture of the captures.

  tools/run.py NAME "w300 A w60 down*2 A w200" --every 100
Steps: wN waits N frames; a button name taps it (A*3 taps three times); A:60 holds it for 60 frames;
  t:X,Y taps the touch screen; c:X,Y:N holds the circle pad (-1..1, up is +) for N frames.
Everything lands in work/runs/NAME, with a checkpoint of its last frame. --after OTHER goes on from there."""
import argparse, re, pathlib, shutil, subprocess, sys, tempfile, time
from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parent.parent
BITS = dict(A=1, B=2, select=4, start=8, right=0x10, left=0x20, up=0x40, down=0x80, R=0x100, L=0x200, X=0x400, Y=0x800)

def steps(script, at=0, lines=None):
    """The recording for a script, and the frame it ends on. With `lines`, it goes on from that recording."""
    lines = lines or ['clock 4000000000000']  # a fixed date makes runs repeat exactly
    if at:
        # A cut or exploration can end with a button still held.
        lines.append(f'{at} 0 0 0 -1 -1')

    def hold(n, bits=0, touch=(-1, -1), stick=(0.0, 0.0)):
        nonlocal at
        if n < 1:
            raise ValueError('A press must last at least one frame')
        lines.append(f'{at} {bits:x} {stick[0]} {stick[1]} {touch[0]} {touch[1]}'); at += n
        lines.append(f'{at} 0 0.0 0.0 -1 -1'); at += 10
    for step in script.split():
        if step[0] == 'w' and step[1:].isdigit(): at += int(step[1:]); continue
        name, *rest = step.split(':')
        pair = lambda kind: tuple(map(kind, rest[0].split(',')))
        if name == 't' and len(rest) == 1:
            x, y = pair(int)
            if not (0 <= x < 320 and 0 <= y < 240):
                raise ValueError('Touch outside the lower screen')
            hold(5, touch=(x, y))
        elif name == 'c' and len(rest) == 2:
            x, y = pair(float)
            if not (-1 <= x <= 1 and -1 <= y <= 1):
                raise ValueError('Circle coordinates must be in -1..1')
            hold(int(rest[1]), stick=(x, y))
        elif len(rest) == 1:
            hold(int(rest[0]), BITS[name])
        elif rest:
            raise ValueError(f'Invalid step {step}')
        else:
            name, repeat, times = name.partition('*')
            count = int(times) if repeat else 1
            if count < 1:
                raise ValueError('A repeat count must be positive')
            for _ in range(count):
                hold(5, BITS[name])
    return '\n'.join(lines) + '\n', at

def battle(name):
    """The place of a battle in the game's own list."""
    d = (ROOT / 'work/code/code.bin').read_bytes(); at = lambda o: int.from_bytes(d[o:o + 4], 'little') - 0x100000
    for i in range(0xbf):
        if d.startswith(name.encode() + b'\0', at(0x2311b4 + 4 * i)):
            return i
    raise ValueError(f'Unknown battle {name}')


def script_commands():
    """The functions behind the commands of the game's event scripts, by number."""
    d = (ROOT / 'work/code/code.bin').read_bytes()
    all = [int.from_bytes(d[o:o + 4], 'little') for o in range(0x2316d0, 0x2316d0 + 4 * 241, 4)]
    return ','.join(f'{a:x}' for a in dict.fromkeys(all) if 0x100000 <= a < 0x2f2000)


def run_dir(name):
    if not name or name in ('.', '..') or '/' in name or '\\' in name:
        raise ValueError(f'Expected a single run name, got {name!r}')
    path = ROOT / 'work/runs' / name
    if path.is_symlink() or (path.exists() and not path.is_dir()):
        raise ValueError(f'Expected a run directory, got {path}')
    return path


def publish(staged, destination):
    """Keep the last good run until its replacement is complete."""
    backup = pathlib.Path(tempfile.mkdtemp(dir=destination.parent, prefix='.previous-'))
    old = backup / 'run'
    destination.rename(old)
    try:
        staged.rename(destination)
    except BaseException:
        old.rename(destination)
        raise
    finally:
        if not old.exists():
            backup.rmdir()
    shutil.rmtree(backup)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('name')
    p.add_argument('script', nargs='?', default='')
    p.add_argument('--every', type=int, default=0)
    p.add_argument('--dump', default='')
    p.add_argument('--frames', type=int, default=0)
    p.add_argument('--after', default='')
    p.add_argument('--saves', default='', help='start from power-on with the saves of that run')
    p.add_argument('--start', type=int, default=0, help='with --every: the first frame to capture')
    p.add_argument('--sound', action='store_true', help='also write sound.wav')
    p.add_argument('--draws', action='store_true', help='list the draws of every captured frame')
    p.add_argument('--layout', help='also draw the captured frames as one screen')
    p.add_argument('--size', default='', help='of the one-screen pictures, 1280x720 if not given')
    p.add_argument('--explore', default='', help='let the player play by itself, with this seed')
    p.add_argument('--resolution', default='')
    p.add_argument('--snapshot', default='')
    p.add_argument('--until', default='', help='end 60 frames after this screen (City, Status, ...) appears')
    p.add_argument('--interpret', action='store_true', help='without the compiler')
    p.add_argument('--fixes', default='', help='switch these repairs on: all, or their names with commas')
    p.add_argument('--option', default='', help='other choices of the options menu: "fights=Harder,voices=On"')
    p.add_argument('--battle', default='', help='load this battle instead of the next one, by name: 0812')
    p.add_argument('--poke', action='append', default=[], help='FRAMES:ADDRESS:BYTES (hex): change memory this many frames after the start')
    p.add_argument('--trace', default='', help='print the calls of these game functions, or with "script" the commands of event scripts, into log.txt')
    p.add_argument('--columns', type=int, default=5)
    p.add_argument('--replace', action='store_true', help='replace an existing run only after success')
    p.add_argument('--timeout', type=int, help='maximum seconds per player invocation')
    a = p.parse_args()
    try:
        return run(a)
    except (ValueError, OSError, KeyError, IndexError) as error:
        p.error(str(error))


def run(a):
    destination = run_dir(a.name)
    if a.after and a.saves:
        raise ValueError('Choose either --after or --saves')
    if a.frames < 0 or a.columns < 1 or a.every < 0 or (a.timeout is not None and a.timeout <= 0):
        raise ValueError('Invalid frames, columns, capture interval or timeout')
    source = run_dir(a.after or a.saves) if a.after or a.saves else None
    if source:
        if not source.is_dir():
            raise ValueError(f'Missing run {source}')
        if destination.exists() and destination.samefile(source):
            raise ValueError('Output must differ from the source run')
    replacing = destination.exists()
    if replacing and not a.replace:
        raise ValueError(f'{destination} exists. Choose another name or pass --replace')
    resume, begin, lines = None, 0, None
    if a.after:
        resume = max(source.glob('scene-*.local'), key=lambda f: int(f.stem[6:]), default=None)
        if not resume:
            raise ValueError(f'No checkpoint in {source}')
        begin = int(resume.stem[6:])
        lines = [l for l in (source / 'inputs.txt').read_text().splitlines()
                 if l.startswith('clock ') or int(l.split()[0]) < begin]
    text, end = steps(a.script, begin, lines)
    frames = max(a.frames, end + 60)
    dump = {frames} | {int(n) for n in a.dump.split(',') if n}
    if a.every:
        dump.update(range(max(begin + a.every, a.start), frames + 1, a.every))
    destination.parent.mkdir(parents=True, exist_ok=True)
    if replacing:
        out = pathlib.Path(tempfile.mkdtemp(dir=destination.parent, prefix='.replacement-'))
    else:
        out = destination
        out.mkdir()
    try:
        if source and (a.saves or (source / 'user').exists()):
            shutil.copytree(source / 'user', out / 'user')
        result = play(a, out, resume, begin, text, frames, dump)
        if result:
            return result
        if replacing:
            publish(out, destination)
        if (destination / 'sheet.png').exists():
            print(destination / 'sheet.png')
        return 0
    finally:
        if replacing and out.exists():
            print(f'Unpublished run retained at {out}', file=sys.stderr)


def play(a, out, resume, begin, text, frames, dump):
    (out / 'inputs.txt').write_text(text)
    cmd = [ROOT / 'target/release/yamanote', '--game', ROOT / 'dump/dso-usa.decrypted.3ds',
           '--headless', '--replay', out / 'inputs.txt']
    if resume: cmd += ['--resume', resume]
    if a.layout: cmd += ['--layout', a.layout] + (['--size', a.size] if a.size else [])
    if a.resolution: cmd += ['--resolution', a.resolution]
    if a.explore: cmd += ['--explore', a.explore]
    if a.draws: cmd.append('--draws')
    if a.interpret: cmd.append('--interpret')
    if a.fixes: cmd += ['--fixes', a.fixes]
    if a.option: cmd += ['--option', a.option]
    if a.battle: cmd += ['--battle', str(battle(a.battle))]
    if a.trace: cmd += ['--trace', script_commands() if a.trace == 'script' else a.trace]
    if a.poke: cmd += ['--poke', ','.join(f'{begin + int(q.split(":")[0])}:' + q.split(':', 1)[1] for q in a.poke)]
    if a.snapshot: cmd += ['--snapshot', a.snapshot]

    def invoke(data, args):
        log = data / 'log.txt'
        with log.open('w') as stream:
            try:
                child = subprocess.run(cmd + ['--data', data, '--frames', str(frames)] + args,
                                       stdout=stream, stderr=subprocess.STDOUT, timeout=a.timeout)
                return child.returncode
            except subprocess.TimeoutExpired:
                print('Player timed out', file=stream)
                return 124

    began = time.monotonic()
    if a.until:
        with tempfile.TemporaryDirectory(dir=out) as tmp:
            probe = pathlib.Path(tmp)
            if (out / 'user').exists():
                shutil.copytree(out / 'user', probe / 'user')
            result = invoke(probe, [])
            if result:
                shutil.copyfile(probe / 'log.txt', out / 'log.txt')
                print('Screen search failed', file=sys.stderr)
                return result
            pattern = rf'^screen frame=(\d+) {re.escape(a.until)}$'
            seen = [int(m[1]) for m in re.finditer(pattern, (probe / 'log.txt').read_text(), re.M)
                    if int(m[1]) > begin + 120]
        if seen:
            frames = seen[0] + 60
            dump = {n for n in dump if n < frames} | {frames}
            text = ''.join(l + '\n' for l in text.splitlines()
                           if l.startswith('clock ') or int(l.split()[0]) < frames)
            (out / 'inputs.txt').write_text(text)
        print(a.until, 'at', seen[:1])
    args = ['--dump', ','.join(map(str, sorted(dump))), '--checkpoint', str(frames)]
    if a.sound: args += ['--sound', out / 'sound.wav']
    result = invoke(out, args)
    print((out / 'log.txt').read_text()[-1500:])
    print(f'exit {result}, {time.monotonic() - began:.0f} s')
    if result:
        return result
    if not (out / f'scene-{frames}.local').is_file():
        raise ValueError('Player exited without producing the requested checkpoint')
    if a.explore:
        kept = [l for l in text.splitlines() if l.startswith('clock ') or int(l.split()[0]) < begin]
        (out / 'inputs.txt').write_text('\n'.join(kept) + '\n' + (out / 'explored.txt').read_text())
    shots = []
    for top in sorted((out / 'captures').glob('top-*.ppm'), key=lambda f: int(f.stem[4:])):
        n = top.stem[4:]; t = Image.open(top); b = Image.open(top.with_name(f'bottom-{n}.ppm'))
        im = Image.new('RGB', (t.width, t.height + b.height + 12), (60, 60, 60))
        im.paste(t, (0, 12)); im.paste(b, ((t.width - b.width) // 2, t.height + 12)); ImageDraw.Draw(im).text((4, 0), n, fill=(255, 255, 0)); shots.append(im)
    if shots:
        w, h = shots[0].size; cols = min(a.columns, len(shots)); sheet = Image.new('RGB', (cols * w, -(-len(shots) // cols) * h))
        for i, im in enumerate(shots): sheet.paste(im, (i % cols * w, i // cols * h))
        sheet.save(out / 'sheet.png')
    return 0


if __name__ == '__main__':
    sys.exit(main())
