#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""What an agent may click and write, and where it never can.

Run it as `session_test.py` is run. It takes about forty seconds.
"""

import itertools
import pathlib
import queue
import sys
import threading
import time
import unittest

import trial
from agent_test import SECRET, Agents, colours
from keyboard import keyboard, pointer
from trial import HERE

LEFT, RIGHT, MIDDLE = 0x110, 0x111, 0x112
SHIFT, CONTROL, ALT = 1, 4, 8


class Acts(Agents):
    """An agent beside a window that says what it hears."""

    def window(self, name="org.beonux.Hears", colour="337755", *more):
        """One with this app name. What it hears comes from the function."""
        program = self.start([sys.executable, str(HERE / "hears.py"), name, colour, *more])
        lines = queue.Queue()

        def read():
            for line in program.stdout:
                lines.put(line.strip())

        threading.Thread(target=read, daemon=True).start()

        def hears(wait=0.4):
            """All that it heard until now."""
            time.sleep(wait)
            return [lines.get() for _ in range(lines.qsize())]

        while not lines.get(timeout=5).startswith("ready"):
            pass
        time.sleep(0.4)
        hears(0)
        return hears

    def allowed_to_act(self, go):
        """An agent that may click and type."""
        return self.allowed(go, asks=True, may=True)[0]

    @staticmethod
    def click(agent, picture, x=0.5, y=0.5, **more):
        """Click at this part of a picture."""
        at = {"picture": picture["id"], "x": int(picture["width"] * x), "y": int(picture["height"] * y)}
        return agent.ask({"Click": {**at, **more}})


class ClickTests(Acts):
    """The pointer and the wheel."""

    def test_an_agent_clicks_on_what_it_sees(self):
        """In the middle of a window of which it has a small picture."""
        hears = self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            self.assertTrue(self.told()["use"])
            picture = agent.see(window=2, largest=300)["Picture"]
            hears(0)
            self.assertEqual(self.click(agent, picture), "Handled")
            heard = hears()
            _, left, top = next(line for line in heard if line.startswith("at ")).split()
            _, area = self.place(2)
            self.assertAlmostEqual(int(left), area[0] / 2, delta=4)
            self.assertAlmostEqual(int(top), area[1] / 2, delta=4)
            self.assertEqual([w for w in heard if "button" in w], [f"button {LEFT} 1", f"button {LEFT} 0"])
            self.assertEqual(self.click(agent, picture, button="right", count=2), "Handled")
            self.assertEqual([w for w in hears() if "button" in w], [f"button {RIGHT} 1", f"button {RIGHT} 0"] * 2)
            self.assertEqual(self.click(agent, picture, button="middle"), "Handled")
            self.assertEqual([w for w in hears() if "button" in w], [f"button {MIDDLE} 1", f"button {MIDDLE} 0"])
            self.assertIn("Picture", agent.see(), "its own click is no person who comes")

    def place(self, window):
        """Where a window is, and its size, as the desktop says."""
        layout = next(w["layout"] for w in self.ask("Windows")["Ok"]["Windows"] if w["id"] == window)
        return layout.get("tile_pos_in_workspace_view"), layout["window_size"]

    def test_the_wheel_turns_where_the_agent_points(self):
        """Down is more than 0, as with a real one."""
        hears = self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            picture = agent.see(window=2)["Picture"]
            hears(0)
            at = {"picture": picture["id"], "x": picture["width"] // 2, "y": picture["height"] // 2}
            self.assertEqual(agent.ask({"Scroll": {**at, "down": 2, "right": -1}}), "Handled")
            self.assertEqual({w for w in hears() if "axis" in w}, {"axis 0 30", "axis 1 -15"})

    def test_a_click_on_an_old_picture_does_nothing(self):
        """Where another window is now. One that is where it was is still the one that was seen."""
        with pointer() as go:
            agent = self.allowed_to_act(go)
            old = agent.see()["Picture"]
            hears = self.window()
            answers = {self.click(agent, old, x / 10) for x in range(1, 10)}
            self.assertIn("changed", answers)
            self.assertLessEqual(answers, {"changed", "no_window", "Handled"})
            self.assertEqual([w for w in hears() if "button" in w], [])
            new = agent.see()["Picture"]
            self.assertEqual(self.click(agent, old), "changed", "only the newest one counts")
            beside = {"picture": new["id"], "x": 9999, "y": 0}
            self.assertEqual(agent.ask({"Click": beside}), "changed")
            self.assertEqual([w for w in hears() if "button" in w], [])


class NotedTests(Acts):
    """What a person can read later of what an agent did."""

    def test_a_person_can_read_later_what_an_agent_did(self):
        """How often and in which app, and nothing of what it wrote or saw."""
        self.window()
        with pointer() as go:
            agent, shown = self.allowed(go, asks=True, may=True)
            self.assertEqual([line[2] for line in self.noted()], ["working"], "it stands there from the yes on")
            picture = agent.see(window=2)["Picture"]
            self.assertEqual(self.click(agent, picture), "Handled")
            self.assertEqual(agent.ask({"Type": {"text": "secret"}}), "Handled")
            self.assertEqual(self.through(shown, "Stop"), "Ok")
            agent.until("ended")
        (line,) = self.noted()
        self.assertGreater(int(line[1]), int(line[0]))
        self.assertEqual(line[2:], ["stopped", "use", "1", "1", "1", "Codex", "org.beonux.Hears"])
        file = pathlib.Path(self.folder.name) / "beonux/agents.tsv"
        self.assertEqual(file.stat().st_mode & 0o777, 0o600)


class LetterTests(Acts):
    """The keyboard."""

    def test_text_arrives_as_it_is_written(self):
        """With the keys that must be held for it, and nothing else."""
        hears = self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            agent.see()
            hears(0)
            self.assertEqual(agent.ask({"Type": {"text": "aA!\n"}}), "Handled")
            keys = ["key 30 1", "key 30 0", f"held {SHIFT}", "key 30 1", "key 30 0", "held 0"]
            keys += [f"held {SHIFT}", "key 2 1", "key 2 0", "held 0", "key 28 1", "key 28 0"]
            heard = [w for w in hears() if w.startswith(("key", "held"))]
            self.assertEqual(self.changes(heard), self.changes(keys))
            self.assertEqual(agent.ask({"Type": {"text": "a\u00e9"}}), "untypable")
            self.assertEqual(hears(), [], "all or nothing")

    @staticmethod
    def changes(words):
        """The keys, each with what is held then."""
        held, found = "held 0", []
        for word in words:
            if word.startswith("held"):
                held = word
            else:
                found.append((word, held))
        return found

    def test_a_tab_goes_to_the_next_field(self):
        """It is a letter for the agent and a key for the app."""
        hears = self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            agent.see()
            hears(0)
            self.assertEqual(agent.ask({"Type": {"text": "\t"}}), "Handled")
            self.assertEqual([w for w in hears() if w.startswith("key")], ["key 15 1", "key 15 0"])

    def test_a_chord_goes_to_the_app_and_never_to_the_desktop(self):
        """Super belongs to the person."""
        hears = self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            agent.see()
            hears(0)
            self.assertEqual(agent.ask({"Press": {"keys": "Ctrl+Shift+S"}}), "Handled")
            held = f"held {SHIFT | CONTROL}"
            self.assertEqual(self.changes(hears()), [("key 31 1", held), ("key 31 0", held)])
            self.assertEqual(agent.ask({"Press": {"keys": "Alt+F4"}}), "Handled")
            self.assertEqual(self.changes(hears()), [("key 62 1", f"held {ALT}"), ("key 62 0", f"held {ALT}")])
            self.assertEqual(agent.ask({"Press": {"keys": "Super+Q"}}), "off_limits")
            for wrong in "NoSuchKey", "Hyper+A", "Ctrl+":
                self.assertEqual(agent.ask({"Press": {"keys": wrong}}), "untypable", wrong)
            self.assertEqual(hears(), [])
            self.assertEqual(len(self.ask("Windows")["Ok"]["Windows"]), 2)

    def test_letters_never_go_to_a_window_that_came_in_between(self):
        """The agent has to see it first."""
        self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            self.assertEqual(agent.ask({"Type": {"text": "a"}}), "changed", "it has seen nothing yet")
            agent.see()
            self.assertEqual(agent.ask({"Type": {"text": "a"}}), "Handled")
            other = self.window(colour="773355")
            self.assertEqual(agent.ask({"Type": {"text": "a"}}), "changed")
            self.assertEqual([w for w in other() if "key" in w], [])
            self.assertEqual(agent.ask({"Focus": {"window": 2}}), "Handled")
            self.assertEqual(agent.ask({"Type": {"text": "a"}}), "Handled")
            self.assertEqual([w for w in other() if "key" in w], [])


class TerminalTests(Acts):
    """A terminal needs a yes of its own."""

    GREEN = (0x33, 0x77, 0x55)

    def terminal(self, *window):
        """A window with a terminal, and what it hears."""
        return self.window(*window or ("kitty",))

    def answer(self, go, shown, yes, press=True):
        """What the person says to the open question."""
        time.sleep(1.2)
        if press:
            go(0.5, 0.03)
            time.sleep(0.2)
        return self.through(shown, {"Answer": {"serial": self.serial(), "yes": yes}})

    def test_no_terminal_is_read_or_used_before_its_own_yes(self):
        """By its name and by what it does. It is not on a picture, and its title is in no list."""
        for at, window in enumerate((("kitty",), ("org.beonux.Editor", "337755", "ptmx")), 2):
            with self.subTest(window[0]), pointer() as go:
                hears = self.terminal(*window)
                agent = self.allowed_to_act(go)
                self.assertIn(bytes(self.GREEN), trial.colours(self.card), "the person sees it")
                self.assertNotIn(self.GREEN, colours(agent.see()["Picture"]["path"])[2])
                self.assertEqual(agent.see(window=at), "terminal")
                self.assertEqual({w["title"] for w in agent.ask("Windows")["Windows"] if w["id"] == at}, {""})
                hears(0)
                self.assertEqual(agent.ask({"Focus": {"window": at}}), "terminal")
                self.assertEqual(agent.ask({"Type": {"text": "yes\n"}}), "terminal")
                self.assertIn("terminal", {self.click(agent, agent.see()["Picture"], x / 10) for x in range(1, 10)})
                self.assertEqual(hears(), [])
                agent.ask("End")
                time.sleep(0.3)

    def test_an_agent_has_no_other_way_to_a_terminal(self):
        """Its connection takes no picture as a tool does, and hears of no title in the lists for the shell."""
        self.terminal()
        path = pathlib.Path(self.folder.name) / "terminal.png"
        with pointer() as go:
            agent = self.allowed_to_act(go)
            wish = {"id": 2, "path": str(path), "write_to_disk": True, "show_pointer": False}
            self.assertIn("Err", agent.ask_plainly({"Action": {"ScreenshotWindow": wish}}))
            self.assertFalse(path.exists())
            windows = agent.ask_plainly("Windows")["Ok"]["Windows"]
            self.assertEqual({w["title"] for w in windows if w["id"] == 2}, {""})
            self.assertEqual(agent.ask_plainly("FocusedWindow")["Ok"]["FocusedWindow"]["title"], "")
            self.assertEqual(agent.ask_plainly("EventStream"), {"Ok": "Handled"})
            time.sleep(0.4)
            agent.socket.sendall(b'"Version"\n')
            told = list(itertools.takewhile(lambda line: "Version" not in line, agent.lines))
            self.assertIn("WindowsChanged", str(told))
            self.assertNotIn("kitty says", str(told))
            self.assertIn("kitty says", str(self.ask("Windows")), "the shell hears it")

    def test_a_terminal_with_the_name_of_our_settings_is_not_seen(self):
        """A program chooses its own name. There is no question about it either."""
        self.terminal("org.beonux.Settings", "337755", "ptmx")
        with pointer() as go:
            agent = self.allowed_to_act(go)
            self.assertNotIn(self.GREEN, colours(agent.see()["Picture"]["path"])[2])
            self.assertEqual(agent.see(window=2), "no_window")
            self.assertNotIn(2, [w["id"] for w in agent.ask("Windows")["Windows"]])
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "off_limits")

    def test_a_window_stays_a_terminal_when_its_program_has_ended(self):
        """What was written there may still be seen."""
        with pointer() as go:
            agent = self.allowed_to_act(go)
            window = [sys.executable, str(HERE / "hears.py"), "org.beonux.Editor", "337755", "ptmx"]
            program = self.start(window)
            program.stdout.readline()
            time.sleep(0.4)
            self.assertEqual(agent.see(window=2), "terminal")
            print(file=program.stdin, flush=True)
            time.sleep(0.4)
            self.assertEqual(agent.see(window=2), "terminal")

    def test_a_yes_opens_this_terminal_and_no_other(self):
        """The next one is a new question."""
        with pointer() as go:
            hears = self.terminal()
            self.terminal("org.beonux.Terminal", "773355")
            agent, shown = self.allowed(go, asks=True, may=True)
            self.act("ToggleOverview")
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "no_window")
            self.act("ToggleOverview")
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "asking")
            agent.until("asked")
            told = self.told()
            self.assertEqual((told["state"], bool(told["terminal"])), ("asked", True))
            self.assertEqual((agent.see(), agent.ask({"Terminal": {"window": 3}})), ("asking", "asking"))
            self.assertEqual(self.answer(go, shown, True), "Ok")
            agent.until("working")
            self.assertIsNone(self.told()["terminal"])
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "Handled")
            self.assertIn(self.GREEN, colours(agent.see(window=2)["Picture"]["path"])[2])
            hears(0)
            self.assertEqual(agent.ask({"Focus": {"window": 2}}), "Handled")
            self.assertEqual(agent.ask({"Type": {"text": "a"}}), "Handled")
            self.assertEqual([w for w in hears() if w.startswith("key")], ["key 30 1", "key 30 0"])
            self.assertEqual((agent.see(window=3), agent.ask({"Focus": {"window": 3}})), ("terminal", "terminal"))
            agent.ask("End")
            time.sleep(0.3)
            again, _ = self.allowed(go, asks=True, may=True)
            self.assertEqual(again.see(window=2), "terminal", "a yes ends with its permission")

    def test_a_no_to_a_terminal_leaves_the_rest_as_it_was(self):
        """The agent waits, as the person has just used the computer, and never asks about this one again."""
        with pointer() as go:
            self.terminal()
            agent, shown = self.allowed(go, asks=True, may=True)
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "asking")
            self.assertEqual(self.answer(go, shown, False), "Ok")
            agent.until("paused")
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "no_terminal")
            go(0.5, 0.03)
            time.sleep(0.1)
            self.assertEqual(self.through(shown, "Resume"), "Ok")
            agent.until("working")
            self.assertEqual((agent.see(window=2), agent.ask({"Terminal": {"window": 2}})), ("terminal", "no_terminal"))
            self.assertIn("Picture", agent.see(window=1))

    def test_only_a_person_says_yes_to_a_terminal(self):
        """Neither the agent nor the shell without a press, and no question is asked about System Settings."""
        self.terminal()
        self.window("org.beonux.Settings")
        with pointer() as go:
            agent, shown = self.allowed(go, asks=True, may=True)
            self.assertEqual(agent.ask({"Terminal": {"window": 3}}), "off_limits")
            self.assertEqual(agent.ask({"Terminal": {"window": 99}}), "no_window")
            self.assertEqual(agent.ask({"Terminal": {"window": 1}}), "Handled", "it needs no question")
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "asking")
            yes = {"Answer": {"serial": self.serial(), "yes": True}}
            self.assertEqual(agent.ask(yes), "not_granted")
            self.assertEqual(self.answer(go, shown, True, press=False), "not_granted")
            self.assertEqual(self.through(shown, "Resume"), "not_granted", "that is no answer")
            self.assertEqual(agent.see(window=2), "asking")

    def test_a_yes_to_a_terminal_comes_from_the_program_with_the_stop_button(self):
        """Another one that draws a question of its own, and gets the press, cannot bring it."""
        self.terminal()
        with pointer() as go:
            agent, _ = self.allowed(go, asks=True, may=True)
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "asking")
            other = self.question()
            self.assertEqual(self.answer(go, other, True), "not_granted")
            self.assertEqual(agent.see(window=2), "asking")

    def test_a_terminal_that_closes_takes_its_question_along(self):
        """The agent goes on with the rest."""
        with pointer() as go:
            agent, _ = self.allowed(go, asks=True, may=True)
            program = self.start([sys.executable, str(HERE / "hears.py"), "kitty", "337755"])
            program.stdout.readline()
            time.sleep(0.4)
            self.assertEqual(agent.ask({"Terminal": {"window": 2}}), "asking")
            agent.until("asked")
            program.kill()
            agent.until("working")
            self.assertIsNone(self.told()["terminal"])


class ClosedTests(Acts):
    """Where only a person clicks and types."""

    def test_the_person_may_let_it_look_only(self):
        """Then it cannot click, also when it asked for that."""
        with pointer() as go:
            agent, _ = self.allowed(go, asks=True)
            self.assertFalse(self.told()["use"])
            picture = agent.see()["Picture"]
            self.assertEqual(self.click(agent, picture), "look_only")
            self.assertEqual(agent.ask({"Focus": {"window": 1}}), "look_only")

    def test_an_agent_that_asked_to_look_gets_no_more(self):
        """The person was not asked for that, whatever the answer says."""
        with pointer() as go:
            agent, _ = self.allowed(go, may=True)
            self.assertEqual(self.click(agent, agent.see()["Picture"]), "look_only")

    def test_some_windows_are_for_persons_only(self):
        """System Settings, and what the person keeps private."""
        closed = [("org.beonux.Settings",), (SECRET,)]
        for at, window in enumerate(closed, 2):
            with self.subTest(window[0]), pointer() as go:
                hears = self.window(*window)
                agent = self.allowed_to_act(go)
                picture = agent.see()["Picture"]
                hears(0)
                self.assertEqual(agent.ask({"Type": {"text": "yes\n"}}), "off_limits")
                self.assertEqual(agent.ask({"Focus": {"window": at}}), "off_limits")
                self.assertIn("off_limits", {self.click(agent, picture, x / 10) for x in range(1, 10)})
                self.assertEqual(hears(), [])
                agent.ask("End")
                time.sleep(0.3)

    def test_no_part_of_the_desktop_is_clicked(self):
        """The question with its button lies over the top of the window."""
        self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            self.assertEqual(self.click(agent, agent.see()["Picture"], y=0.02), "off_limits")

    def test_nothing_is_clicked_while_all_windows_are_shown(self):
        """The person looks for a window then, and a click would choose one."""
        self.window()
        with pointer() as go:
            agent = self.allowed_to_act(go)
            picture = agent.see()["Picture"]
            self.ask({"Action": {"OpenOverview": {}}})
            time.sleep(0.4)
            self.assertEqual(self.click(agent, picture), "no_window")

    def test_a_touch_ends_it_at_once(self):
        """The next click and the next letter do not come."""
        hears = self.window()
        with pointer() as go, keyboard() as press:
            agent = self.allowed_to_act(go)
            picture = agent.see()["Picture"]
            press("a")
            hears()
            self.assertEqual((self.click(agent, picture), agent.ask({"Type": {"text": "a"}})), ("paused", "paused"))
            self.assertEqual(hears(), [])


if __name__ == "__main__":
    unittest.main()
