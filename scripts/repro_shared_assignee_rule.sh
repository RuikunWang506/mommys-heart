#!/bin/sh
# Fails while the assignee-eligibility SQL is written out in more than one file.
n=$(grep -rl "capability = 'add_notes'" src/server/db | wc -l)
echo "files defining the assignee rule: $n"
[ "$n" -le 1 ]
