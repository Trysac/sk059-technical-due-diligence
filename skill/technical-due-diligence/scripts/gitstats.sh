#!/bin/sh
# Bus factor from git history (rule SK059-R01). Usage: gitstats.sh <repo>
# Prints findings as file:line: RULE message. Exit 0 no finding, 1 finding, 2 usage error.
if [ "$#" -ne 1 ] || [ ! -d "$1/.git" ]; then
  echo "usage: gitstats.sh <repo-with-git-history>" >&2
  exit 2
fi
repo=$1
git -C "$repo" log --no-merges --format=%an 2>/dev/null | awk '
  {
    name = tolower($0)
    count[name]++
    total++
    if (count[name] > best) best = count[name]
  }
  END {
    if (total == 0) {
      print "no commits found"
      exit 0
    }
    if (best * 2 >= total) {
      printf ".git:1: SK059-R01 bus factor is 1: the top author wrote %d of %d commits\n", best, total
      exit 1
    }
    printf "bus factor above 1 (top author wrote %d of %d commits)\n", best, total
  }'
