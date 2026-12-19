#!/bin/bash
# Fails until Ordering's doc comment is restored and "Changed" dates are deduplicated.
f=src/server/db/case_properties.rs
c=src/components/case_questionnaires.rs
ok=0
awk '/^struct Ordering|^pub struct Ordering/{exit} {l=$0} END{}' $f
prev=$(grep -n -B1 -E '^(pub )?struct Ordering' $f | head -1)
echo "$prev" | grep -q '///' || { echo "FAIL: Ordering has no doc comment"; ok=1; }
grep -A12 'if !later.is_empty()' $c | grep -q 'dedup\|contains\|BTreeSet\|HashSet' || { echo "FAIL: Changed dates not deduplicated"; ok=1; }
exit $ok
