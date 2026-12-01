#!/bin/sh
# The contract's messages and a record typed against crates/api/protocol.ts
# (docs/online-plan.md "Contract tests"): a game written as a TypeScript
# fixture by the schema test, checked with tsc --strict. TSC: a TypeScript
# compiler (sdk/ts's by default, else the Succubus Club checkout's).
set -e
if [ -z "${TSC:-}" ]; then
    if [ -x sdk/ts/node_modules/.bin/tsc ]; then
        TSC=sdk/ts/node_modules/.bin/tsc
    else
        TSC=../succubus-club/node_modules/.bin/tsc
    fi
fi
DIR=$(mktemp -d)
CONTRACT_TS=$DIR cargo test --profile ci -q -p zvtes-host --test contract every_message >/dev/null
"$TSC" --noEmit --strict --target es2020 --moduleResolution node "$DIR/fixtures.ts"
echo "protocol.ts: the fixtures type-check"
rm -rf "$DIR"
