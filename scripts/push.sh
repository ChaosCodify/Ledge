#!/usr/bin/env bash
set -euo pipefail

# Commit message (default "update")
MSG="${1:-update}"

if [ ! -d ".git" ]; then
  echo ">> No git repo found. Initializing..."
  git init -b main
fi

if [ -z "$(git config user.email)" ] || [ -z "$(git config user.name)" ]; then
  echo ">> Setting a local commit identity (you can change it later)."
  git config user.email "you@example.com"
  git config user.name "you"
fi

git add -A
git commit -m "$MSG" || echo ">> Nothing to commit (or commit failed)."

if ! git remote get-url origin >/dev/null 2>&1; then
  echo ""
  echo "⚠️  No 'origin' remote configured."
  echo "   Create a repo (e.g. on GitHub/GitLab) then run:"
  echo "       git remote add origin <your-repo-url>"
  echo "       git push -u origin main"
  exit 0
fi

git push -u origin main
echo ">> Pushed to origin/main ✔"