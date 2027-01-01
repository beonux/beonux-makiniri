<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Changelog

All notable changes are recorded here, in the form of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
`~/Code/AGENTS.md` section 3.

## [0.0.1] - Unreleased

### Highlights

* **A strip instead of a pile**: a new window opens beside the one in use, and the others keep their size and place.
* **One row across two screens**: windows go on at the next screen, and the one you choose stands whole on one of them.
* **Your screen stays yours**: the window with your passwords is missing on a screen that you share.
* **For Linux and the Mac**: packages for Arch, Fedora, Debian and Ubuntu, and an app for macOS with the same layout.

### Changes

- Linux: a key, a click or a finger that lights the dark screens does nothing else, so nobody types or presses what they
  cannot see. On the lock screen a password may begin in the dark.
- Linux: the arrow goes away when a finger touches the screen, and is back when the mouse moves. It is there for
  every question about an agent, also when an app had hidden it.
- A window that was kept in view is as wide as before when it scrolls with the others again.
- Linux: the ring around the window in use has the accent of the look: dark with a white line beside it by day, pale with
  a black one at night. Before, it was pale in both, and hard to see on a light window.
- Linux: a window that is left out of a shared picture, such as the one for a password, leaves no shadow there either.
- Linux: a yes to an agent counts only for a press that began a second after the picture of the question came, on a screen that
  is on, and only for that question. No other program can lie over a question, nor its picture of the pointer, and signs that
  nobody can see are written as their number.
- Linux: after three noes to a tool within a minute, no other one is asked for a minute.
- Linux: a question when an agent wants to call a tool, for the guard that stands between them. A yes counts only after a
  press on it, and there is one question at a time.
- The third-party packages of the Linux part are listed, and the gate fails when one is added. CI also builds that part
  with Rust 1.88, the oldest one that it promises.
- A proof in Lean shows that a window on its way never goes past the goals it had, however often they change.
- Linux: with `MAKINIRI_TIMES=1`, one line in the journal after each movement says how many pictures it had and how many came late.
- The gate looks at the form of every page: one title, no heading that skips a level, and words for each picture.
- Linux: windows move in one new way. They speed up softly, keep their speed and slow down softly, and the parts of the
  time are powers of the golden ratio. Who changes their mind on the way sees no jump, and a held key gives one even
  movement. Each step now follows the beat of the screen.
- Linux: a window that comes does so with a small pop: from four fifths of its size and clear to full and solid, in 0.382
  seconds. It comes when it opens, slides into sight or returns from the dock. Less motion leaves all of this out.
- Linux: your own settings are read from `~/.config/makiniri/config.kdl`, and from niri's place when that file is not there.
- Linux: the session names Beonux first, so its portals are used also where niri is installed.
- [Using Makiniri on Linux](docs/USER-MANUAL.md) and [what differs from niri](docs/COMPARISON.md) are new. `make install` does
  what the system needs.
- Linux: `makiniri --version` says the version, and there is a manual page. Words that mean nothing here give the help on the
  error output and the status 2; they ended with 0 before, as if all were well.
- Linux: `makiniri validate` names each line of the layout section that does nothing, and each section that
  nobody knows, such as a misspelt one, and says why.
- Linux: one row of windows runs through screens that stand side by side. A window that the edge cuts goes on at the next
  screen, and the row moves until the window you choose stands whole on one of them. `row-across-screens false` gives each
  screen its own row again.
- Linux: `make linux` and `sudo make install-linux` put Makiniri on a computer without Beonux, and `sudo make uninstall-linux`
  takes it away again. The login screen then offers the session.
- Linux: a double click or a double tap on the handle of a window chooses nothing. The pill opened with "Keep in view"
  under the pointer, and the second press took it.
- Linux: a line under `cursor` in the settings that does nothing here, such as `hide-when-typing`, is named when they are
  read. It was taken without a word before.
- `makiniri msg windows` gives the size of a window that is out of sight too, on another workspace or behind one that
  fills the screen. It said 0 by 0 before.
- Linux: two screens that each have a row of their own: a window that waits beyond the edge of one no longer casts its
  shadow on the other.
- Linux: the pill that shows itself on the first window goes when the next window is in use. It stayed at the edge of the
  screen, over the tabs of another window.
- On a touch screen, an app that says again that its field is in use gets the keyboard on the screen, once for each finger. A tap on old text of Beonux Terminal no longer opens it.
- All windows: the frame of a workspace is as wide as its row of windows. They stood out of it on one side before.
- Linux: a program that shows small pictures of windows, such as the dock, finds each one by the number that
  `makiniri windows` gives. The pictures in the dock were empty before.
- Linux: the memory for a picture may have longer rows than the picture is wide, as graphics cards like it. Only widths in
  steps of 64 were served before, so most small pictures in the dock stayed empty.
- Linux: a press just after the pill has come under a resting pointer chooses nothing. A quick click a little above the
  handle hid the window.
- Linux and macOS: a window made narrower step by step stops at 377 points, the width of a phone, so that its text can still
  be read. It went down to a twentieth of the screen, where an editor showed two letters in a line.
- Linux: an accent and a letter write one sign in every app, as ^ and e write ê. GTK left that to the window manager, and the
  accent was lost with French, German, Spanish and Portuguese keyboards. It holds for the keyboard on the screen too.
- Linux: a floating window has its size and place again when the keyboard on the screen closes.
- Linux: four fingers go down to the desktop, as they go up to all windows, on the touchpad and on the screen.
- Linux: the desktop shell can ask for all windows of one app (`ShowAppWindows`) and for the desktop (`ShowDesktop`).
- The window in use is never behind a floating one, and all windows show every window once, none behind another.
  Lean shows the first part on a model of the rule (`make lean`), and that no window is lost on the way.
- Linux: a tap opens the keyboard on the screen only on the line of the text cursor, or where the cursor goes then.
- Linux: without a config file there are a few shortcuts, so that a person can open a terminal and leave.
- Linux: each window has a handle in the middle of its top edge. A click or a tap on it opens the pill, which stays until
  something is chosen or a press elsewhere. Pulling the handle, or any part of the pill, moves the window.
- The pill says what a person wants in plain words: Width, Keep in view, Hide, Close. Width is new, with Super, Alt and F.
- No crate has unsafe code, except three files of the Linux part that start the graphics card. `make check` holds that.
- Linux: Super and a letter works in the terminal of Beonux, as it does in kitty.
- Linux: `pictures-by` holds for the picture of one window over the socket too. An agent takes no picture there, and hears
  no title of a terminal in the lists for the shell.
### Added

- On Linux, a window of one size that says so only with its first picture, as those of GTK do, floats in the middle. It took
  a column of its own and pushed the others out of sight. The others and the view stay where they were.
- On Linux, a window with an error offers Close too, in place of Keep in view.
- On Linux, the handle has the accent while the pointer is on it. With `first-pill` in the settings, the first window that a
  person opens shows its pill by itself, once. Typing puts a pill away.
- Lean proves for a model of the rule that an agent has nothing of a terminal without a yes to this very window.
- On Linux, a person can read later what agents did: when, in which apps, and
  how many pictures, clicks and texts. The last 50 are kept, without any text,
  picture or title of a window.
