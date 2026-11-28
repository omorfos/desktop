#!/bin/bash
# The tests of versions.sh, with tools and workflows made for them and
# thrown away. Run by the gates and by CI. Run from the top of the
# repository.
set -uo pipefail
script=$PWD/tools/versions.sh
failed=0
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/bin" "$dir/workflows"
export VERSIONS=$dir/versions WORKFLOWS=$dir/workflows REPRODUCE=$dir/reproduce.sh

# A tool on the PATH of the tests that says it is `version`, as `said`.
tool() {
    printf '#!/bin/sh\necho "%s"\n' "$2" >"$dir/bin/$1"
    chmod +x "$dir/bin/$1"
}

# What versions.sh says, and whether it passes, with only the tools made.
outcome() {
    local name=$1 passes=$2 says=$3 got status
    shift 3
    got=$(PATH=$dir/bin:/usr/bin:/bin "$script" "$@" 2>&1)
    status=$?
    if [ "$passes" = yes ] && [ "$status" != 0 ]; then
        echo "FAILED: $name: expected it to pass, got: $got"
        failed=1
    elif [ "$passes" = no ] && [ "$status" = 0 ]; then
        echo "FAILED: $name: expected it to refuse"
        failed=1
    fi
    if [[ "$got" != *"$says"* ]]; then
        echo "FAILED: $name: expected '$says' in: $got"
        failed=1
    fi
}

printf '# a comment\n\ntypos 1.52.2\nactionlint 1.7.12\ncargo-llvm-cov 0.9.1\n' >"$VERSIONS"
tool typos "typos-cli 1.52.2"
tool actionlint "1.7.12"
tool cargo-llvm-cov "cargo-llvm-cov 0.9.1"
outcome "the tools at their versions pass" yes "" check
tool typos "typos-cli 1.51.1"
outcome "a tool at another version is refused, saying how to have it" no \
    "typos is 1.51.1, and the gates want 1.52.2: cargo install typos-cli --version 1.52.2 --locked" check
tool typos "typos-cli 1.52.2"
rm "$dir/bin/actionlint"
outcome "a tool missing is refused" no "actionlint is not installed, and the gates want 1.7.12" check

cat >"$WORKFLOWS/lint.yml" <<'YML'
      - uses: crate-ci/typos@v1.52.2
      - uses: taiki-e/install-action@v2.90.6
        with:
          tool: typos@1.52.2
      - uses: taiki-e/install-action@v2.90.6
        with:
          tool: actionlint@1.7.12
YML
echo 'curl https://github.com/taiki-e/cargo-llvm-cov/releases/download/v0.9.1/x.tar.gz' >"$REPRODUCE"
printf 'tool: cargo-llvm-cov@0.9.1\n' | sed 's/^/          /' >"$WORKFLOWS/test.yml"
outcome "workflows that pin what the list says pass" yes "" workflows
echo 'cargo-llvm-cov stays a version' >"$WORKFLOWS/lock.lock"
sed -i 's/tool: cargo-llvm-cov@0.9.1/tool: cargo-llvm-cov/' "$WORKFLOWS/test.yml"
outcome "a tool installed at whatever is latest is refused" no "test.yml:1 has cargo-llvm-cov at none" workflows
sed -i 's/tool: cargo-llvm-cov$/tool: cargo-llvm-cov@0.9.1/' "$WORKFLOWS/test.yml"
sed -i 's/crate-ci\/typos@v1.52.2/crate-ci\/typos@v1.51.1/' "$WORKFLOWS/lint.yml"
outcome "an action at another version is refused" no "lint.yml:1 has typos at 1.51.1" workflows
sed -i 's/crate-ci\/typos@v1.51.1/crate-ci\/typos@v1.52.2/' "$WORKFLOWS/lint.yml"
echo 'curl https://github.com/taiki-e/cargo-llvm-cov/releases/latest/download/x.tar.gz' >"$REPRODUCE"
outcome "reproduce-ci.sh at whatever is latest is refused" no "reproduce.sh:1 has cargo-llvm-cov at none" workflows
echo 'curl https://github.com/taiki-e/cargo-llvm-cov/releases/download/v0.9.1/x.tar.gz' >"$REPRODUCE"
echo '      - uses: EmbarkStudios/cargo-deny-action@v2.1.3' >>"$WORKFLOWS/lint.yml"
outcome "cargo-deny's own action is refused" no "runs cargo-deny's action" workflows
outcome "no command is told how it is used" no "usage: tools/versions.sh check|workflows"

exit "$failed"
