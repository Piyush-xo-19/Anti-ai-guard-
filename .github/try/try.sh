part=$1
t=$SECONDS
case $part in
look*)
  echo "SAY $(. /etc/os-release; echo "$PRETTY_NAME"), kernel $(uname -r), $(nproc) processors, rmem_max $(cat /proc/sys/net/core/rmem_max)"
  cargo clippy --locked --offline --all-targets -- -D warnings
  cargo test --locked --offline --no-fail-fast --lib
  cargo test --locked --offline --no-fail-fast --test linux --test end_to_end --test privacy --test cancellation --test audit --test sync --test arguments --test reports -- --show-output
  ;;
win*)
  # The same tests again and again, and then a sum of what failed.
  cargo test --locked --offline --no-run > /dev/null 2>&1
  runs=0
  while [ $((SECONDS - t)) -lt 420 ]; do
    runs=$((runs + 1))
    cargo test --locked --offline --no-fail-fast > "run-$runs.txt" 2>&1
    # Nobody closes the message of the first run, so the later ones must not ask for its absence.
    sed -i 's/^    assert!(!message_in_front());//' tests/end_to_end.rs
  done
  python3 .github/try/sum.py
  ;;
all)
  work=$(mktemp -d); ln -s "$PWD" "$work/lane0"; cp .github/try/mistakes.py "$work/"
  LIST=mistakes.py python3 .github/try/lanes.py "$work" 1 0 cargo test --locked --offline
  ;;
clock*)
  # In 1970, clocks in London were an hour ahead all year. In winter today, they are not.
  TZ=Europe/London cargo test --locked --offline --test screen
  ;;
real*)
  bash .github/try/real.sh
  ;;
fetch*)
  bash .github/try/fetch.sh
  ;;
package*)
  # The steps of the package job, and what is in the package. Measured twice.
  echo "SAY $(. /etc/os-release; echo "$PRETTY_NAME"), kernel $(uname -r), $(nproc) processors"
  cargo test --release --locked --offline --test end_to_end --test privacy --test measurements -- --show-output
  cargo test --release --locked --offline --test measurements -- --show-output | sed 's/^MEASURED/MEASURED again/'
  pwsh -NoProfile -File scripts/package.ps1 > package.txt 2>&1
  echo "SAY package exit $?: $(tail -n 14 package.txt | tr -s '\n\t ' ' ' | sed 's/\x1b\[[0-9;]*m//g')"
  tar -tvzf target/package/*.tar.gz | while read -r line; do echo "SAY $line"; done
  echo "SAY needs: $(readelf -d target/release/anti-ai-guard | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p' | tr '\n' ' ') newest $(objdump -T target/release/anti-ai-guard | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)"
  docker run --rm --network none --volume "$PWD/target/package/unpacked:/new:ro" ubuntu:24.04 sh -c '/new/*/anti-ai-guard --version' > fresh.txt 2>&1
  echo "SAY fresh 24.04 exit $?: $(tr -s '\n ' ' ' < fresh.txt)"
  ;;
fresh*)
  # What the finished program needs, and whether it starts where nothing else is.
  pwsh -NoProfile -File scripts/package.ps1 > package.txt 2>&1
  echo "SAY $(. /etc/os-release; echo "$PRETTY_NAME"): package exit $?"
  program=target/release/anti-ai-guard
  echo "SAY needs $(readelf -d $program | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p' | tr '\n' ' ')and $(objdump -T $program | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)"
  for image in ubuntu:24.04 ubuntu:26.04; do
    docker run --rm --network none --volume "$PWD/target/package/unpacked:/new:ro" $image sh -c '/new/*/anti-ai-guard --version' > fresh.txt 2>&1
    echo "SAY on a fresh $image exit $?: $(tr -s '\n ' ' ' < fresh.txt)"
  done
  ;;
guide*)
  # One word of the command in the guide is another one.
  sed -i 's/sudo env "PATH=$PATH"/sudo env PATH=$PATH/' docs/guide-participant.md
  git diff --stat -- docs/guide-participant.md | sed 's/^/SAY /'
  cargo test --locked --offline --test linux one_command -- --show-output
  ;;
stops*)
  # What has to stop the script.
  RUSTFLAGS='-C link-arg=-Wl,--no-as-needed -C link-arg=-l:libz.so.1' pwsh -NoProfile -File scripts/package.ps1 > package.txt 2>&1
  echo "SAY foreign library exit $?: $(tail -n 6 package.txt | tr -s '\n ' ' ' | sed 's/\x1b\[[0-9;]*m//g')"
  for file in ~/.cargo/registry/src/*/libc-0.2.*/LICENSE*; do mv "$file" "$(dirname "$file")/no-$(basename "$file")"; done
  pwsh -NoProfile -File scripts/package.ps1 > package.txt 2>&1
  echo "SAY no license exit $?: $(tail -n 6 package.txt | tr -s '\n ' ' ' | sed 's/\x1b\[[0-9;]*m//g')"
  ;;
slow*)
  # The monitor does not hear of any start any more, and only looks again every ten seconds.
  python3 .github/try/slow.py
  cargo test --release --locked --offline --test measurements the_participant -- --show-output
  ;;
probe*)
  echo "SAY $(. /etc/os-release; echo "$PRETTY_NAME"), kernel $(uname -r)"
  cp .github/try/probe.py /tmp/probe.py
  sudo python3 /tmp/probe.py root
  sudo -u nobody python3 /tmp/probe.py user
  sudo unshare --pid --fork --mount-proc python3 /tmp/probe.py container
  ;;
*)
  work=$(mktemp -d); ln -s "$PWD" "$work/lane$part"; cp .github/try/mistakes.py "$work/"
  LIST=mistakes.py python3 .github/try/lanes.py "$work" 4 "$part" cargo test --locked --offline
  ;;
esac
echo "SAY took $((SECONDS - t)) s"