- On Linux, an agent (a program that works for a person) can ask to see the
  desktop, over the window manager's own socket. It is off until the config
  file says `agents "ask"`. The person is asked each time, and only a press
  of a person on the question says yes. The agent then sees windows and the
  wallpaper, never a panel, a message, the question itself or a window that
  a rule keeps private. A key, a button or a finger pauses it until the
  person lets it go on; Super+Alt+Escape stops it in every app; so do the
  lock and the end of the shell that shows the Stop button.
- On Linux, an agent can ask to click and type too, and the person may let it
  look only. It clicks on what its newest picture shows; if another window is
  there now, nothing happens. Letters go to the window that it saw in use.
  System Settings, the shell and private windows are closed to it, and no key
  of an agent reaches the desktop's own shortcuts.
- On Linux, an agent sees and uses a terminal only after a yes to that one
  window. Until then it is on no picture. Before, an agent that might look saw
  what a terminal showed.
- On Linux, each window hears on which screen it is, and one that floats is
  no longer told that it has neighbours. GTK never let such a window change
  its size.
- On Linux, a key, the mouse or a finger lights sleeping screens at once,
  also when the shell hangs or is gone. A screen that connects while the
  others sleep stays dark until then.
- On Linux, `pictures-by` names the programs that may take pictures of the
  screen without a question. A script that starts one of them gets none.
  Nobody else can draw the pill, the question of an agent or the keyboard,
  where a click counts as the word of a person.
- On Linux, a window that floats by a rule may choose another size later:
  the window of a film takes the shape of the film.
- On Linux, the shell hears which app keeps the screen awake
  (`BeonuxAwake`), so the bar can say it while a film plays.
- On Linux, the portal of GTK answers for files, printing and the look of
  the desktop. The one of GNOME is no longer asked: it speaks to GNOME's own
  window manager.
- A rule can keep one window of an app out of a shared screen, by its title.
- The README has the form and the words of the other Beonux repositories.
  Its demo shows the Linux window manager, filmed with `make demo`. The
  keys of the Mac app and its guide are in `docs/MAC.md`.
- `--tile --latency` also reports, per app, how long each moved window
  took to show at its new frame on screen: from the layout's decision to
  the window server drawing it there, read without any permission and
  without window titles. Timeouts and waits cut short by a newer layout
  are counted apart, never timed.
- `make perf`, a gate for this Mac's real apps: one app per kind
  (terminal, Chromium, WebKit, Electron, AppKit, SwiftUI) is tiled with
  two fixture apps, driven through a fixed set of actions, and held to
  the p95 budgets in `.perf-budgets`. It moves the owner's windows and
  puts them back, so CI does not run it.
- On Linux, a person can keep panels and apps to themselves: with
  `block-out-from "screencast"` in a `layer-rule` or a `window-rule`, they
  are missing on a screen that is shared, and such a window shared alone is
  black. A picture that the person takes shows them. A rule that cannot be
  followed is named when the file is read.
- The shell hears of a shortcut after the work of it is done, so its sign
  stands on the screen that a window or the focus went to.
- The answer to `Windows` says where each window that is seen stands on its
  screen (`tile_pos_in_workspace_view`), so a tap can choose one for a
  picture. Events do not say it.
- On Linux, what lies behind a bar, a menu or a window is soft where its
  program asks for it (`ext-background-effect-v1`). It is worked out again
  only when something behind it changes, from a copy an eighth as wide and
  as high. In the overview, and while the windows move to the corners,
  they are drawn without it.
- Each window has its own number in the list that a program for sharing
  the screen gets (`window-12`), so two of one title are told apart.
- The layout core learns what a window manager on Linux needs (plan D35);
  the Mac app does not use it yet. A window can be put away and brought
  back to the workspace in use. Windows can float over the columns, and a
  dialog opens over the middle of its window; the two always move, and are
  put away, together. The free space of one screen can change on its own,
  as when a bar appears. A bar can ask for every workspace, by a number
  that stays the same when screens change, and go to one of them.
- The focus, and a column moved left or right, go over the end of a row to
  the next display and arrive at the edge they crossed.
- On Linux, `super-for-apps` in the `input` section hands a letter pressed
  with Super to apps as one with Control: Super and C copies. Terminals get
  Control and Shift, and apps that show another computer get the key as it is.
  A terminal hears only of the letters it has a use for (C, V, T, N, W and the
  size of its letters); any other one it wrote out as signs. Kitty also gets
  A, F, S, X and Z, for the text editor that runs in it.
- On Linux, `types-into=true` on a key says that it opens something to type
  into, as a launcher. What is typed before that is on the screen waits for
  it, one second at most, and no longer goes to the window in use.
- On Linux, a touch into a field for text that is already in use, or into a
  terminal, asks for the keyboard on the screen again after it was closed.
- On Linux, a corner of the screen shows all windows, those of the app in use,
  or the desktop: then the picture of the windows parts in four along the arms
  of the X, and a small piece stays in each corner. The overview opens and
  closes with the same movement, where it used to jump.
- On Linux, a touch screen does what a touchpad does: three fingers go along
  the strip and to the workspaces, four show all windows. One finger moves and
  sizes a window by the bar and the edges that its program draws.
- On Linux, the keyboard on the screen stays in front of a launcher, so that a
  person with only a finger can type into it.
- On Linux, a finger holds the rim of a window: 22 beside it, and its two lower
  corners. The edge that programs draw is 9 to 16 wide.
- The answer to `BeonuxKeys` says which signs are accents that wait for a letter.
- The Linux part holds its keyboard and pointer from the start, and tells every error that does not stop it in one way. The report of its tests names each line that did not run.
- The shell hears when a person who uses a finger is in a field for text (`text-input-v3`), so its keyboard opens by itself. With a mouse and real keys apps are asked nothing.
- A key with Super that is bound to nothing writes no signs into a terminal.
- Moving one of two screens is enough. Its place was ignored until the other had one too.
- The shell stays when it locks the screen of a computer without 3D graphics.
- `msg output` takes `position set X Y`, `position auto` and `transform`, which
  the shell sends and which were refused.
- On Linux, a finger that rests on a part of the shell, such as an icon in the
  dock, and leaves without having moved opens the menu of the right button.
- On Linux, screens never stand apart, so that the mouse can always cross, and
  a click reaches the window below it whichever screen was connected first.
- On Linux, the shell can draw a keyboard on the screen: the window manager
  tells what each key says in the layout in use, and types for it while a
  finger is on it. It also says which screen is used with a finger.
- The shell hears which shortcut was used, with Super or with Control and Alt,
  so that it can show it for a moment. It never hears of what is typed.
- `minimize-window` puts the window in use into the dock, and
  `set-column-width "+10%"` makes it wider or narrower. Numbers and brackets
  are known by their place, so they work on French and German keyboards.
- An app can ask for every key, as Settings does for a new shortcut. Control,
  Alt and Delete stays the desktop's.
