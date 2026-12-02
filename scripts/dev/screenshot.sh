#!/bin/zsh
# Captures the debug app's window, also in the background: screenshot.sh [@settings] <out.png> [--overlay]
# Picks its largest normal window so sheets don't hide the app; the release app is never captured. With
# --overlay it picks the open overlay instead: the visible window on the highest level above normal windows.
# A first argument `@settings` captures the Settings window (by its title), as `js.sh` targets windows by label.
TITLE=""
if [[ "$1" == @* ]]; then
  case "$1" in
    @settings) TITLE="Settings" ;;
    *) echo "Unknown window $1 (known: @settings)" >&2; exit 2 ;;
  esac
  shift
fi
MODE=${2:-window}
WID=$(swift - "$MODE" "$TITLE" <<'SWIFT' 2>/dev/null
import CoreGraphics
let overlay = CommandLine.arguments[1] == "--overlay"
let title = CommandLine.arguments[2]
if let session = CGSessionCopyCurrentDictionary() as? [String: Any],
   session["CGSSessionScreenIsLocked"] as? Bool == true {
  print("locked")
  exit(0)
}
let all = CGWindowListCopyWindowInfo(.optionAll, kCGNullWindowID) as! [[String: Any]]
// macOS reports a window on another Space as not on screen; then any window of the app counts.
let ownWindows = all.filter {
  ($0["kCGWindowOwnerName"] as? String) == "Taskboard (Debug)" && (title.isEmpty || ($0["kCGWindowName"] as? String) == title)
}
let onscreen = ownWindows.filter { ($0["kCGWindowIsOnscreen"] as? Bool) == true }
var best: (id: Int, layer: Int, area: Double) = (0, -1, 0)
for w in (onscreen.isEmpty ? ownWindows : onscreen) {
  let layer = w["kCGWindowLayer"] as? Int ?? 0
  if overlay {
    guard layer > 0, (w["kCGWindowAlpha"] as? Double ?? 0) > 0.5 else { continue }
  } else if layer != 0 {
    continue
  }
  let b = w["kCGWindowBounds"] as! [String: Double]
  let area = b["Width"]! * b["Height"]!
  if layer > best.layer || (layer == best.layer && area > best.area) {
    best = (w["kCGWindowNumber"] as! Int, layer, area)
  }
}
print(best.id)
SWIFT
)
[[ "$WID" == locked ]] && { echo "The screen is locked; unlock it to capture the debug app" >&2; exit 1; }
[[ -n "$WID" && "$WID" != 0 ]] || { echo "No ${TITLE:+$TITLE }window of the debug app to capture" >&2; exit 1; }
screencapture -x -o -l "$WID" "$1" 2>/dev/null || { echo "Could not capture the window (is the screen locked or asleep?)" >&2; exit 1; }
