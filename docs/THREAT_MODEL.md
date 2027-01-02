<!-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Threat model

This covers the Linux window manager of Beonux (`linux/`) and the Mac app
(`app/`). It names what guards a person, the file or test that shows it,
and what is not guarded.

## What is protected

What is on the screen, what a person types, and the word of the person: a
press on a question must be theirs. The window manager stands between all
programs, so it decides who sees, who types and who draws on top.

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    BOX["<b>Program in a sandbox</b><br/>Such as one from Flathub"]:::ingress
    APP["<b>Program of the person</b><br/>Outside of a sandbox"]:::ingress
    SHELL["<b>Named programs</b><br/>The shell of the desktop"]:::control
    WM["<b>Window manager</b><br/>linux/src/"]:::security
    HAND["<b>Screen and keys</b><br/>What a person sees and types"]:::storage
    BOX -->|"its own window"| WM
    APP -->|"more, see below"| WM
    SHELL -->|"pictures and questions"| WM
    WM --> HAND
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. Who asks the window manager. A program in a sandbox gets the least, and only the programs that the settings name may take pictures of the screen and draw the questions.

**Legend:** blue is a program that is not trusted, amber belongs to the desktop, green decides, grey is what is protected. An arrow shows who asks whom.

**Terms & units:** Sandbox: a fence around a program. Shell: the bar, the dock and the questions of the desktop. Agent: a program that works for a person and sees the desktop. EDID: what a screen says of itself. IPC: how programs talk to each other. AX: the Accessibility interface of macOS. Lean 4: a language in which a proof is checked by a program.

## Linux: threats

| # | Threat | What stops it | Shown by |
| :--- | :--- | :--- | :--- |
| T1 | The lock screen stops, and the desktop is open | It stays hidden, and only a program that holds a confirmed lock opens it | `test_a_dead_lock_stays_locked` in [lock_test.py](../linux/tests/lock_test.py); proved in [lock](../crates/makiniri-rules/proofs/anneal/lock) |
| T2 | A second program takes the lock | It is refused while one holds it | `test_a_second_lock_is_refused` in the same file |
| T3 | A shared screen shows the desktop after it was locked | It shows the lock, and a shared window stands still | `test_a_shared_screen_that_is_locked_shows_the_lock` in [share_test.py](../linux/tests/share_test.py) |
| T4 | A program in a sandbox draws over others, locks the screen or reads the clipboard | These ways are not offered to it | `trusted` in [named.rs](../linux/src/named.rs); `test_a_sandbox_sees_less` in [programs_test.py](../linux/tests/programs_test.py) |
| T5 | A program takes pictures of the screen without a question | With `pictures-by` in the settings, only the named programs may, and only when all that started them are named. The picture of one window over the socket has the same rule, and an agent takes none there | [named.rs](../linux/src/named.rs), [shell.rs](../linux/src/shell.rs) and their tests |
| T6 | A program draws a false question of the desktop | Names that begin with `beonux:` are for the named programs | `may_draw` in [named.rs](../linux/src/named.rs) |
| T7 | A program answers a question for the person | Only a press of a person on the question counts, and only one that began a second after its picture came. No other program can lie over it | `test_no_program_answers_for_the_person` in [agent_test.py](../linux/tests/agent_test.py), `test_no_program_approves` in [pill_test.py](../linux/tests/pill_test.py), `test_no_program_allows_a_tool` in [tool_test.py](../linux/tests/tool_test.py), [question_attack_test.py](../linux/tests/question_attack_test.py) |
| T8 | An agent sees or does more than it was allowed | It works only after a yes, waits when the person touches anything, and ends at the lock. System Settings is closed to it, and so is each terminal until a person says yes to that one window | [agent_test.py](../linux/tests/agent_test.py), [acts_test.py](../linux/tests/acts_test.py); the rule is proved in [agent](../crates/makiniri-rules/proofs/anneal/agent) |
| T9 | A program types through the keyboard on the screen | Its keys count only while a finger is on it | `test_nobody_types_without_a_finger` in [typing_test.py](../linux/tests/typing_test.py) |
| T10 | A program sends endless lines or floods connections to the socket | A line ends at 64 KiB, at most 4 MiB wait for a program that does not read, and at most 128 clients may connect at once | [pipes.rs](../crates/makiniri-ipc/src/pipes.rs), [shell.rs](../linux/src/shell.rs) |
| T11 | A damaged settings file, cursor file or EDID stops the desktop | The readers are fuzzed, and the last good settings stay in use | [fuzz_targets](../fuzz/fuzz_targets), [fuzz.yml](../.github/workflows/fuzz.yml), [CONFIG.md](CONFIG.md) |
| T12 | Another user of the computer reads a picture of a window | The file is new and for this user only | `shoot` in [copy.rs](../linux/src/copy.rs) |
| T13 | A package from outside brings something bad | Versions are pinned, and `cargo deny` checks them | [Cargo.lock](../linux/Cargo.lock), [deny.toml](../linux/deny.toml), [ADR 0003](adr/0003-smithay.md) |

## Linux: what is not stopped

- **A program of the same person, outside of a sandbox.** It can lock the
  screen and read the clipboard. It can also get around `pictures-by`, by
  letting systemd start a named program. The same way gives it the names
  that begin with `beonux:`, so it could also draw a question that nobody
  sees and take a click as a yes. Only a sandbox is a wall
  ([named.rs](../linux/src/named.rs)).
- **Settings without `pictures-by`.** Then each program outside of a
  sandbox may take pictures, and draw the names that begin with `beonux:`.
- **The socket.** It lies in the folder that only this user can read
  ([shell.rs](../linux/src/shell.rs)). Each program of the same user can use
  it, for example to close a window or to read the titles of all windows. An
  agent hears no title of a terminal on the connection on which it asks, but
  outside of a sandbox it can open a second one as any other program.
- **What an app shows to an agent.** A page can hold words that mislead an
  agent. The person can stop it at any time.
- **Drivers and Smithay.** The graphics driver, the input libraries and
  Smithay have unsafe code of their own.
- **The proofs cover the rules**, not the code that tells the rules what has
  happened. That code is tested on virtual screens
  ([linux/tests](../linux/tests)).

## Mac: threats

| # | Threat | What stops it | Shown by |
| :--- | :--- | :--- | :--- |
| M1 | A window is moved and cannot be found again | Every recorded place is restored at the end, and `--rescue` brings windows back | [ARCHITECTURE.md](ARCHITECTURE.md), Tiling |
| M2 | Another user controls the app through its socket | The file is for this user only, and a connection of another user is closed unread | [Control.swift](../app/Sources/Tiling/Control.swift) |
| M3 | The app asks for access without a reason | It asks only after the person chooses Start Tiling or Capability Report | [ARCHITECTURE.md](ARCHITECTURE.md), Boundaries |
| M4 | A part that should only look changes another app | A check of the source refuses it | `cargo xtask source`, in [ARCHITECTURE.md](ARCHITECTURE.md), Boundaries |
| M5 | A package from outside brings something bad | The app has none, and the baseline is empty | [Package.swift](../app/Package.swift), [POLICIES.md](POLICIES.md) |

## Mac: what is not stopped

- **Accessibility access is wide.** macOS gives it whole: an app that has it
  can read and move the windows of others. The app does not read titles
  ([ARCHITECTURE.md](ARCHITECTURE.md), Data).
- **A program of the same person** can send it commands.

## Reports

[SECURITY.md](../SECURITY.md) says what counts as a vulnerability and how to
report it in private.