- An open menu lies over the window beside its own.
- The pill's Pop Out is Super+Alt+U and Archive Context is Super+Alt+B; O and
  R are the overview and the width, as in the Mac app.
- `makiniri-desk`, a crate that joins the layout and the shell's messages:
  a host says what happens, the desk decides, and the host reads where each
  window goes. It needs no system, so macOS and Linux can both use it.
- `linux/`, the window manager of Beonux. The images use it. It drives the screen, the keyboard and the pointer, places the
  windows of programs, and gives bars and docks their edges. A window can
  be put away. A locked screen stays locked when
  the program that locked it stops, and a test on a virtual screen shows
  it. Missing: input methods, X11 programs, and more than one graphics
  card.
- The Linux window manager tells a dock which windows are open, also those
  that were put away, and brings one back when the dock asks. A dialog has
  the size it chose, and the first move after a menu closes counts.
- Only a person accepts the work of a program: with the keys of the pill, or
  with a click on it. Another program that sends the approval is refused.
- Touch screens: a finger uses a window as a click does, also on a screen that
  is turned, and one that rests on the top edge of a window shows its pill.
- Another gap between windows, a tap that clicks and natural scrolling are used
  as soon as the config file changes, not at the next sign-in.
- A new window opens on the screen in use, not on the one of the pointer, so
  it has the keyboard. A click on a bar or the wallpaper chooses the screen.
- A screen that lent its place to windows of another one shows a window of its
  own when they go home, not an empty workspace.
- Keys on Linux come from a config file in niri's format, the one Beonux
  has already: they start programs, move the focus, close a window and end
  the session. A locked screen takes only the keys that the file allows
  there. The file also names programs that start with the session, the
  keyboard's layout, and tapping and scrolling on a touchpad. A mistake in
  it never keeps a person out: the desktop then starts with our own file,
  and says why. A held key repeats its action. A changed file,
  or one it includes, is used at once.
- The pill of a window: what can be done with it now, at its top edge. The
  desk says when it is seen and where, the shell draws it. It comes while
  Super is held, when the pointer rests on the middle of a window's top
  edge, and as long as the window in use waits for a person. Windows that
  belong together have a second row, for all of them at once.
- A window can pop out of its column, float at the golden share of the
  screen, and go back: by the pill, by a key, or by niri's message. With
  Super held, the left button moves a floating window and the right one
  sizes it; in a column the right button changes the width. A program's own
  title bar and edges do the same.
- A window in a column that is dragged by its own title bar floats where it is
  let go. Only Super puts a window away.
- A floating window in the middle of its screen stays in the middle when a bar
  takes its space, so one that opens before the bars is not off by half a bar.
- The overview on Linux: every workspace of a screen, small, one below the
  other, with the one in use in the middle. Arrow keys move, Return and
  Escape leave, and a click goes to a window or a workspace. Windows keep
  their size; only their picture is small.
- The overview shows the windows that were put away, right of the
  workspaces, and a click brings one back. The list of windows says
  `away` for each, with the size it had.
- `linux/session/` runs the window manager as a service of the person who
  signs in, and `makiniri msg` puts a request to the one that runs. No
  image has them yet, and the service itself is not tested yet.
- Windows glide to a new place in 233 milliseconds. They do not with
  "Reduce motion", or with `animations { off }` in the config file.
- A picture is shown once it is drawn to the end. With a driver that has no
  signal for this, half-drawn ones were seen.
- The pointer comes from the chosen theme, with every shape, at the size that
  the screen's scale asks for. The file is read by our own code, and fuzzed.
- The pill comes when the pointer rests anywhere from 8 points above a window
  to 3 below its top edge. Under a bar, only 3 were left.
- Three fingers on a touchpad go to the window or the workspace beside,
  four open the overview or leave it. A pinch goes to the program.
- Super and the left button take a window out of its column; 144 units up
  or down puts it away, less puts it back.
- `spawn-agent "program"` in the config file adds Spawn Agent to the pill of
  an editor. The agent's window joins the editor's group.
- A window can be pinned: it stays at the side it is nearer to while the
  others scroll in the rest of the screen.
- A person can choose the size, the rate, the scale, the turn and the place
  of a screen, and switch it off, in the config file or by a message.
  Screens that would overlap stand side by side, and one always stays on.
- A window can fill its screen, over the bar and without a ring, when its
  program asks or by a key. Another window that gets the focus is seen at
  once; going back fills the screen again.
- Windows have round corners, as the config file asks, and their rings go
  round them. A window can cast a shadow, which falls behind every window.
- Each program hears how large its screen draws things, before its new size.
- A new window takes the share of the screen that the config file gives.
- A key that does something for the desktop goes on while it is held, as for
  the volume. `repeat=false` stops that.
- The Caps Lock, Num Lock and Scroll Lock lights of every keyboard show
  the locks, also on a keyboard that is plugged in later.
- A click on a menu that takes no keys, as the Dock's is, no longer takes
  the keyboard from its bar, so the menu closes at the first click. The
  wallpaper and a bar without keys still give the keyboard back to the
  window.
- The shell hears when nobody has used the keyboard or the mouse for a
  while, so the screen locks and goes dark by itself. A film that is seen
  keeps it on.
- A program can hand over pictures made by the graphics card without a copy.
- No window draws a title bar when the program lets the desktop decide.
- A program can bring another window to the front after a key or a click,
  and not without one.
- A game can hold the mouse, or keep it inside its window. The lock and a
  change of window always free it.
- Another keyboard layout of the system (`/etc/vconsole.conf`) is in use at
  once, not only after the next sign-in.
- A screen or one window can be shared in a call or recorded
  (`ext-image-copy-capture`). A picture is sent when something changed. While
  the screen is locked, a shared window stands still and a shared screen shows
  the lock.
- Programs outside a sandbox can take pictures of a screen or of a part of
  it, now or when it changes next. A message writes a picture of one window
  to a new file. A picture of a locked screen shows the lock.
- A ring around each window says how the work in it stands: at rest, at
  work, waiting for a person, or failed until the person acknowledges it.
  Each has a form of its own and is seen on any wallpaper, and none moves
  for people who want no movement. Windows offer actions that fit what
  they are for, by message and with Super, Alt and a letter. A window that
  another one's program opens joins it, and the group can be parked,
  brought back or finished as one. The bar that shows the actions is
  missing, and no program reports its work yet.
- The night light works: the shell can set how much red, green and blue a
  screen shows (`wlr-gamma-control`). One program at a time, none from a
  sandbox, and the screen has its own colours again when that program ends.
  Each step of a fade makes the window manager wait for the screen, up to
  one picture, so motion is less smooth for the 2.5 seconds of a fade.
- With two screens, a window scrolled out of view on one no longer shows,
  or takes clicks, on the other; and a screen that is unplugged returns to
  its place, not to the far right.
- Screens say their maker, model and serial number, read from the screen
  itself by a small reader with a fuzz target.
- `makiniri-ipc`, a crate that answers the messages the Beonux shell sends
  to its window manager, with limits on what a program may send or leave
  unread. Nothing uses it yet.
