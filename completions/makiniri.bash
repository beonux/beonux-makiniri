# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
_makiniri_requests='
    action beonux-keys event-stream focused-output focused-window output outputs overview-state version windows
    workspaces'
_makiniri_actions='
    acknowledge-status close-overview close-window cluster-action focus-column-left focus-column-right
    focus-monitor focus-window focus-workspace focus-workspace-down focus-workspace-previous focus-workspace-up
    fullscreen-window load-config-file move-workspace-to-index open-overview power-off-monitors power-on-monitors
    quit reduce-motion screenshot-window set-column-width set-status set-workspace-name show-app-windows
    show-desktop switch-layout toggle-overview toggle-window-floating type-key unset-workspace-name window-action'

_makiniri() {
    local word=${COMP_WORDS[COMP_CWORD]} before=${COMP_WORDS[COMP_CWORD - 1]} words
    case $before in
    -c | --config) mapfile -t COMPREPLY < <(compgen -f -- "$word") && return ;;
    msg | --json) words="$_makiniri_requests --json" ;;
    action) words=$_makiniri_actions ;;
    validate) words='-c --config' ;;
    makiniri) words='msg validate -c --config --session -h --help -V --version' ;;
    *) words='' ;;
    esac
    mapfile -t COMPREPLY < <(compgen -W "$words" -- "$word")
}
complete -F _makiniri makiniri
