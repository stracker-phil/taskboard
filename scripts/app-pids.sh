# Sourced by scripts that start or stop Taskboard. `app_pids path/to/taskboard` lists the app process ids of
# the release or the debug build, whichever the path names, wherever it runs from: its binary with no
# arguments or only the app's own options (`--hidden`, `--log-level <level>`), never a CLI call (it names a
# subcommand). A new app option joins `options`.
app_pids() {
  local bundle='Taskboard'
  [[ "$1" == *"Taskboard (Debug).app/"* ]] && bundle='Taskboard \(Debug\)'
  local options=' --hidden| --log-level[= ][a-z]+'
  pgrep -f "${bundle}\.app/Contents/MacOS/taskboard(${options})*$"
}