- `makiniri-rules`, a crate for rules that are written to be proven: whole
  numbers of 1/256 of a point, no memory, no loops. Nothing is proven yet.
  Among them the rule of the screen lock: once a lock is confirmed, only
  the program that holds a confirmed one can open the desktop.
- Report a Problem, in Settings > General: a new GitHub issue in the
  browser, the bug form's report and Mac fields filled in. The person
  reads it and submits it; Makiniri sends nothing. A report too long
  for a link goes on the clipboard, and the form says to paste it.
- Makiniri keeps itself up to date: Settings >
  General > Updates, on unless turned off, checks once a day or on
  Check Now. A release is installed only when its feed is signed with
  the owner's key and is current, newer and for this macOS, its
  download has the size and hash the feed names, and the app in it is
  signed by the same team; it goes in place when Makiniri quits, or at
  once with Restart to Update in the menu. Built on Apple's CryptoKit,
  with no dependency; `makiniri-update` makes the key and signs each
  release (DEVELOPMENT.md).

- A config file, `~/.config/makiniri/config.kdl`, in niri's own format
  and read again within a second of a save, as niri does: gaps, the
  centring options, width presets, the default column width,
  focus-follows-mouse and warp-mouse-to-focus, and window rules' widths
  by bundle ID. A file with an error changes nothing, and the menu says
  where it is. `Makiniri --check-config [FILE]` reports a config, its
  own or a niri `config.kdl`, line by line: what is applied and why the
  rest is not (docs/CONFIG.md). The KDL reader is written here, with no
  new dependency, and fuzzed.
- The layout model's `preset-widths` command, for niri's
  `preset-column-widths`.
- Named workspaces, as niri's `workspace "name"`: kept at the top of
  the first display even while empty, reached with `workspace NAME` and
  `move-to-workspace NAME`, and named in the menu bar and in
  `Makiniri msg workspaces` (the layout model's `workspace-names`).
- Window rules, as niri's `window-rule`: `open-maximized`,
  `open-on-workspace` and `open-floating`, matched by bundle ID.
- niri's `binds` in the config file, as more global shortcuts beside
  Makiniri's own, which keep their chords.
- Keys in the overview, as in niri's: the selection starts on the
  focused window, the arrows or H, J, K and L move it across columns,
  down a column and on to the next workspace, and Return or Space
  picks it.
- niri's hot corner: the pointer reaching a display's top-left corner
  opens the overview; the config's `gestures { hot-corners { … } }`
  names other corners or turns it off.
- A scratchpad, as DMS and i3 keep one: ⌥⌘' sends the focused window
  out of the strip and out of sight, brings it up floating in the
  middle of the display, and puts it away again (`Makiniri msg action
  toggle-scratchpad` too). Stop Tiling puts it back where it was.
- The layout model's `focus-previous` (niri's `focus-window-previous`)
  goes back to the window focused before, on any workspace or display,
  and `move-left-or-to-display-left` and `-right` (niri's
  `move-column-left-or-to-monitor-left` and `-right`) move the column
  on to the display beside once it is at the end. Both work from a
  config bind or `Makiniri msg action`.
- niri's `preset-window-heights` is read from the config file: the
  heights ⌥⌘⇧↑ (`cycle-height`) steps through, as shares of the
  column, kept across undo and a change of display. A preset of a whole
  column, which the other rows' least height keeps from being met
  exactly, now counts as met, so the next press moves on from it.
- niri's `default-column-display "tabbed"` is read from the config
  file: the column a new window opens in starts tabbed, so a window
  consumed into it becomes a tab rather than a row.
- The glide is drawn by the clock: at each refresh of the fastest
  display (60 or 120 Hz), every window is put where the curve has it at
  that moment, so a late tick moves it less often but never off the
  curve. A test samples it at 60 and 120 Hz, with ticks a quarter frame
  late or early, and holds each write within 0.5 pt of the curve; a
  glide taken over half way starts from where the old one left it.
- A window that fills its screen, when Makiniri first sees it or after
  macOS's Fill (Control-Globe-F), keeps it: its column takes the whole
  screen, edge to edge, with no gaps, instead of being cut to a column
  width. Resizing it, or any width change, ends it. Makiniri msg and
  the layout model take it as `fill ID`.
- A tiled window put on another column's place, by macOS's own tiling
  (Control-Globe-arrow, or Control-Globe-Shift-arrow for Arrange Left
  and Right) or any other mover, moves its column there: the columns
  trade places and stay so, and Undo Layout puts them back. Before, the
  window was put back where it was, undoing the swap. A window moved
  anywhere else is still put back once.
- `Makiniri msg` requests can carry `id=N`, so one sent again after a
  lost reply is not run twice, and `if-revision=R`, which refuses one
  made against a layout that has since changed. Errors start with a
  stable code (`unknown-request`, `bad-request`, `denied`, `failed`,
  `superseded`, `busy`); the exit status is 3 when Makiniri is not
  tiling. A new `revision` request gives the layout's revision. An
  event stream starts with the layout as it is, each line ends with the
  revision, and at most 16 are open. A connection from another user is
  closed unread, and the socket takes a burst of clients without
  refusing any. `docs/IPC.md` describes it all.
- niri's `animations` is read from the config file: `off` places
  windows at once, and `slowdown` stretches the glide (0.16 s times the
  factor). Reduce Motion in System Settings still turns the glide off
  whatever the file says.
- niri's `workspace-auto-back-and-forth` is read from the config file:
  asking for the workspace already shown, by number or by name, goes
  back to the one shown before it.

- `Makiniri msg`, as `niri msg`: `action NAME [ARGS]` runs any layout
  action (or niri's names for the app's own, such as
  `toggle-window-floating`), `windows`, `focused-window` and
  `workspaces` list where things are (ids and bundle IDs, never
  titles), and `event-stream` prints a line at every layout change, for
  status bars and scripts. It talks to a Unix socket in Makiniri's
  private state folder (or `MAKINIRI_SOCKET`) that exists only while
  tiling.

- A workspace indicator, as DMS's bar shows niri's workspaces: with
  more than one workspace on the focused display, the menu-bar strip
  gains a dot for each, top to bottom as niri stacks them, the shown
  one filled (the five around it past five), and its tooltip and
  VoiceOver label start "Workspace 2 of 3". The model's reply carries a
  new `workspace INDEX COUNT` line for it.

- niri's layout options `center-focused-column` (never, always, or
  on-overflow: only when the column would not show beside the one
  focused before) and `always-center-single-column`, in a new Layout
  menu. Each is remembered across launches and moves the view at once;
  every workspace, on every display, follows them, through undo and
  display changes. The model takes them as commands of the same names.

- niri's `focus-follows-mouse` and `warp-mouse-to-focus`, both off by
  default and in the Layout menu. The pointer focuses the tiled window
  it rests on when that window shows whole (so following never scrolls
  the strip under it) and macOS has it on top (so a floating window
  above is never passed over); a key that moves the focus brings the
  pointer to the middle of the focused window, unless it is already in it.

