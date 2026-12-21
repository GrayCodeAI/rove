# The zsh `complete-live.txt` runs: compsys and Rove's Tab from this checkout
# (`rove-complete` links to it; `run`'s staged copy holds the script itself),
# nothing of the user's.
unset HISTFILE
PS1='%1~ %# '
RPS1=''
autoload -Uz compinit && compinit -D
'builtin' 'source' "$ZDOTDIR/rove-complete"
