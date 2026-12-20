@AGENTS.md

## Claude Code

- Edit files with the Edit tool where you can; it keeps LF line endings.
- Don't run inline heredoc scripts in the Bash tool (`python - <<'EOF' ... EOF`): long
  bodies fail with "unexpected EOF", and so do one-liners that mix `$(...)` with
  `$'\r'`. Write the script to the scratchpad and run `python <path>`.
- Write hunk patches and long commit messages to the scratchpad. Commit with
  `git commit -F <file>`.
- `git add -p` and other interactive commands can't be answered here.
- Use PowerShell for byte-level checks, such as counting CRLF.