- Nine more of niri's actions, each on a key and in the key guide:
  the workspace shown before (Control-Option-Command-0), moving the
  workspace up or down the list (Control-Option-Command-Page Up or
  Down), moving a window up or down its column
  (Control-Shift-Option-Command-Up or Down), the width before
  (Option-Shift-Command-minus), widening a column to fill the room the
  columns on screen leave (Option-Shift-Command-equals), centring the
  columns on screen together (Option-Command-comma), and switching the
  focus between floating and tiled windows
  (Option-Shift-Command-Return). `docs/PARITY.md` now lists only
  niri's actions that macOS or the app does otherwise.

- Window moves, resizes and raises leave the main thread (plan P1.4,
  F29). A bounded executor writes for each app one request at a time,
  apps taking turns (the one served longest ago goes next), with one of
  its four slots kept for focus and recovery, so an app that stops
  answering holds back only its own windows: a key pressed while one
  app is stuck now returns at once, where it waited a quarter of a
  second a window. A newer frame for a window replaces one not yet
  started. Each write comes back done, busy, gone or refused; a busy
  one is written again at the next poll, since its resize was never
  sent. A frame read back is stamped with the plan its window's last
  answered write carried out, so a window still waiting in the queue
  is never taken for the person's resize. A focus raise is answered
  before macOS's own report of the focus is heard again, and brings
  its app forward only if its window still has the focus.
- A window is told by its process, not its pid alone (plan P1.4). A pid
  names a process only while it runs, and macOS may give it to a later
  one. The tiler notes when each window's process started; a window
  listed for a later process with the same pid is a new window, and the
  old one is let go. Each write carries its window's id, never reused,
  so a result coming back late reaches only the window it was written
  for. The recovery journal records the start time too: Start Tiling
  and Rescue Windows never put a window back into a later process of
  the same app, and say "its app has quit and opened again". A journal
  written before this, with no start time, is still read and matched by
  pid and app.
- The welcome window shows an example strip of five mock windows,
  laid out by the real model (plan P1.10, Preview). Previous and Next,
  or the arrow keys, move the focus, and Shift with an arrow moves the
  column, with the place written beside them ("Browser · 2 of 5") and
  read by VoiceOver. It draws only Makiniri's own view, so it asks for
  no permission, and its model stops when the welcome closes.
- A display coming or going keeps the layout (plan P1.16, F19). Before,
  every window went back and tiling started again with one workspace
  per display. Now each display keeps its workspaces, named by the
  system's number for the display; a display gone lends its workspaces
  to the first display, out of sight, until it comes back, and they go
  home then. Makiniri waits for the displays to stay put for half a
  second, drops any glide still running, and puts every window in its
  new place at once. A stack too tall for a shorter display splits
  rather than giving a window no height. If the model refuses the new
  arrangement, Makiniri falls back to starting again, as before.
- One place where the model's state changes (plan P1.4): every protocol
  line is read into a typed input before anything changes, so a line
  that cannot be read is refused whole, and `unknown command` now
  comes before `send viewport first`.

- A release pipeline (`.github/workflows/release.yml`): from a signed
  `v*` tag it builds the release set, signs it with the Developer ID,
  notarises and staples it, checks the zip as a quarantined download is
  accepted by Gatekeeper, attests the build provenance of every file
  (`gh attestation verify`), and attaches them to a draft release for
  the maintainer to publish. A push to `release-check` runs it all but
  the release. Credentials live in a `release` environment pull
  requests never reach. `scripts/notarise.sh` holds the notarising
  steps, so the maintainer's Mac runs the same ones.

- A column more than a screen beyond its display's edge is parked in
  the corner hidden workspaces use, and moved no more until the strip
  brings it near (P0.6, D28). Before, every command moved every
  off-screen window to wherever macOS clamped it. The model names a
  parked window once, and each reply says the focused column's place
  and count (`column`), so the engine does half the work per command
  at 200 windows and the menu bar still counts every column.

- The menu-bar icon says where the focus is, as niri's bar does:
  "Safari · 2 of 5", the app by name and its column from the left,
  read by VoiceOver and shown on hover. The menu says whether macOS's
  "Displays have separate Spaces" is on and what that means for the
  strip, and offers Open at Login, off until ticked. Try Layout With
  says, once an app is ticked, how many windows it would tile and how
  many it leaves where they are.

- Each reply of the layout model carries the plan's revision, and every
  frame read back is stamped with the revision last written: a frame
  that arrives late, after a newer plan or a display change, is no
  longer judged against a plan it never answered, so it is never taken
  for the person's own width.

- `make soak SOAK=<seconds>`: a long run on fixture windows of seeded
  random actions and window opens and closes, checking after each the
  four release-stopping conditions (wrong recipient, exposed content,
  an unreachable window, a frame loop), and printing the counts with a
  95% upper bound per action. It takes the keyboard, so it runs only
  when asked for, on a Mac nobody is using; never in the gate.

- The interaction latency study's fixture stage (P0.2), in the gate:
  from asking for a move or resize to the app itself reporting the new
  frame, on one monotonic clock, 400 attempts per mode plus a whole
  tiling action, with refusals and timeouts counted apart. On this Mac
  a move's p95 is 107 µs and a whole action's 1.3 ms; `make check`
  fails at a p95 over 10 ms. Results and limits are in
  `docs/research/interaction-latency.md`.

- Tests for two release-stopping conditions, on fixture windows. After
  each of eleven actions, exactly one app holds the keyboard and its key
  window is the one Makiniri focused, asked of the fixture apps through
  their new `key` control, with no event posted. A window hidden on
  another workspace or in a tab shows no content on any display: at
  most a strip one point wide at its top edge, as low as macOS lets it
  go (32 points of height on 27.3, 89 on the macOS 26 CI runner's
  1024 by 768 display); the test asks the system to take the window
  lower and fails if it can.

- Presentation Mode (P1.17), one switch in the menu remembered across
  launches: the overview shows app icons only, so no app name is drawn
  on screen. VoiceOver labels name every overview button whatever the
  mode, and the focus ring and tab bars are hidden from VoiceOver as
  decoration.

- Reduce Motion is honoured: with it on, windows go straight to their
  place with no glide. It is read at every move, so turning it on or
  off while tiling takes effect at once.

- The menu-bar icon shows the logo's mark while nothing is tiled: the
  focused column filled between two outlined ones, in the logo's
  proportions.

- An app icon at the level of Apple's own: an Icon Composer document
  (`app/Support/Makiniri.icon`) with the logo's strip in two glass
  layers, which macOS 26 draws in light, dark, tinted and clear.
  `scripts/bundle.sh` compiles it with Xcode's `actool` into the app,
  with an `.icns` for older readers; the Quick Start test checks both.

- Per-app widths, as niri's `default-column-width`: **Width for** the
  app in use, in the menu (Full Width, 3/4, 2/3, 1/2, 1/3, 1/4 or
  Default), remembered per app, resizes its open windows at once and
  sets the width new ones open at. Rules can also go in
  `~/.config/makiniri/apps.conf` (`BUNDLE-ID WIDTH`, one per line); a
  menu choice wins over the file. The engine takes `open ID D SHARE`
  and `share S ID`.

