# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
set -g __makiniri_requests \
    action beonux-keys event-stream focused-output focused-window output outputs overview-state version windows \
    workspaces
set -g __makiniri_actions \
    acknowledge-status close-overview close-window cluster-action focus-column-left focus-column-right \
    focus-monitor focus-window focus-workspace focus-workspace-down focus-workspace-previous focus-workspace-up \
    fullscreen-window load-config-file move-workspace-to-index open-overview power-off-monitors power-on-monitors \
    quit reduce-motion screenshot-window set-column-width set-status set-workspace-name show-app-windows \
    show-desktop switch-layout toggle-overview toggle-window-floating type-key unset-workspace-name window-action

complete -c makiniri -f
complete -c makiniri -n __fish_use_subcommand -a msg -d 'Put a request to the one that runs'
complete -c makiniri -n __fish_use_subcommand -a validate -d 'Say whether a config file can be read'
complete -c makiniri -n 'not __fish_seen_subcommand_from msg' -s c -l config -r -F -d 'Read this config file'
complete -c makiniri -n __fish_use_subcommand -l session -d 'Tell systemd and D-Bus'
complete -c makiniri -n __fish_use_subcommand -s h -l help -d 'Show how to call it'
complete -c makiniri -n __fish_use_subcommand -s V -l version -d 'Show the version'
complete -c makiniri -n '__fish_seen_subcommand_from msg' -l json -d 'Answer for a program'
complete -c makiniri -n '__fish_seen_subcommand_from msg; and not __fish_seen_subcommand_from $__makiniri_requests' -a "$__makiniri_requests"
complete -c makiniri -n '__fish_seen_subcommand_from action; and not __fish_seen_subcommand_from $__makiniri_actions' -a "$__makiniri_actions"
