#!/bin/bash
# usage: go.sh setup | build <branch> <db> | run <steps.py> [db] | out
set -u
UC=/tmp/uc; OUTD=/tmp/uo; REPO=/workspaces/mommys-heart
cmd=$1; shift
log(){ echo "[$(date +%T)] $*" | tee -a $OUTD/log.txt; }
mkdir -p $OUTD
case $cmd in
setup)
  pg_isready -q -h localhost || sudo -n service postgresql start
  psql postgres://postgres:postgres@localhost:5432/postgres -Atc "select 'pg login ok'"
  sudo -n true 2>/dev/null && echo SUDO_OK || echo NO_SUDO
  python3 -m pip --version 2>/dev/null || { curl -sS https://bootstrap.pypa.io/get-pip.py -o /tmp/get-pip.py && python3 /tmp/get-pip.py -q --user --break-system-packages; }
  python3 -c 'import playwright' 2>/dev/null || python3 -m pip install -q --user --break-system-packages playwright
  { sudo -n true 2>/dev/null && python3 -m playwright install --with-deps chromium || python3 -m playwright install chromium; } >/tmp/pwinstall.log 2>&1; echo "pw install exit $?"
  python3 -c "from playwright.sync_api import sync_playwright as s; p=s().start(); b=p.chromium.launch(); print('chromium launch ok'); b.close(); p.stop()" 2>&1 | tail -3
  pg_isready -h localhost; df -h /workspaces | tail -1
  ;;
build)
  br=$1; db=$2
  pkill -f "target/debug/mommys-heart" ; pkill -f "cargo-leptos"; sleep 1
  cd $REPO && git fetch -q origin && git checkout -q --detach origin/$br && git log --oneline -1
  psql postgres://postgres:postgres@localhost:5432/postgres -qc "DROP DATABASE IF EXISTS $db" -c "CREATE DATABASE $db"
  export DATABASE_URL=postgres://postgres:postgres@localhost:5432/$db
  export RUSTFLAGS='--cfg erase_components'
  ( cargo leptos build > /tmp/build.log 2>&1 ; echo "BUILD_EXIT $?" >> /tmp/build.log ) 
  tail -5 /tmp/build.log
  grep -q "BUILD_EXIT 0" /tmp/build.log || exit 1
  nohup cargo leptos serve > /tmp/serve.log 2>&1 &
  for i in $(seq 1 120); do curl -s -o /dev/null http://127.0.0.1:3000/login && break; sleep 2; done
  curl -s -o /dev/null -w "login page HTTP %{http_code}\n" http://127.0.0.1:3000/login
  grep -i "error\|panic" /tmp/serve.log | head -5
  ;;
run)
  steps=$1; db=${2:-}
  rm -rf $OUTD/shots; mkdir -p $OUTD/shots
  python3 $UC/runner.py $UC/$steps $OUTD/shots $db 2>&1 | tee $OUTD/run.txt | tail -15
  ;;
serve)
  db=$1; shift
  pkill -f "target/debug/mommys-heart" ; pkill -f "cargo-leptos"; sleep 1
  cd $REPO
  export DATABASE_URL=postgres://postgres:postgres@localhost:5432/$db
  export RUSTFLAGS='--cfg erase_components'
  env "$@" nohup cargo leptos serve > /tmp/serve.log 2>&1 &
  for i in $(seq 1 120); do curl -s -o /dev/null http://127.0.0.1:3000/login && break; sleep 2; done
  curl -s -o /dev/null -w "login page HTTP %{http_code}\n" http://127.0.0.1:3000/login
  ;;
mockacs)
  pkill -f mock_acs.py; sleep 0.5; rm -rf $OUTD/acs_requests
  nohup python3 $UC/mock_acs.py > $OUTD/mockacs.log 2>&1 &
  sleep 1; echo mock acs started
  ;;
fmt)
  cd $REPO && { cargo fmt --version >/dev/null 2>&1 || rustup component add rustfmt >/dev/null 2>&1; } && cargo fmt --check > $OUTD/fmt.txt 2>&1; echo "FMT_EXIT $?" | tee -a $OUTD/fmt.txt; head -60 $OUTD/fmt.txt
  ;;
mock)
  pkill -f mock_azure.py; sleep 0.5; rm -rf $OUTD/ai_requests
  nohup python3 $UC/mock_azure.py > $OUTD/mock.log 2>&1 &
  sleep 1; echo mock started
  ;;
unittest)
  cd $REPO && RUSTFLAGS='--cfg erase_components' cargo test --no-default-features --features ssr --lib ${1:-category_picker} 2>&1 | tail -25 | tee $OUTD/unittest.txt
  ;;
out)
  cp /tmp/serve.log $OUTD/serve.log 2>/dev/null; tail -200 /tmp/build.log > $OUTD/build_tail.log 2>/dev/null
  cd $OUTD && { [ -d .git ] || { git init -q && git remote add origin https://github.com/RuikunWang506/mommys-heart; }; }
  git -c user.name="Ruikun Wang" -c user.email=ruikunwang0316@gmail.com add -A
  git -c user.name="Ruikun Wang" -c user.email=ruikunwang0316@gmail.com commit -qm "ui check output" --allow-empty
  git push -qf origin HEAD:refs/heads/uicheck-out && echo PUSHED_OUT
  ;;
esac
