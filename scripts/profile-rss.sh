#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Profile Beonux / makiniri compositor memory on hardware GLES (for example
# Raspberry Pi 4 or 5). Separates private heap/anonymous memory (RssAnon)
# from shared libraries and DMA-BUF/GBM/Mesa/DRM mappings (Pss, RssFile,
# RssShmem, SwapPss).
#
#   scripts/profile-rss.sh [pid]
set -euo pipefail

pid="${1:-}"
if [[ -z "$pid" ]]; then
  pid="$(pgrep -x makiniri | head -n 1 || true)"
fi

if [[ -z "$pid" ]] || [[ ! -r "/proc/$pid/smaps_rollup" ]]; then
  echo "Usage: scripts/profile-rss.sh [pid]" >&2
  echo "No readable /proc/<pid>/smaps_rollup found for makiniri." >&2
  exit 1
fi

echo "=== Host & GPU ==="
uname -a
if [[ -r /proc/device-tree/model ]]; then
  tr -d '\0' < /proc/device-tree/model
  echo
fi
if command -v glxinfo >/dev/null 2>&1; then
  glxinfo -B 2>/dev/null | grep -E 'OpenGL (vendor|renderer|version)' || true
elif command -v eglinfo >/dev/null 2>&1; then
  eglinfo -B 2>/dev/null | grep -E 'OpenGL ES profile (vendor|renderer|version)' | head -n 6 || true
fi

echo ""
echo "=== Process ==="
ps -p "$pid" -o pid=,ppid=,comm=,rss=,vsz=,etime=

echo ""
echo "=== /proc/$pid/smaps_rollup (reclaimable vs shared) ==="
grep -E '^(Rss|Pss|Pss_Anon|Pss_File|Pss_Shmem|Shared_Clean|Shared_Dirty|Private_Clean|Private_Dirty|Referenced|Anonymous|RssAnon|RssFile|RssShmem|Swap|SwapPss):' "/proc/$pid/smaps_rollup" || true

echo ""
echo "=== /proc/$pid/status (VmRSS breakdown) ==="
grep -E '^(VmPeak|VmSize|VmHWM|VmRSS|RssAnon|RssFile|RssShmem|VmData|VmStk|VmExe|VmLib|VmSwap|Threads):' "/proc/$pid/status" || true

echo ""
echo "=== Categorised /proc/$pid/smaps breakdown (PSS & Private_Dirty, KB) ==="
awk '
  /^[0-9a-f]+-[0-9a-f]+ / {
    path = ($6 != "") ? $6 : "[anon]"
    if (path ~ /(dri|drm|gbm|mesa|gallium|v3d|vc4|vulkan|egl|gles|dmabuf|anon_inode:dmabuf|memfd)/) cat = "gpu_gbm_dmabuf"
    else if (path ~ /(xkb|fontconfig|freetype|pango|cairo|harfbuzz)/) cat = "xkb_fonts"
    else if (path ~ /(wayland|smithay|libinput|udev|seat|drm)/) cat = "wayland_input"
    else if (path ~ /makiniri/) cat = "makiniri_bin"
    else if (path ~ /^\[heap\]$/) cat = "heap"
    else if (path ~ /^\[stack/) cat = "stack"
    else if (path ~ /^\[anon/) cat = "anon_mmap"
    else if (path ~ /\.so/) cat = "other_shared_libs"
    else cat = "other_files"
    next
  }
  /^Rss:/           { rss[cat]  += $2 }
  /^Pss:/           { pss[cat]  += $2 }
  /^Private_Dirty:/ { pdir[cat] += $2 }
  /^Shared_Dirty:/  { sdir[cat] += $2 }
  END {
    printf "%-18s %10s %10s %14s %13s\n", "category", "RSS_KB", "PSS_KB", "PrivDirty_KB", "ShrDirty_KB"
    printf "%-18s %10s %10s %14s %13s\n", "--------", "------", "------", "------------", "-----------"
    for (c in rss) {
      printf "%-18s %10d %10d %14d %13d\n", c, rss[c], pss[c], pdir[c], sdir[c]
      tr += rss[c]; tp += pss[c]; tpd += pdir[c]; tsd += sdir[c]
    }
    printf "%-18s %10s %10s %14s %13s\n", "--------", "------", "------", "------------", "-----------"
    printf "%-18s %10d %10d %14d %13d\n", "TOTAL", tr, tp, tpd, tsd
  }
' "/proc/$pid/smaps" | sort -k3 -rn

if command -v pmap >/dev/null 2>&1; then
  echo ""
  echo "=== Top 20 mappings by RSS (pmap -x $pid) ==="
  pmap -x "$pid" | awk 'NR <= 2 || NF >= 6' | sort -k3 -rn | head -n 22
fi