- The gate checks the README against the house template: every section
  in the template's order, and no template variable left unfilled
  (scorecard C1). It also runs the Quick Start's `make bundle`, ad hoc
  signed into a scratch folder (`MAKINIRI_BUILD`), and the built app's
  `--help`.
- Apps in This Layout (plan P1.10): while tiling, the menu says which
  apps are managed and why each other app is outside the layout: its
  windows cannot be moved, macOS does not let Makiniri control it, or it
  is not answering (never mistaken for a refusal). It reads the apps
  when the menu opens, not on a timer. When a tiled window stops taking
  moves, it leaves the layout where it is and the menu says
  "Management paused for" its app, once.
- A software bill of materials: `make sbom` (`cargo xtask sbom`) writes
  an SPDX 2.3 document of what the release ships, from `Cargo.lock`, with
  our own code and no SBOM tool; `scripts/bundle.sh` puts it in `build/`.
  The same commit gives the same document.
- The release set (plan P1.12): from a clean commit, `scripts/bundle.sh`
  also writes `build/dist/` with the app as a zip, its Corresponding
  Source (`git archive` of the commit), the bill of materials, and
  `SHA256SUMS` listing every one. A tree with uncommitted changes gets
  no set, so a release cannot ship source that does not match it.
- An idle cost gate (plan P1.13): a window test runs `Makiniri --tile`
  on two fixture windows and fails if, idle, it uses 2% of a core or
  200 MB. Measured on the gate's debug build: 0.2% and 48 MB.
- `make install` and `make uninstall`: install into `~/Applications`
  (or `PREFIX`) without administrator rights; uninstall removes the app,
  its state, settings and Accessibility grant, and refuses while a
  recovery journal still holds windows not yet put back.
- A recovery journal (plan P1.14). Before any window moves, Makiniri
  writes where each window it holds was and where it is going, in a
  private folder in Application Support. If Makiniri crashes, is force
  quit or loses power, the next Start Tiling or Rescue Windows puts each
  window back, but only when it is certain which window is which; any
  it cannot place is listed with the reason and brought on screen. A
  lock refuses a second tiling Makiniri, and a journal that cannot be
  written stops tiling before anything moves. `MAKINIRI_STATE` moves
  the folder.
- Recovery while tiling (plan P1.14), in the menu: Pause Tiling (nothing
  moves and the shortcuts go back to the apps until Resume), Undo Layout
  (also Option-Command-Z; up to 32 layout changes, never a focus
  change), Release All Windows (tiling ends, every window stays where it
  is and hidden ones come back on screen), and Find Window, which lists
  the tiled windows by app and number: click one to show it where it is,
  or hold Option to bring it to the workspace in view.
- Which Window Was It? When recovery finds a record that several windows
  of one app could be, it no longer only lists it: the menu asks which
  window it was, rings each one as you point at it, and puts the one you
  pick back where it was before tiling.
- Record and replay (plan P1.11): `Makiniri --tile --record FILE` writes
  each command sent to the layout model, window numbers and sizes and
  never a title, and `makiniri-strip --replay FILE` gives the same
  replies on any machine. A corpus of traces is replayed by the gate.
- Code scanning: CodeQL checks the Rust, Swift and workflow code on
  every pull request and weekly (`docs/adr/0002-code-scanning.md`).

### Changed

- Scrolling the strip or swapping columns now only moves windows, with
  or without animations. It no longer also resizes them to the size they
  already have, which some apps answer with a full relayout. `--tile
  --latency` reports moves separately from whole-frame writes.
- An animation no longer waits for the apps it moves: its writes run off
  the main thread, so an app slow to answer (System Settings takes up to
  100 ms for a move) holds up neither the keys nor other apps' windows.
- Settings is simpler and does more. About and General say what
  Makiniri is in one sentence and link to makiniri.com. Permission
  shows whether Makiniri is allowed and, until it is, a button that
  opens the Accessibility list; it updates on coming back from System
  Settings. Layout sets a new window's width, the gaps, animations and
  the overview's hot corner in the window, without the config file,
  which still overrides what it names. The report for a problem moves
  to General > Troubleshooting, saying what it is for.
- Shortcuts groups the actions (Move, Workspaces, Size, Windows), each
  with an icon, its name, a line where the name is not enough, and its
  keys drawn as keys: click them and type new ones, or clear them with
  the bin.
- The keyboard shortcuts screen has a centred header: the logo,
  Makiniri, and Keyboard Shortcuts.
- The ring follows the accent colour of System Settings > Appearance as
  it looks in Light and Dark (Auto follows them), at once when either
  changes; Reduce Transparency draws it solid, Increase Contrast wider.

- The keys are niri's: Option-Command stands in for niri's Mod (Super)
  key, and niri's Control and Shift layers are kept, so someone coming
  from niri on Linux presses what they already know (Option-Command-R
  cycles widths, -F full width, -C centres, -O overview, -Up and -Down
  move within a column, Control to move, -1 to 9 workspaces). Where
  macOS already uses one of niri's chords (Option-Command-W, -H, -D, -M,
  -V), macOS keeps it. The key guide is Option-Shift-Command-/.
- Settings has a Shortcuts page, as macOS's Keyboard settings have:
  double-click a shortcut and type new keys, untick one to turn it off,
  or Restore Defaults. A chord macOS answers, or another action's, is
  refused; one with Command alone is allowed with a warning that apps
  lose it while tiling. A change applies at once.

- The menu is as simple as macOS's own: a Tiling switch with what it is
  doing under it, Undo Layout (shown with its shortcut, Option-Command-Z),
  Float and Width for the app in use, Keyboard Shortcuts…, Settings…
  (Command-Comma) and Quit. Rescue Windows shows only while not tiling;
  "Which Window Was It?" and a config error only when there is one.
  Turning Tiling off with Option held releases every window where it
  is (was Release All Windows).
- A Settings window holds what is set once: scrolling (niri's
  centring), focus and pointer, presentation mode, Open at Login, the
  Spaces setting, the apps in the layout, and the Capability Report.
- Settings is laid out as macOS's own: General, Layout and Apps pages in
  a toolbar, each section named on the left with its controls on the
  right and a line saying what each does. General opens with what
  Makiniri is, its icon and version, and says whether macOS allows it
  to arrange windows, with a link to Privacy & Security.
- About Makiniri, in the menu, shows macOS's own About window: icon,
  version, copyright and what Makiniri is.
- Settings, About, the welcome and the Capability Report open in front
  of every app's windows, even while macOS is still switching apps (it
  had left Settings behind a kitty window). The keyboard shortcuts
  screen closes on a click anywhere or Escape, and shows the logo, as
  the welcome does. What Makiniri is, everywhere it is said, no longer
  assumes the reader knows niri.
- CleanMyMac, which keeps its own window centred, floats without being
  asked, its helpers too (`com.macpaw.CleanMyMac5`).
- Pause Tiling and Find Window are gone: the switch (with or without
  Option) and Undo Layout cover the first, the overview the second.

