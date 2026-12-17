#!/usr/bin/env bash
# Fails if HEAD conflicts with origin/main.
if out=$(git merge-tree --write-tree --name-only HEAD origin/main); then echo "clean"; else echo "CONFLICTS with origin/main:"; echo "$out"; exit 1; fi
