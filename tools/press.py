#!/usr/bin/env python3
"""tools/press.py "w2 Return w1 Tab drag:-200,0": press keys on the hidden display of headless-window.sh. Run it inside that script only.

wN waits N seconds, KEY taps, KEY:N holds for N seconds, at:X,Y puts the mouse there, drag:X,Y pulls with the left button."""
import sys
import time
import gi
gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib

CODES = {'Escape': 1, 'Tab': 15, 'Q': 16, 'W': 17, 'E': 18, 'T': 20, 'I': 23, 'O': 24, 'LeftBracket': 26, 'RightBracket': 27,
         'Return': 28, 'A': 30, 'S': 31, 'D': 32, 'X': 45, 'C': 46, 'Up': 103, 'Left': 105, 'Right': 106, 'Down': 108,
         'F11': 87, 'F12': 88, 'Shift': 42, 'Space': 57} | {f'F{n}': 58 + n for n in range(1, 11)}
NAME = 'org.gnome.Mutter.RemoteDesktop'
bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(path, face, method, kind=None, *values):
    args = GLib.Variant(kind, values) if kind else None
    return bus.call_sync(NAME, path, face, method, args, None, 0, -1, None)


def do(method, kind=None, *values):
    return call(session, NAME + '.Session', method, kind, *values)


session, = call('/org/gnome/Mutter/RemoteDesktop', NAME, 'CreateSession').unpack()
do('Start')
began = time.monotonic()
# The first key only gives a new window the focus (use unbound F7 so F9/F10 capture shortcuts are not triggered).
for step in ['F7', *sys.argv[1].split()]:
    name, _, value = step.partition(':')
    print('press', round(time.monotonic() - began, 1), step, flush=True)
    if name[0] == 'w':
        time.sleep(float(name[1:]))
    elif name == 'at':
        x, y = map(float, value.split(','))
        # By way of the bottom right: the top left corner opens GNOME's overview.
        do('NotifyPointerMotionRelative', '(dd)', 5000., 5000.)
        do('NotifyPointerMotionRelative', '(dd)', x - 1919, y - 1079)
        # A second motion, or the window under it only learns of the pointer after the click.
        time.sleep(.2)
        do('NotifyPointerMotionRelative', '(dd)', 0., 0.)
        time.sleep(.2)
    elif name == 'drag':
        x, y = map(float, value.split(','))
        do('NotifyPointerButton', '(ib)', 272, True)
        for _ in range(20):
            time.sleep(.03)
            do('NotifyPointerMotionRelative', '(dd)', x / 20, y / 20)
        do('NotifyPointerButton', '(ib)', 272, False)
    else:
        do('NotifyKeyboardKeycode', '(ub)', CODES[name], True)
        time.sleep(float(value or .1))
        do('NotifyKeyboardKeycode', '(ub)', CODES[name], False)
do('Stop')