- A new logo and app icon, drawn to the Beonux icon guidelines: a
  neutral-dark tile, as for a system tool, with white ink in place of
  the navy and teal, and every column an outline glazed at 18%; the
  focused column is the wider one. The app icon keeps macOS's glass
  material, and the menu-bar mark shown while not tiling follows the
  logo. The logo is published as `makiniri-0.0.2.svg`; the earlier
  `makiniri.svg` stays as it was.

- Makiniri's icons follow the Beonux icon guidelines where they apply on
  macOS. State is told by shape as well as colour: the tab showing in a
  tabbed column has a full-width segment and the others half, and the
  welcome's example strip rings its focused window. The menu-bar icons
  are fitted to the pixel grid at 1x and 2x, so their strokes no longer
  blur across two pixels, and the app icon's layers carry a title.

- Show Keys is short: eight everyday keys (focus, move, workspace,
  width, full width, overview, undo, stop), a pair of directions on one
  line. Pressing Option-Command-/ again shows every key, and a third
  time hides them. The welcome window shows the short list.
- Version 0.0.1, the first public release, on GitHub and later the App
  Store (plan D23). It replaces the source-only 0.0.1 pre-release of
  2026-12-18 (below), withdrawn with its tag at the owner's decision
  (2026-12-20).
- Windows are followed by their apps' Accessibility notifications,
  including a window closed in the background, so a change is tiled at
  once; the poll that did this twice a second is now a backstop every
  two seconds (plan P1.4).
- The engine answers a command about 2.6 times faster: frames are
  computed in plain loops, and each reply is written into one reused
  byte buffer, a frame line at a time with eight digits per word. At
  200 windows the bench's p95 went from 5.9 to 2.3 microseconds on this
  Mac, and the gate's budget is lowered from 20 to 12 microseconds,
  which CI's slower runners must meet too.

### Fixed

- A panel in which a person types, such as the notepad, has the keys as soon as
  it opens. It needed a click first, and the letters went to the window behind.
  A shortcut to a window, or a new window, takes the keys there.
- On Linux, a touch opened the keyboard on the screen in any window of a
  Qt app, with a field for text or without one. A field counts now when
  the app says what is written in it.
- The Caps Lock light of a keyboard that joins could stay dark: the kernel
  sets the lights of a new keyboard itself, at times after us.
- Undo no longer forgets a window that was set aside after the step it
  goes back to. The Mac app never met this, because it starts its undo
  history again when a window is set aside.
- On macOS 27.3, Makiniri sends you to the list where it can be
  allowed: Privacy & Security > System & App Protection Override.
  Its messages named Accessibility, which on 27.3 lists only
  assistive tools, and where Makiniri cannot be added.
- A Desktop shown again comes back as it was left: every window at
  its place, the same one focused, whichever order macOS lists them
  in. It could come back scrolled elsewhere or with two windows
  swapped.
- A window set aside on a wide display comes back whole on a narrower
  one after a display change, instead of past the screen's edge.
- Swapping two windows with macOS's own tiling keys no longer leaves
  them at macOS's sizes or makes them jump: both go back to their
  columns' sizes, and are held there while macOS's animation runs.
- A window first seen as wide as a full-width column, as one left full
  width on another Desktop is, opens full width instead of at the
  default half.
- The focus ring stays with its Desktop's windows while Desktops slide,
  and appears on the new Desktop as soon as it has landed, the sign
  that Makiniri tiles there too. It is never drawn over Makiniri's own
  windows, such as Settings.

- Stop Tiling and Release All Windows could leave a window in its
  tiled place: a frame write already running when they put the windows
  back could land after them. They now wait, up to a second, for the
  writes running to end.
- A window placed at once while a glide was still moving it (Reduce
  Motion switched on mid-glide, say) was carried on by that glide to
  where the previous layout wanted it. It now leaves the glide.
- Switching Desktops could briefly tile both Desktops' windows in one
  strip: macOS can list the new Desktop's windows before it says the
  Desktop changed, and the windows left were set aside only after
  three listings. The windows slid toward a layout of both and back,
  and the focus ring jumped with them. A listing that brings new or
  returning windows as tiled ones drop out now sets the dropped ones
  aside at once.
- Coming back to a Desktop could leave its layout scrolled wrong: with
  the right of two windows focused, the left one came back off screen.
  The window that had the focus now comes back where it stood, and the
  others around it, so a Desktop is as it was left.
- A `Makiniri msg event-stream` client that stopped reading held up
  Makiniri, keys and all, for 5 s at each layout change once its socket
  filled. A subscriber is now never waited on: one too far behind to
  take a line whole is dropped, and can connect again.
- A `Makiniri msg` client that asked for a long reply (`windows`, with
  many windows) and did not read it held up Makiniri for 5 s the same
  way. Replies are now sent off the main thread.
- Makiniri waited without end for its layout model to answer. A model
  that stopped answering would have frozen Makiniri with every window
  where it was. Each command now has 2 s (the model takes
  microseconds); past that the model is stopped, and tiling ends with
  every window put back.
- A move or resize sent to an app that had stopped answering held
  Makiniri, keys and all, for macOS's own timeout (1.5 s a write on
  the test Mac) instead of a quarter of a second. The timeout was set
  on each app, and macOS does not pass it on to the windows read from
  it; it is now set on every window where it is found (listed, under
  the pointer, focused). A move the app does not answer is not followed
  by a resize, and a write now says what came of it (done, busy, gone
  or refused), so a busy app counts as timed out in the latency
  report, not as refused (plan P1.4, F29, F30).
- A tabbed column could keep more windows than a shorter display has
  room for as rows, so letting the tabs out or setting a row's height
  gave windows a negative height or stopped the model. Every column,
  tabbed or not, now splits to fit a display that shrinks under it.
  Found by fuzzing the new `displays` command.
- A window could be let go while its app was busy: when the app stopped
  answering between two reads, a read that timed out counted as "no
  longer movable". Now a window is seen gone only if its app answered
  every read.
- Switching macOS Desktop changed the layout, and switching back lost
  it: macOS lists only the windows of the Desktop shown, so after three
  listings the windows left behind were let go and their columns
  forgotten. They are now set aside with their place kept, at once on a
  Desktop switch (`away ID` in the engine), never moved while away, and
  put back in their columns (`back ID`) when their Desktop shows again;
  Stop Tiling still puts them back where they were.
- A window missing from one listing of an app's windows (a busy app, a
  Space change) was dropped and tiled again as a new window, losing
  where Stop Tiling puts it back. It is now kept until it is seen gone
  or missing from three listings in a row (plan P1.11).

### From the withdrawn pre-release (2026-12-18)

#### Added

- The implementation plan, version 3.
- Makiniri.app, a signed menu-bar app that tiles (plan D17): Start
  Tiling, Stop Tiling, Rescue Windows, Capability Report, Quit. Stopping
  or quitting puts every window back.
- A per-app capability model with allowed, denied, unknown and
  unavailable states, and the raw AX error behind each.
- A read-only private API inventory, and a build without private symbols.
- Four fixture apps with a control socket, and a fixture driver that
  moves only their windows.
