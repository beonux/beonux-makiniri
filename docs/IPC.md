<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Makiniri msg

`Makiniri msg` talks to the running Makiniri the way `niri msg` talks
to niri: one request line over a Unix socket, answered with lines that
end in `end`. A status bar or a script uses it to run actions, list
windows and follow the layout. The protocol is versioned with the
release and is not stable before 0.1.0.

## Requests

| Request | Reply |
| :--- | :--- |
| `action NAME [ARGS]` | `ok`, after the action has been applied to the layout |
| `windows` | `window ID APP DISPLAY WORKSPACE COLUMN FOCUSED` per tiled window |
| `focused-window` | the focused window, the same way |
| `workspaces` | `workspace SHOWN COUNT [NAME]` on the focused display |
| `revision` | `revision R`: the layout's revision now |
| `event-stream` | the layout now, then a line at every change |

Displays, workspaces and columns are counted from 1. A window is named
by Makiniri's id and its app's bundle ID, never by its title.

An event-stream line is `layout FOCUSED WORKSPACE WORKSPACES COLUMN
COLUMNS REVISION`, with `-` where there is none. The first line is the
layout as it is when the stream opens, so nothing between subscribing
and the first change is missed.

## Options

Options come before the request:

- `id=N` (up to 64 characters): the reply starts with `id N`. A request
  sent again with the same N, after a lost reply say, is not run again:
  the first reply is repeated. A toggle or a relative move sent twice
  this way happens once. The last 64 ids of a tiling session are kept;
  the same id for a different request is refused.
- `if-revision=R`: run the request only if the layout is still at
  revision R, else `error superseded`. The revision rises when a frame
  or the windows shown change, not on a focus change alone.

```sh
Makiniri msg id=41 if-revision=12 action move-left
```

## Errors

An error reply is `error CODE TEXT`. The codes are stable; the text is
for people and may change.

| Code | Meaning |
| :--- | :--- |
| `unknown-request` | not one of the requests above |
| `bad-request` | a malformed option, an action with no name, or a reused id |
| `denied` | a command only Makiniri itself sends, such as `open` |
| `failed` | the layout model refused the action |
| `superseded` | `if-revision` named a revision the layout has left |
| `busy` | 16 event streams are already open |

## Exit status

| Status | Meaning |
| :--- | :--- |
| 0 | done |
| 1 | Makiniri said no (an `error` line) |
| 2 | no request given; the usage is printed |
| 3 | Makiniri is not tiling (no socket) |

## Limits and safety

