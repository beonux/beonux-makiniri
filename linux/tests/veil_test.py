#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What a person keeps to themselves is not on a screen that they share.

Run it as `lock_test.py` is run. It takes about ten seconds.
"""

import pathlib
import select
import sys
import time
import unittest

import blur_test
import share_test
import trial
from trial import ACCENT, BLACK, HERE, WINDOW

APP, OVERLAY, SHEET = "org.beonux.Secret", 3, (0x33, 0x55, 0x77)
VEIL = f"""
window-rule {{ match app-id="^{APP.replace(".", chr(92) * 2 + ".")}$"; block-out-from "screencast"; }}
layer-rule {{ match namespace="^sheet$"; block-out-from "screencast"; }}
"""


class VeilTests(blur_test.Glass):
    """One window manager with these rules for each test."""

    answer, caller = share_test.ShareTests.answer, share_test.ShareTests.caller
    next = share_test.ShareTests.next

    def call(self):
        """With a config file that hides one app and one panel."""
        self.config = pathlib.Path(self.folder.name) / "config.kdl"
        self.config.write_text(VEIL, encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.config)]

    def secret(self):
        """A window of the app that is hidden."""
        self.env["APP"] = APP
        self.start([sys.executable, str(HERE / "window.py"), bytes(share_test.OTHER).hex()]).stdout.readline()
        time.sleep(0.5)

    def test_a_window_is_seen_by_the_person_alone(self):
        """On the shared screen it is missing; alone it is black. Without the rule it is there."""
        self.secret()
        self.assertIn(bytes(share_test.OTHER), trial.colours(self.card), "the person sees it")
        whole = self.next(self.caller("screen"))[2:]
        self.assertIn(bytes(WINDOW).hex(), whole)
        self.assertNotIn(bytes(share_test.OTHER).hex(), whole)
        self.assertEqual(self.next(self.caller("1"))[2:], share_test.names(BLACK))
        self.config.write_text("", encoding="utf-8")
        time.sleep(1)
        self.assertIn(bytes(share_test.OTHER).hex(), self.next(self.caller("screen"))[2:])

    def test_a_hidden_window_leaves_no_shadow_for_others(self):
        """Alone on a light ground a window has a soft shadow in many greys. The person sees them, and the others do not."""
        self.config.write_text(VEIL.partition("layer-rule")[0] + "layout { shadow { on; }; }\n", encoding="utf-8")
        time.sleep(1)
        program = self.program()
        self.sheet(program, blur_test.BACKGROUND, blur_test.LIGHT, blur_test.LIGHT)
        self.act("CloseWindow", id=None)
        time.sleep(1)
        ground = trial.colours(self.card)
        self.secret()
        self.assertGreater(len(trial.colours(self.card) - ground), 20, "the window and its shadow")
        self.assertEqual({bytes.fromhex(word) for word in self.next(self.caller("screen"))[2:]}, ground)

    def camera(self):
        """The colours in a picture that the person takes."""
        camera = self.start([sys.executable, str(HERE / "camera.py"), "all", "now"])
        return camera.communicate(timeout=5)[0].split()[2:]

    def test_a_picture_shows_what_a_person_sees_but_no_password(self):
        """One word leaves a window out of a shared screen, the other out of pictures too."""
        self.secret()
        self.assertIn(bytes(share_test.OTHER).hex(), self.camera())
        for word in "screen-capture", "a-word-that-nobody-knows":
            self.config.write_text(VEIL.replace("screencast", word), encoding="utf-8")
            time.sleep(1)
            self.assertIn(bytes(share_test.OTHER), trial.colours(self.card), "the person sees it")
            self.assertNotIn(bytes(share_test.OTHER).hex(), self.camera())
            self.assertIn(bytes(WINDOW).hex(), self.camera())
            path = pathlib.Path(self.folder.name) / "alone.png"
            self.act("ScreenshotWindow", id=None, path=str(path), write_to_disk=True, show_pointer=False)
            self.assertFalse(path.exists(), "the hidden window has the focus, and no picture of its own")
            self.assertNotIn(bytes(share_test.OTHER).hex(), self.next(self.caller("screen"))[2:])

    def test_a_title_hides_one_window_of_an_app(self):
        """The same app with another title is shared."""
        rule = 'window-rule { match app-id="^shell$" title="^Demande d’accès$"; block-out-from "screencast"; }'
        self.config.write_text(rule, encoding="utf-8")
        time.sleep(1)
        self.env.update(APP="shell", TITLE="Demande d’accès")
        window = [sys.executable, str(HERE / "window.py")]
        self.start([*window, bytes(share_test.OTHER).hex()]).stdout.readline()
        time.sleep(0.5)
        self.assertIn(bytes(share_test.OTHER), trial.colours(self.card), "the person sees it")
        self.assertNotIn(bytes(share_test.OTHER).hex(), self.next(self.caller("screen"))[2:])
        self.env["TITLE"] = "Another"
        self.start([*window, bytes(share_test.OTHER).hex()]).stdout.readline()
        time.sleep(0.5)
        self.assertIn(bytes(share_test.OTHER).hex(), self.next(self.caller("screen"))[2:])

    def test_a_rule_lets_a_window_float(self):
        """A question without a parent, such as that of the keyring, stands over the others at its own size."""
        for floats, size in ("true", [300, 200]), ("false", None):
            self.config.write_text(f'window-rule {{ match app-id="^ask$"; open-floating {floats}; }}', encoding="utf-8")
            time.sleep(1)
            self.env["APP"] = "ask"
            self.start([sys.executable, str(HERE / "window.py"), bytes(share_test.OTHER).hex()]).stdout.readline()
            time.sleep(0.5)
            newest = max(self.ask("Windows")["Ok"]["Windows"], key=lambda w: w["id"])
            self.assertEqual((newest["app_id"], newest["is_floating"]), ("ask", size is not None))
            if size:
                self.assertEqual(newest["layout"]["window_size"], size)

    def test_a_window_that_floats_may_choose_another_size_later(self):
        """A film that begins has another shape. Its middle stays, and it is never larger than the room."""
        self.config.write_text('window-rule { match app-id="^film$"; open-floating true; }', encoding="utf-8")
        time.sleep(1)
        self.env["APP"] = "film"
        film = self.start([sys.executable, str(HERE / "window.py"), bytes(share_test.OTHER).hex()])
        film.stdout.readline()
        for wish, given in ("640x360", [640, 360]), ("300x400", [300, 400]), ("9000x9000", None):
            with self.subTest(wish):
                before = self.film()
                print(wish, file=film.stdin, flush=True)
                time.sleep(0.5)
                after = self.film()
                if given:
                    self.assertEqual(after["window_size"], given)
                    middle = [
                        [at + size / 2 for at, size in zip(each["tile_pos_in_workspace_view"], each["window_size"], strict=True)]
                        for each in (before, after)
                    ]
                    self.assertEqual(*middle)
                else:
                    (output,) = self.ask("Outputs")["Ok"]["Outputs"].values()
                    self.assertLessEqual(after["window_size"][0], output["logical"]["width"])
                    self.assertLessEqual(after["window_size"][1], output["logical"]["height"])

    def film(self):
        """Where the newest window stands."""
        return max(self.ask("Windows")["Ok"]["Windows"], key=lambda w: w["id"])["layout"]

    def test_a_panel_is_seen_by_the_person_alone(self):
        """What lies under it is shared, as if it were not there."""
        colour = int.from_bytes(bytes(SHEET), "big") | 0xFF000000
        program = self.program()
        self.sheet(program, OVERLAY, colour, colour)
        self.sees(SHEET)
        seen = self.next(self.caller("screen"))[2:]
        self.assertEqual(trial.without_handle(seen), share_test.names(BLACK, WINDOW, ACCENT))


class NamedTests(blur_test.Glass):
    """Pictures of the screen only for programs that the config file names."""

    def call(self):
        """Python is named, and the window manager starts a camera of its own, once the window is there."""
        python = str(pathlib.Path(sys.executable).resolve())
        self.config, self.shot = (pathlib.Path(self.folder.name) / name for name in ("config.kdl", "shot"))
        code = self.config.with_name("later.py")
        code.write_text(
            f"import runpy, sys, time\ntime.sleep(3)\nsys.path.insert(0, {str(HERE)!r})\n"
            f"sys.stdout = open({str(self.shot)!r}, 'w')\nsys.argv[1:] = ['all', 'now']\n"
            f"runpy.run_path({str(HERE / 'camera.py')!r}, run_name='__main__')\n",
            encoding="utf-8",
        )
        self.start_of_all = f'spawn-at-startup "{python}" "{code}"\n'
        self.config.write_text(f'{self.start_of_all}pictures-by "{python}"\n', encoding="utf-8")
        return [trial.PROGRAM, "-c", str(self.config)]

    camera = VeilTests.camera

    def test_only_the_session_starts_a_program_that_may_look(self):
        """The camera of the session has its picture. The same one in the hands of the test, which is not named, has none."""
        time.sleep(4)
        seen = self.shot.read_text(encoding="utf-8").split()[2:]
        self.assertEqual(trial.without_handle(seen), share_test.names(BLACK, WINDOW, ACCENT))
        self.assertEqual(self.camera(), [])
        shares = self.start([sys.executable, str(HERE / "caller.py"), "screen"])
        self.assertEqual(shares.communicate(timeout=5)[0], "", "nor does it get the screen as a film")
        alone = pathlib.Path(self.folder.name) / "alone.png"
        self.assertIn("Err", self.act("ScreenshotWindow", id=1, path=str(alone)), "nor a window over the socket")
        self.assertFalse(alone.exists())
        self.config.write_text(self.start_of_all, encoding="utf-8")
        time.sleep(1)
        self.assertEqual(trial.without_handle(self.camera()), share_test.names(BLACK, WINDOW, ACCENT), "without the line each one may")

    def test_a_stranger_cannot_draw_what_a_person_answers(self):
        """A click on the pill or on the question of an agent counts as their word. Another name is anybody's."""
        for part, line, drawn in (
            ("pill", f'pictures-by "{sys.executable}"', False),
            ("agent", f'pictures-by "{sys.executable}"', False),
            ("bar", f'pictures-by "{sys.executable}"', True),
            ("pill", "", True),
        ):
            with self.subTest(part, line=line):
                self.config.write_text(line, encoding="utf-8")
                time.sleep(1)
                shown = self.start([sys.executable, str(HERE / "guest.py"), part])
                self.assertEqual(bool(select.select([shown.stdout], [], [], 2)[0]), drawn)
                shown.kill()


if __name__ == "__main__":
    unittest.main()