- A preview of the scrolling strip, brought forward from 0.0.4: the
  layout model in Rust (`makiniri-layout`, driven over a line protocol by
  `makiniri-strip`) and `makiniri-strip-preview`, which arranges the fixture
  apps with Option-Command shortcuts and restores them on quit.
- The repository gate, `cargo xtask ci`, with an observation-only
  check, a dependency baseline and a standards-version check.
- The macOS 27.2.1 capability baseline.
- Makiniri's mark, three columns with the focused one filled and wider,
  as the menu-bar icon while not tiling and as the logo on cloudcdn.pro
  and makiniri.com. It replaces an SF Symbol, which Apple's terms do not
  allow in a logo.
- The capability report names only Apple's apps and Makiniri's own;
  other apps are listed as "(other app)".
- Gates on Rust coverage (every file at 100%), engine speed (p95 at
  most 20 µs at 200 windows, ten times under the plan's budget) and
  fuzzing (seed replay in the gate, ClusterFuzzLite in CI).
- Swift coverage at 100% in the gate, executables included: their logic
  moved into library targets, and window tests launch the fixture apps,
  driver, preview and host from the test process.
- A fixture `stall <ms>` command, the first of the P0.7 controls: the
  app replies, then hangs, so tests see AX calls time out.
- Tiling (plan D17): the standard windows on the main display in the
  scrolling strip, with the preview's shortcuts, from the menu or from
  `Makiniri --tile`. New windows open right of the focus, a click moves
  the focus, and stopping, quitting, Control-C or an error puts every
  window back. `--list` shows what it would tile without moving
  anything, `--rescue` brings back windows more than half off screen,
  and `--exclude` leaves an app alone. The layout model,
  `makiniri-strip`, ships inside the app bundle.
- `focus ID` in the strip protocol, so the model follows a click.
- Windows glide into place; an accent ring marks the focused column;
  the menu-bar icon draws the strip; Option-Command with a two-finger
  sideways swipe scrolls it; Option-Command-Down toggles full width
  (`toggle-full-width` in the strip protocol).
- A welcome window on first launch, a key guide on Option-Command-/
  and Show Keys in the menu, written from the registered shortcuts.
- New windows tile at once: Accessibility notifications per app (a
  window opening, taking focus, moving or resizing) refresh the strip
  within 50 ms of the last one, and the poll stays as a backstop.
- Sizes are honoured: a window dragged to a new width keeps it and its
  neighbours move; an app that refuses a width has its real width
  adopted; a stray height is put back once. Quarter widths, and
  Option-Command-1 to 4 for 1/4 to 4/4 (`width ID POINTS` and
  `share S` in the strip protocol).
- Stacked columns, as niri's: Option-Command-[ and ] stack a window into
  the next column or take it out into its own, and
  Control-Option-Command-Up and Down move the focus within a column,
  whose windows share its height (`consume-or-expel-left`,
  `consume-or-expel-right`, `focus-up`, `focus-down` in the strip
  protocol). The menu-bar icon draws stacked windows one above the other.
- Floating windows: Option-Command-Return lifts the window in use out of
  the strip, back where it was, and tiles it again; "Always Float" in
  the menu keeps every window of the app in use out of the strip, and is
  remembered.
- Mouse move and resize: Option-Command-drag moves a tiled column along
  the strip, Option-Command-Shift-drag sets its width, and any other
  window moves or resizes freely. An event tap claims only clicks made
  with Option-Command held; all window work waits until the tap has
  answered, and a tap macOS disables is enabled again.
- Workspaces and every display, as niri has them: each display has its
  own strip and workspaces stacked top to bottom, always one empty at
  the bottom. Option-Command-Page Up and Down switch workspace (with
  Shift, the column goes too); Control-Option-Command-Left and Right
  focus the display beside (with Shift, the column goes there); focus
  left or right past a strip's end goes on to the next display. Windows
  on a workspace not shown wait in a corner of their display, one point
  on screen; Command-Tab to one shows its workspace. A display change
  puts every window back and tiles again. The strip protocol gains
  `display`, `open ID D`, the workspace and display commands, and
  `hidden ID D` in replies.
- Every chord is now Option-Command (focus, move, widths, stacks,
  float, keys, stop, mouse drags and the swipe); focus within a stack is
  Control-Option-Command-Up and Down.
- Tiling resumes when Makiniri opens, unless you stopped it yourself
  (Stop Tiling or Option-Command-Q); quitting the app keeps it on.
- Tiling that stops on its own says why in the menu ("Stopped: ...;
  put N windows back"), where before the reason went only to a log an
  app opened from Finder never shows.
- A column dragged to a screen edge keeps travelling along the strip, a
  place every 0.3 s, until the pointer leaves the edge or lets go.
- Rows in a stack take their own heights: Option-Command-Shift-drag, or
  a stacked window's edge dragged the ordinary way, sets one row and the
  others share the rest (`height ID POINTS` in the strip protocol).
- niri's own column actions: Option-Command-. centres the column,
  Option-Command-Home and End focus the first and last column (with
  Shift, the column moves there), Option-Command-minus and equals step
  the width by a tenth of the screen, and Control-Option-Command-1 to 9
  shows workspace 1 to 9 (with Shift, the column goes too). The key
  guide lays its rows out in two halves to fit a laptop screen.
- Tabbed columns, as niri's: Option-Command-\\ shows a stacked column as
  tabs, its active window full height and the others parked out of
  sight until focus moves to them (`toggle-tabbed` in the protocol). A
  bar in the gap left of the column shows a segment per tab, the one
  showing filled, as niri's tab indicator (`tabs ID COUNT INDEX`).
- niri's overview, as a first slice of P2.3: Option-Command-` shows
  every workspace's columns as buttons naming each window's app, with
  its icon (no screen capture, no window titles); a click goes to that
  window and its workspace, and Escape closes it (`overview` and
  `place D W C ID` in the protocol).
- niri's window heights: Option-Command-Shift-Up gives a stacked window
  the next preset height (a third, a half, two thirds of the column),
  and Option-Command-Shift-Down makes the rows equal again.
- Fixture controls for P0.7: `reject on|off` makes a fixture refuse
  Accessibility moves and resizes, `maxwidth` joins `minwidth`, and the
  driver gains `width <fixture> <points>`.

#### Changed

- The bundle identifiers are `com.sebastienrousseau.makiniri` and
  `com.sebastienrousseau.makiniri.fixture.A` to `D` (ADR 0001,
  amended). Allow Makiniri again in Privacy & Security > Accessibility.
- Every component is named after Makiniri (`makiniri-layout`,
  `makiniri-strip`, `MakiniriHost`, `MAKINIRI_STRIP`), not "maki", and
  the menu bar shows an icon, not the text "Maki".
- Focus and move use Option-Command-Left and Right (with Shift to move),
  not H and L, and width Option-Command-Up, not R, which a terminal
  needs (the owner's request and report).

#### Fixed

- The strip preview no longer crashes when `makiniri-strip` cannot start,
  and no longer ends on SIGPIPE when the model exits.
- The coverage gates fail when `llvm-cov report` fails. Before, the
  Rust gate read its empty output as no file below 100% and passed.
