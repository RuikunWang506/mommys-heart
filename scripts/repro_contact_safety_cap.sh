#!/bin/sh
# contact_safety must gate on ViewEvidence, like the case page's intake.
f=src/server_fns/case_contacts.rs
body=$(sed -n '/pub async fn contact_safety/,/^}/p' "$f")
echo "$body" | grep -q 'CaseCapability::ViewEvidence' || { echo "FAIL: contact_safety does not require ViewEvidence"; exit 1; }
echo "$body" | grep -q 'CaseCapability::ViewCase' && { echo "FAIL: still uses ViewCase"; exit 1; }
echo PASS