- The socket is readable and writable by your user only (mode 0600, in
  Makiniri's private state folder, or at `MAKINIRI_SOCKET`), and a
  connection from another user is closed unread.
- A request is read with a 5 s bound and at most one line of 128 bytes.
- Makiniri never waits on a client: replies are sent off the thread that
  handles keys, and an event-stream client too far behind to take a
  line whole is dropped. It can connect again and starts from the
  layout as it is.
- At most 16 event streams are open at once.
- Only window-manager requests are offered: no raw Accessibility calls,
  no shell commands, and no window titles or screen contents.

## Windows of one task (Linux)

`{"Action":{"PlaceWindows":{"windows":[{"id":5,"width":61.8},{"id":9,"width":38.2}]}}}`
puts these windows on an empty desktop of the screen in use, from left to
right, and the first one is in use. `width` is the share of the screen in
percent, 5 to 100. Up to 32 windows are taken at once. Those that stand
like this already stay where they are, so asking twice does no harm. One
that is gone or floats is left out, and `Windows` tells where each one is
afterwards. When none is left the answer is `no such window`, and nothing
changes.

## Tools of agents (Linux)

A guard, such as `tunnelward-guard`, stands between an agent and the tools
that the person gave it. It asks here before a call. There is one question
at a time, about a tool or about the desktop.

| Request, inside `{"BeonuxTool": …}` | From | Answer |
| :--- | :--- | :--- |
| `{"Ask":{"server":"…","agent":"…","tool":"…","about":"…"}}` | guard | `Handled`; the person is asked. `about` says what the tool is given, a line for each part, up to 1200 letters. `busy` while another question is open, `locked` at the lock screen |
| `{"Answer":{"serial":1,"said":"no"}}` | shell | the person's answer: `no`, `once`, or `session` until the agent ends. A yes counts only from the program that drew the question (`beonux:tool`), within a second of a press on it, and not before it was there for a second; otherwise `not_granted` |

The guard then hears `{"BeonuxToolAnswered":{"said":"once"}}` on its
connection. `null` means that nobody answered: 110 seconds went by, or the
screen was locked. The question ends when the guard's connection does. An
event stream hears `BeonuxToolChanged` with the question or `null`; an agent
does not. Signs that hide or turn a text are taken out of every part. The
names are what the guard says, and nobody here has checked them.

## Agents (Linux)

The Linux window manager speaks niri's protocol, one JSON line each way,
on the socket in `NIRI_SOCKET`. It adds these requests for an agent, a
program that works for a person. The permission belongs to the connection
that asked and ends with it.

What an agent did is written to `~/.local/state/beonux/agents.tsv`, one line
for each of the last 50 questions: start and end in seconds since 1970 (the
end is 0 while it works), `working`, `stopped`, `refused`, `locked` or
`gone`, `look` or `use`, how many pictures, clicks and texts, the name the
agent gave, and the apps it used. It holds no text, no picture and no title
of a window. Only this user can open the file. Another program of the same
user could change it, so it is no proof.

| Request, inside `{"BeonuxAgent": …}` | From | Answer |
| :--- | :--- | :--- |
| `{"Ask":{"name":"…","use":false}}` | agent | `Handled`; the person is asked. `use` asks for clicks and keys too, which the person may leave out |
| `"Windows"` | agent | the windows: `id`, `app_id`, `title` |
| `{"See":{"window":12,"largest":1568}}` | agent | a PNG file: `id`, `path`, `width`, `height`. Without `window` it is the screen in use |
| `{"Click":{"picture":7,"x":120,"y":80,"button":"left","count":1}}` | agent | `Handled`. The place is a pixel of the newest picture. `button` (`left`, `right`, `middle`) and `count` (1 to 3) may be left out |
| `{"Scroll":{"picture":7,"x":120,"y":80,"down":3,"right":0}}` | agent | `Handled`. Steps of the wheel, up to 20; less than 0 is up and left |
| `{"Type":{"text":"…"}}` | agent | `Handled`. Up to 100 letters, all of them or none, for the window that was in use in the newest picture |
| `{"Press":{"keys":"Ctrl+S"}}` | agent | `Handled`. The same window. The names are those of the config file; `Super` belongs to the desktop |
| `{"Focus":{"window":12}}` | agent | `Handled`; the window comes to the front, and letters may go to it |
| `{"Terminal":{"window":12}}` | agent | `asking`: the person is asked for this terminal. After a yes `Handled`, after a no, or a minute without an answer, `no_terminal` |
| `"End"` | agent | it gives the permission back |
| `{"Answer":{"serial":1,"yes":true,"use":false}}` | shell | the person's answer. `use` allows clicks and keys, if the agent asked for them. A yes counts only from the program that drew the question (`beonux:agent`), within a second of a press on it. A yes to a terminal counts only from the program that brought the yes to the desktop |
| `"Resume"` | shell | the same rule, on any part of the shell |
| `"Stop"` | anyone | it ends |

A refusal begins with one of these words: `off`, `not_granted`, `asking`,
`refused`, `stopped`, `paused`, `locked`, `look_only`, `off_limits`,
`terminal`, `no_terminal`, `changed`, `untypable`, `no_window`, `no_picture`, `busy`. The agent's connection hears
`{"BeonuxAgentState":{"state":"asked|working|paused|ended","why":…}}`; an
event stream hears `BeonuxAgentChanged` with the agent's name, its program,
its state and `use`, and with the title of the `terminal` that a question is
about.

- The name is what the agent says of itself. `program` is the file of the
  process that started it, which it cannot choose.
- The rule itself, that nothing but a person's yes or resume lets an agent
  work and that a touch always pauses it, is proved in Lean
  (`proofs/anneal/agent`).
- Clicks and letters go to the window itself. They start no shortcut of the
  desktop, do not keep the screen awake and do not count as a person.
- `changed` means that another window is at that place now, or that the
  window moved: take a new picture. What an app shows inside its window may
  still have changed.
- `terminal` is every window whose program holds one, whatever its name, or
  has started a program without a window that does, as some editors do.
  When that terminal has ended, its text may still be there, so the window
  stays one until it closes.
  Until the person said yes to this one window, it is on no picture, the
  list has no title for it, and it takes no click and no letter. The yes
  ends with the window, or with the permission.
- `off_limits` are the windows that only a person uses: System Settings and
  the shell. One with such a name that holds a terminal is not seen at all.
  The windows that a rule keeps private, and those of a program
  that lets nobody read what it holds, as some that keep passwords do, are
  not even seen, and neither are those of a program that started such a one.
  A rule for an app that writes passwords belongs in the
  config file.
- That an agent acts only while it may see, with a yes to clicks and keys,
  outside those windows and on what it has seen, is proved in Lean too. What
  the window manager tells that rule is tested, not proved.
- That a terminal opens only after a yes to this very window is proved for a
  [model](../crates/makiniri-desk/proofs/TerminalProofs/Yes.lean) of the rule,
  and a test tries the rule itself with every short row of events.
- A connection that has asked something as an agent stays one. It takes no
  picture with `ScreenshotWindow`, and `Windows`, `FocusedWindow` and the
  event stream have no title there of a terminal or a private window.
- This guards the door for agents, not the house. A program outside a
  sandbox can open a second connection and say nothing of an agent: it hears
  the titles there, and takes pictures if `pictures-by` lets it.
- What a person copies in a terminal, or only selects there, is in the
  clipboard, and an agent that may use an app can paste it there.
- The question about a terminal brings it to the front, and the keys of the
  person go to it, also when the agent may only look.
- A terminal in a program that has left the one with the window, as a service
  in the background does, is not found. Nor is one in a helper that shows a
  window of its own: that window is a terminal, the first one is not.
